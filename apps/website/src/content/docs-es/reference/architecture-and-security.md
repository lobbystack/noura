---
title: Arquitectura y seguridad
navLabel: Arquitectura y seguridad
description: Cómo separa Noura los crates del núcleo, los plugins aislados, los entornos de IA y la sincronización cifrada, junto a su modelo de amenazas.
tab: reference
group: Referencia y ayuda
order: 2
contentType: Conceptual
---

Noura mantiene los archivos en disco como único estado canónico, trata SQLite como una caché reconstruible y ubica las funciones dentro de plugins WebAssembly aislados siempre que el entorno lo permita. Las funciones locales nunca dependen de servicios en la nube, y la interfaz de escritorio, los plugins y el servidor MCP llaman todos a los mismos servicios compartidos en Rust.

## Límites entre crates

Cada crate del espacio de trabajo tiene una sola responsabilidad para que la interfaz no contenga lógica de negocio y el servidor de sincronización nunca vea texto en claro.

| Crate | Responsabilidad |
| --- | --- |
| `workspace-format` | Análisis, validación y serialización canónica independientes de plataforma, sin dependencias de E/S ni BD. |
| `local-core` | Resolución segura de rutas, escrituras atómicas, índice SQLite FTS, vigilancia, conciliación, credenciales del SO y proxy de salida. |
| `app-core` | Comportamiento del producto, servicio de plugins y estado de vista independiente de la interfaz. |
| `app-ui` | Pantallas egui y kit de widgets que dibujan los árboles de vista de plugins mediante `app-core`. |
| `editor-core` | Búfer Markdown, análisis y reglas de visualización desacopladas de la interfaz; delega notas de texto en vivo a `collab-sandbox`. |
| `speech` | Captura de audio, trait local de voz a texto, descargas de modelos y pegado en otras aplicaciones. |
| `orb-runtime` | Carpetas temporales por ejecución, política de aislamiento, envoltura del sandbox del SO y comprobaciones de herramientas para comandos de Orbs. |
| `plugin-host` / `plugin-sdk` | Entorno Wasmtime que aplica capacidades, más definiciones WIT y SDK en Rust. |
| `collab-sandbox` | Entorno Wasmtime que valida actualizaciones remotas `yrs` antes de que lleguen al editor o al disco. |
| `mcp-server` | Adaptador MCP por stdio que envuelve servicios de `app-core` sin duplicar reglas de negocio. |
| `sync-protocol` / `sync-key-envelope` | Codificación de red, verificación Ed25519, cadenas de dispositivos y sobres de clave X-Wing. |
| `sync-server` / `sync-store` | API HTTP, cuentas, límites de tasa, subida de blobs, traits compartidos de almacén y backends SQLite/PostgreSQL. |

## Núcleo o plugin

Las funciones propias (`calendar`, `chat`, `dictation`, `graph`, `orbs`, `projects`, `tasks` y `transcription` en `crates/plugins/`) se compilan a WebAssembly contra el mismo límite `noura:plugin` que los plugins de terceros. Cada nueva función entra en el primer nivel que encaje:

1. Construirse como plugin sobre interfaces `noura:plugin` existentes (`tasks`, `projects`, `calendar`).
2. Añadir una interfaz WIT controlada por capacidad para seguir en un plugin (`events` para `transcription`).
3. Colocar solo el motor privilegiado en un crate de núcleo sin interfaz detrás de una capacidad (`crates/speech` para `dictation` y `transcription`).
4. Añadir código al núcleo principal solo cuando el entorno aislado no pueda ofrecerlo, documentado con un ADR.

Seis requisitos obligan a llevar código al núcleo:

- Integración con hardware o escritorio del sistema operativo, como micrófono, GPU, atajos globales, barra de menús y notificaciones.
- Librerías nativas que no compilan al entorno aislado de plugins.
- Trabajo que supere `1s` por llamada o corra de forma continua entre llamadas.
- Secretos y límites de seguridad que un plugin no debe poder eludir.
- Estado por dispositivo que deba responder aunque el plugin esté apagado en el espacio abierto.
- Trabajo síncrono dentro de un fotograma de interfaz o al procesar una pulsación de tecla.

## Durabilidad local y perfiles de credenciales

Las mutaciones duraderas escriben en un archivo temporal hermano, ejecutan `fsync` sobre el archivo y el directorio padre, y solo entonces actualizan SQLite. Las reconstrucciones rellenan `index.sqlite.next` y copian páginas a `index.sqlite` dentro de una transacción usando la API de respaldo de SQLite para que procesos simultáneos como `noura-mcp` nunca vean un registro WAL incoherente. Las actualizaciones de chat preparan intenciones de dos archivos en `.noura/chat-mutations/`, y los borrados van a la papelera del sistema con `.noura/trash/` como respaldo.

