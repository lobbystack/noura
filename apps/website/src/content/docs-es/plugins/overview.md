---
title: Descripción general de plugins
navLabel: Resumen
description: Cómo funcionan los plugins WebAssembly aislados de Noura, cómo gestionar plugins integrados y de terceros y cómo se aplican los permisos por dispositivo.
tab: plugins
group: Plugins
order: 1
contentType: Conceptual
---

Noura mantiene los archivos y el editor Markdown en un núcleo pequeño en Rust. Todo lo demás es un plugin WebAssembly sobre el mismo límite de capacidades. Los ocho plugins integrados (Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs) son los que vienen incluidos de serie hoy, y todos son opcionales y reemplazables por espacio de trabajo.

Como cada función fuera de los archivos y el editor es un plugin, una sola aplicación puede crecer para cubrir lo que tú o tu empresa necesitéis. Los plugins comunitarios y propios pueden añadir temporizadores Pomodoro, chat de equipo, llamadas, CRM o herramientas internas. Cada plugin guarda su estado persistente en Markdown dentro de la misma carpeta. Puedes escribir plugins en TypeScript o Rust, o usar [Orbs](/es/docs/guide/orbs/) para ayudarte a crearlos.

## Cómo funciona el sistema de plugins

Cuando activas un plugin, puede añadir vistas de escritorio para ti y herramientas sujetas a aprobación para los chats de IA de ese espacio de trabajo. Tanto los plugins integrados como los de terceros se compilan como componentes WebAssembly y se ejecutan dentro de Wasmtime sin acceso directo a tu sistema de archivos, credenciales del sistema operativo ni red. Tú eliges qué plugins activa cada espacio, revisas cada capacidad solicitada antes de ejecutar código de terceros y revocas concesiones en cualquier momento en **Settings > Plugins**.

Los plugins usan interfaces declaradas `noura:plugin` para añadir:

- Páginas y secciones en el carril de navegación y la barra lateral
- Tipos de objeto personalizados con esquemas de frontmatter validados y paneles de propiedades
- Comandos en la paleta y llamadas a comandos entre plugins
- Páginas de ajustes en **Settings > Plugins**
- Herramientas expuestas a los chats de IA de Noura y a clientes MCP conectados
- Captura de voz y transcripción local mediante el servicio de voz del núcleo
- Atajos globales de teclado, elementos en la barra de menús o bandeja y notificaciones del sistema
- Eventos con nombre que disparan los Orbs coincidentes

## Plugins integrados

Noura incluye ocho plugins propios firmados, compilados contra la misma interfaz `noura:plugin` que los plugins de la comunidad. Como vienen con el binario de escritorio, Noura los instala al iniciar con sus capacidades declaradas aprobadas, y respeta cualquier concesión que revoques después. Los espacios nuevos activan `calendar`, `dictation`, `graph`, `projects`, `tasks` y `transcription` de forma predeterminada; `chat` y `orbs` permanecen apagados hasta que los actives.

| Plugin | Qué añade |
| --- | --- |
| **Chat** | Chat de IA, conexiones de proveedores, búsqueda web y *skills* |
| **Orbs** | Agentes de IA que se ejecutan a petición, según un horario o tras un evento |
| **Tasks** | Vistas de tareas, panel de propiedades y herramientas de tareas para IA/MCP |
| **Projects** | Tableros de proyecto, listas, pestañas de archivos y herramientas de proyecto para IA/MCP |
| **Calendar** | Vistas de mes, semana y día, calendarios y eventos |
| **Graph** | Una página donde cada archivo es un punto y cada enlace una línea |
| **Dictation** | Dictado local a texto, atajo global, palabras personalizadas y ajustes de pegado |
| **Transcription** | Captura de reuniones (micrófono y audio del sistema), transcripciones y resúmenes |

