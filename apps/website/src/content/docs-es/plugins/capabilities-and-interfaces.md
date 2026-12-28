---
title: Capacidades e interfaces
navLabel: Capacidades e interfaces
description: Referencia de capacidades de plugins, límites de ejecución, interfaces WIT, efectos de herramientas y reglas de aprobación.
tab: plugins
group: Plugins
order: 3
contentType: Reference
---

Cada plugin de Noura declara sus permisos como tablas `[[capabilities]]` dentro de `plugin.toml`. El usuario aprueba cada capacidad, host de red, destino de comando y herramienta de solo lectura en cada dispositivo antes de que se ejecute código del plugin, y `crates/plugin-host` verifica esas concesiones en cada importación y exportación. Las interfaces `buttons`, `clock`, `config`, `config-events`, `errors`, `locale`, `types` y `ui` no requieren capacidad.

## Referencia de capacidades

Añade una entrada `[[capabilities]]` por cada capacidad que invoque o exporte tu plugin. Las llamadas sin una concesión declarada o aprobada fallan con `capability-not-declared`.

| Capacidad | Campos extra en manifiesto | Concede | Interfaces |
| --- | --- | --- | --- |
| `workspace-read` | ninguno | Leer archivos, carpetas y objetos gestionados. | `workspace`, `links` |
| `object-types` | ninguno | Registrar tipos de objeto con paneles de propiedades y gestionar sus archivos. | `object-types`, `objects` |
| `views` | ninguno | Añadir páginas al carril y abrir páginas u objetos tras acciones del usuario. | `view`, `navigation`, `graph` |
| `network` | `hosts` | Enviar peticiones HTTPS a hosts aprobados. | `network` |
| `commands` | `targets` opcional | Ofrecer comandos en la paleta y llamar a comandos listados de otros plugins. | `commands`, `command-calls` |
| `inbox-sections` | ninguno | Añadir secciones mediante la interfaz `inbox`. | `inbox` |
| `settings` | ninguno | Añadir una página en **Ajustes > Complementos**. | `settings` |
| `tools` | `read-only`, `words` opcionales | Exponer herramientas a los chats de IA de Noura y a clientes MCP conectados. | `tools` |
| `ai` | ninguno | Chatear mediante proveedores configurados, completar prompts sueltos y gestionar Orbs. | `ai` |
| `speech` | ninguno | Capturar micrófono o audio del sistema y transcribir voz en local. | `speech`, `recording-signals`, `kernel-events` |
| `global-shortcuts` | `shortcuts` | Responder a atajos globales listados en cualquier aplicación. | `global-shortcuts`, `kernel-events` |
| `paste` | ninguno | Pegar texto en la aplicación activa y copiar al portapapeles. | `paste` |
| `menu-bar-items` | ninguno | Añadir elementos a la barra de menús o bandeja del sistema. | `menu-bar`, `kernel-events` |
| `notifications` | ninguno | Mostrar notificaciones del sistema con acciones interactivas. | `notifications`, `kernel-events` |
| `events` | `events` | Emitir eventos con nombre que activan los Orbs coincidentes. | `events` |

## Importaciones, exportaciones e interfaces de tipos

Cada interfaz de `noura:plugin@0.1.1` cuenta con una página de referencia y un ejemplo verificado en CI dentro del repositorio.

### Importaciones del host

Los plugins invocan estos módulos para leer estado o usar servicios del núcleo:

- [ai](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ai.md): proveedores de IA configurados, chats del espacio de trabajo, prompts sueltos y Orbs.
- [buttons](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/buttons.md): dar iconos a los botones de tu plugin, y una bandera o un punto a sus selectores (sin capacidad requerida).
- [clock](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/clock.md): instante actual y zona horaria del dispositivo (sin capacidad requerida).
- [command-calls](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/command-calls.md): invocar comandos exportados por otros plugins.
- [config](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config.md): cargar y guardar ajustes YAML con ámbito de plugin (sin capacidad requerida).
- [errors](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/errors.md): decirle a Noura por qué falló una llamada (sin capacidad requerida).
- [events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/events.md): emitir eventos declarados para disparadores de Orbs.
- [global-shortcuts](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/global-shortcuts.md): registrar atajos de teclado del sistema.
- [graph](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/graph.md): llenar una página con puntos y las líneas que los unen.
- [links](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/links.md): listar los archivos del espacio de trabajo y los enlaces entre ellos.
- [locale](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/locale.md): el idioma que muestra Noura (sin capacidad requerida).
- [menu-bar](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/menu-bar.md): añadir elementos en la barra de menús o bandeja.
- [navigation](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/navigation.md): abrir páginas, objetos y ajustes tras acciones del usuario (`trashObject` requiere además `object-types`).
- [network](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/network.md): peticiones HTTPS a hosts aprobados (sin direcciones locales ni privadas, hasta 3 redirecciones a hosts aprobados).
- [notifications](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/notifications.md): mostrar notificaciones del sistema con acciones.
- [objects](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/objects.md): crear, leer, actualizar, mover y borrar objetos de tus tipos registrados.
- [paste](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/paste.md): pegar texto en la aplicación activa o copiar al portapapeles.
- [recording-signals](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/recording-signals.md): mostrar el indicador de grabación y reproducir sus sonidos.
- [speech](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/speech.md): grabar audio y ejecutar modelos locales de voz a texto.
- [workspace](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/workspace.md): leer archivos, carpetas y objetos del espacio de trabajo.