Cada carpeta de datos mantiene un `profile.json` con un ID de perfil base32 estable de 26 caracteres. `local-core` genera nombres de servicio de credenciales como `org.noura.sync.v2.<id>` y `org.noura.ai.<id>`, aislando perfiles copiados o separados para que cerrar sesión borre solo los elementos de ese perfil.

## Límites de confianza y modelo de amenazas

Noura trata los archivos del espacio de trabajo, frontmatter, resultados web, salidas de IA, cargas de plugins y argumentos MCP como entradas no confiables. Quedan fuera de alcance el malware ejecutado como tu usuario del sistema, el acceso físico a tu equipo desbloqueado y el agotamiento local de recursos.

| Límite | Control incluido |
| --- | --- |
| Secretos | Guardados en almacenes de credenciales del SO bajo nombres por perfil; nunca se entregan a plugins, archivos, SQLite ni registros. |
| Archivos del espacio | Rechaza saltos de ruta, rutas absolutas, enlaces simbólicos al mutar, escrituras en `.noura` desde plugins o MCP y escrituras de objetos `AGENTS.md` / `.agents`; usa revisiones BLAKE3 esperadas. |
| Plugins | Entorno aislado Wasmtime (`256 MiB`, `1s` CPU / `120s` reloj), bloqueo de WASI, aprobaciones por dispositivo fuera del espacio de trabajo, listas permitidas de hosts HTTPS. |
| Proveedores de IA | Puntos finales HTTPS (o HTTP loopback), claves inyectadas solo al hacer la petición y mensajes de error fijos hacia plugins. |
| Acceso web | Solo HTTPS, bloquea IP privadas, loopback y metadatos en cada resolución y redirección, límite de `5 MiB` por respuesta, sin cookies ni historial de navegador. |
| Orbs y ejecuciones marcadas | Concesiones firmadas fijan las capacidades de cada Orb; el contenido no confiable marca ejecuciones para pedir confirmación antes de posibles filtraciones; los presupuestos frenan bucles (50 respuestas, 30 min o 2 h disparado, 3 denegaciones seguidas). |
| Sandbox de código | Aislamiento del SO (Seatbelt, bubblewrap o contenedores Windows) sobre carpetas *copy-on-write* temporales, más proxy local de salida por comando que valida hosts e IP. |
| Colaboración en vivo | Las actualizaciones remotas `yrs` pasan por `collab-sandbox` antes de tocar el editor o el disco. |
| Actualizaciones | Firmadas con la clave minisign de Noura antes de instalarse. |
| Sincronización y concesiones | Cifrado de extremo a extremo con X-Wing + XChaCha20-Poly1305; las concesiones opacas expiran tras `45s` sin renovación y sus blobs caducan 24 horas después de cerrar la concesión. |

## Limitaciones conocidas

Las compilaciones actuales tienen estas limitaciones conocidas:

- Inyección de prompts: ningún modelo de lenguaje rechaza de forma infalible instrucciones maliciosas. Las clases de aprobación, el rastreo de origen, las concesiones firmadas, el aislamiento y los registros de deshacer acotan el daño, y la coincidencia de texto del espacio es heurística sobre texto plano.
- Carreras locales con enlaces simbólicos: las rutas de mutación comprueban enlaces simbólicos antes de escribir, pero otro proceso local podría alterar una carpeta padre en paralelo.
- Linux Secret Service: copiar tu carpeta personal copia las claves de sincronización guardadas en Secret Service; trata cualquier copia como un dispositivo activo y revócalo si se expone.
- Páginas compartidas servidas por navegador: el servidor de sincronización sirve el código web de enlaces compartidos e invitaciones, por lo que un servidor comprometido podría manipular claves de enlace abiertas en el navegador.
- Kits de recuperación: quien posea un kit de recuperación y su secreto puede leer datos sincronizados hasta que se revoque esa identidad de recuperación.

Para notas completas de arquitectura, consulta [docs/architecture/](https://github.com/lobbystack/noura/tree/main/docs/architecture). Para revisar todos los límites actuales y previstos o informar de una vulnerabilidad, consulta [docs/security/threat-model.md](https://github.com/lobbystack/noura/blob/main/docs/security/threat-model.md) y [SECURITY.md](https://github.com/lobbystack/noura/blob/main/SECURITY.md).