Los ajustes de cada plugin viven en su propia página dentro de **Settings > Plugins**. Selecciona cualquier fila de la lista para abrir sus ajustes, permisos, detalles de versión y controles de desinstalación.

## Activar o desactivar plugins por espacio de trabajo

Los plugins activos se listan en `enabled_plugins` dentro de `.noura/workspace.yaml`. Ese manifiesto permanece local en tu ordenador en lugar de sincronizarse mediante Noura Sync, aunque una carpeta copiada o versionada en Git conserva su lista.

1. Abre **Settings > Plugins**.
2. Cambia el interruptor junto a cualquier plugin instalado.

Al abrir un espacio de trabajo, Noura detiene los plugins del espacio anterior y arranca solo los incluidos en `enabled_plugins` que estén instalados en tu equipo. Si un espacio lista un plugin que no tienes instalado en este dispositivo, aparece en **Settings > Plugins** etiquetado como **Not installed on this computer** y no ejecuta código.

## Pedirle un plugin a la IA

Describe la herramienta que quieres en **Chat**, o a un Orb que pueda ejecutar código y usar `install_plugin`. Noura escribe el plugin, lo compila en tu equipo y lo instala, y su página aparece en el carril.

En **Auto**, un plugin que pides en Chat o en un mensaje a un Orb se instala sin preguntar, y sus actualizaciones también. Después el chat dice qué puede hacer, por ejemplo «Lee tus notas. Se conecta a api.sunrise-sunset.org.» Un texto oculto en una página web o un archivo que la IA lee mientras lo crea podría influir en el plugin, y Noura te dice a qué puede acceder solo después de instalarlo. Para decidir antes, elige **Ask first**, que pregunta antes de cada plugin nuevo y cada actualización. **Full access** nunca pregunta. En todos los modos, Noura inicia antes el plugin una vez sin permisos para comprobarlo, así que su código se ejecuta antes de la pregunta, pero no puede leer ni cambiar nada.

Cuando un horario o un evento inicia un Orb, Auto pregunta antes de instalar o actualizar un plugin que quiera conectarse a un sitio, usar tus proveedores de IA y tus Orbs, grabar audio, pegar texto en otras aplicaciones o ejecutar comandos de plugins que no sean Tareas y Proyectos. También pregunta antes de que un plugin se haga cargo de archivos que ya tienes y, en un espacio sincronizado con carpetas privadas, antes de instalar uno que podría leer y además escribir archivos.

La línea del chat que dice que Noura agregó o actualizó el plugin abre su página. **Deshacer ejecución** quita un plugin que agregó la ejecución y recupera la versión que actualizó.

Estos plugins llevan la etiqueta **Creado por la IA** junto a la versión en **Settings > Plugins**, donde puedes revocar un permiso, desactivar el plugin o desinstalarlo. Un enlace en la página del plugin muestra su dirección completa antes de abrirse, salvo que hayas permitido ese sitio. El plugin solo se ejecuta en el equipo que lo creó, y las apps de IA que conectas por MCP no pueden usar sus herramientas.

## Instalar un plugin de terceros

Puedes instalar plugins desde una carpeta local de compilación durante el desarrollo o desde la URL de un lanzamiento en GitHub.

### Instalar desde una carpeta

1. Abre **Settings > Plugins**.
2. Pulsa **Install from folder…** y elige la carpeta que contiene `plugin.toml` y el componente `.wasm`.
3. Revisa cada capacidad solicitada en el cuadro de instalación y pulsa **Install** (el foco inicial está en **Cancel**).

Las instalaciones desde carpeta se ejecutan en modo desarrollo. Cada vez que recompilas el componente en esa carpeta, Noura lo recarga automáticamente.

### Instalar desde GitHub

1. Abre **Settings > Plugins**.
2. Pega la URL del lanzamiento (por ejemplo, `https://github.com/owner/plugin/releases/tag/v1.0.0`) en el campo **Release address**.
3. Pulsa **Install from GitHub…** y espera a que termine la descarga. Noura descarga un único archivo `.noura-plugin.zip` de hasta `10 MiB`.
4. Lee el aviso de plugin sin revisar e inspecciona cada capacidad solicitada antes de pulsar **Install**.