### Exportaciones del plugin

Los plugins exportan estos objetos para que Noura dibuje la interfaz o invoque *callbacks*:

- [calendar-changes](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/calendar-changes.md): entradas de una cuadrícula de calendario que mueves o redimensionas (requiere `views`).
- [commands](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/commands.md): comandos de paleta y acciones entre plugins.
- [config-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config-events.md): avisos de cambio externo en ajustes (sin capacidad requerida).
- [inbox](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/inbox.md): secciones declaradas por plugins con la capacidad `inbox-sections`.
- [kernel-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/kernel-events.md): atajos, clics de barra de menús, acciones de notificaciones y eventos de micrófono.
- [object-types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/object-types.md): esquemas de objeto y paneles de propiedades.
- [settings](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/settings.md): la página del plugin en **Ajustes > Complementos**.
- [tools](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/tools.md): herramientas de IA y MCP validadas con JSON Schema.
- [view](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/view.md): páginas del carril y secciones de la barra lateral.

### Tipos compartidos

Importa estructuras de datos desde estas interfaces sin declarar ninguna capacidad:

- [types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/types.md): valores estructurados `error` devueltos por llamadas rechazadas o fallidas.
- [ui](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ui.md): árboles de nodos de vista y eventos de interacción.

Explora la especificación WIT generada completa en [docs/plugins/reference/noura-plugin-0.1.1.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/reference/noura-plugin-0.1.1.md).

## Efectos de herramientas, textos e idempotencia

Cada herramienta declara un `effect` que determina cuándo una ejecución de IA pide confirmación en modo Auto o Preguntar primero. Un Orb con Acceso total omite las confirmaciones para todos los efectos salvo `spend`.

| Efecto | Clase de aprobación | Auto | Preguntar primero |
| --- | --- | --- | --- |
| `read` (aprobado en `read-only`) | Lectura | Se ejecuta | Se ejecuta |
| `change` (o `read` no aprobado) | Cambio reversible | Se ejecuta | Pregunta |
| `external` | Consecuente | Pregunta | Pregunta |
| `spend` | Consecuente | Pregunta | Pregunta |
| omitido | Consecuente | Pregunta | Pregunta |

En `[[capabilities]]` para `tools`, también puedes declarar textos de interfaz en `words` con líneas `ask`, `doing` y `done` (de 1 a 60 caracteres, una sola línea, marcadores opcionales `{field}` tomados de argumentos string de primer nivel). Noura rechaza manifiestos con líneas más largas, saltos de línea, nombres de herramienta desconocidos o `words` en cualquier otra capacidad.

Para acciones externas que admitan reintentos seguros, define `idempotency: 'key'` en la herramienta. Noura suministra una clave BLAKE3 de 64 dígitos hexadecimales derivada del ID de ejecución, el paso y el ID de llamada para que una llamada reanudada produzca su efecto una sola vez. Sin `idempotency: 'key'`, una ejecución interrumpida tras empezar informa al modelo de que la llamada pudo haberse ejecutado y pregunta antes de reintentar.

## Límites del entorno aislado y errores

Cada llamada de plugin se ejecuta en su propio hilo bajo límites estrictos de ejecución.

- Tiempo de ejecución: `1s` de CPU de plugin por llamada y `120s` en total contando esperas del host o de red.
- Memoria: máximo `256 MiB` por instancia de plugin.
- Árboles de interfaz: como máximo 10.000 nodos y 64 niveles de anidación por renderizado.
- Aislamiento: las importaciones WASI se bloquean, así que los plugins no tienen acceso directo a archivos, sockets ni reloj fuera de `noura:plugin`.
- Rutas protegidas: `objects` no puede escribir en `.noura`, `.git`, `node_modules` ni `target`, ni escribir archivos `orb`, `orb-run`, `chat` o `chat-message`.
- Recuperación ante fallos: una llamada que atrapa error o agota el tiempo reinicia el estado del plugin; tres fallos en un minuto detienen el plugin hasta que el usuario pulsa **Reintentar** en **Ajustes > Complementos**.

## Ajustes de plugins y versionado de interfaces

Guarda los ajustes mediante `config` en lugar de crear archivos entre las notas del usuario. Los ajustes del espacio de trabajo viven en `.noura/settings/<plugin-id>.yaml` y se sincronizan; los del dispositivo viven en `plugin-settings/<plugin-id>.yaml` en los datos de la aplicación y nunca salen del equipo. Cada archivo tiene un límite de `1 MiB`, ordena claves de forma determinista y usa escrituras atómicas con comprobación de revisión para que ediciones simultáneas fallen con `settings-changed` en lugar de sobrescribirse.

La versión de interfaz aparece en cada nombre de módulo, como `noura:plugin/workspace@0.1.1`, y coincide con `interface-version` en `plugin.toml`. Noura 0.8.0 añade la versión `0.1.1`, Noura 0.8.2 la versión `0.1.2`, y ambas siguen ejecutando los plugins compilados contra versiones anteriores. Las versiones futuras también mantendrán operativas las anteriores.

Para entender cómo gestiona Noura plugins y permisos, lee [Descripción general de plugins](/es/docs/plugins/overview/). Para crear tu primer plugin en TypeScript o Rust, sigue [Crear un plugin](/es/docs/plugins/build/).