> [!WARNING] Noura no revisa los plugins de terceros alojados en GitHub. Instala un lanzamiento solo si confías en su autor, y presta especial atención a los hosts `network` y a las `tools` listadas bajo **Run without asking**.

## Revisar, revocar y actualizar permisos

Las aprobaciones de capacidades viven en la carpeta de datos de tu dispositivo, nunca dentro del espacio de trabajo sincronizado. Otro miembro no puede conceder permisos a un plugin en tu equipo editando un archivo del espacio.

Abre la página de un plugin en **Settings > Plugins** para gestionar sus concesiones.

**Permissions** lista cada capacidad, host de red, destino de comando y herramienta de solo lectura aprobados. Pulsa **Revoke** junto a cualquier fila para retirar ese permiso de inmediato. **Revoked permissions** lista los permisos retirados con un botón **Allow** para restaurarlos más adelante.

En lanzamientos de GitHub, pulsa **Check for updates** en **Pending update** o **Update available**. Si una nueva versión no pide capacidades nuevas, pulsa **Install version…**. Si añade capacidades o marca una herramienta nueva como solo lectura, Noura hace una pausa y muestra **Allow and install** junto a **Keep version…**.

Una herramienta de solo lectura se ejecuta en el chat sin preguntar solo cuando la aprobaste en **Permissions**. Si un plugin falla o agota el tiempo tres veces en un minuto, Noura lo detiene hasta que pulses **Try again** en su página o reinicies la aplicación.

## Límites de aislamiento y almacenamiento de datos

Cada plugin se ejecuta en su propio hilo dentro de Wasmtime con `256 MiB` de memoria, `1s` de CPU por llamada y `120s` de tiempo total de reloj, de modo que un plugin defectuoso no pueda congelar la ventana ni acceder directamente al sistema de archivos.

Las importaciones WASI se bloquean, así que los plugins solo acceden a archivos, voz, IA, atajos y red mediante llamadas aprobadas al host `noura:plugin`. Las claves API y credenciales de sincronización permanecen en el almacén de credenciales del sistema y nunca llegan a un plugin. Además, los plugins no pueden escribir en `.noura`, `.git`, `node_modules` ni `target`.

Los objetos duraderos de un plugin viven como archivos Markdown en tu espacio de trabajo. Los ajustes usan la API de configuración con ámbito de Noura: los ajustes del espacio se guardan en `.noura/settings/<plugin-id>.yaml` y se sincronizan; los ajustes del dispositivo se guardan en `plugin-settings/<plugin-id>.yaml` dentro de los datos locales y nunca se sincronizan.

## Desinstalar un plugin

Desinstalar elimina el componente compilado y las aprobaciones del dispositivo, pero deja intactas la entrada en `enabled_plugins` y los archivos Markdown del espacio de trabajo. Un plugin creado por la IA también sale de `enabled_plugins`, porque ningún otro equipo lo tiene.

1. Abre **Settings > Plugins** y selecciona el plugin.
2. Pulsa **Uninstall** y confirma en el diálogo.

## Siguientes pasos

- Sigue [Crear un plugin](/es/docs/plugins/build/) para crear, probar y empaquetar un plugin en TypeScript o Rust.
- Lee [Capacidades e interfaces](/es/docs/plugins/capabilities-and-interfaces/) para consultar la lista completa de capacidades, interfaces WIT, efectos de herramientas y límites.
- Configura plugins integrados en [Chat de IA y proveedores](/es/docs/guide/ai-chat/), [Orbs](/es/docs/guide/orbs/), [Dictado](/es/docs/guide/dictation/) y [Transcripción de reuniones](/es/docs/guide/meeting-transcription/).
