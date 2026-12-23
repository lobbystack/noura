---
title: Qué es Noura
navLabel: Qué es Noura
description: Descubre cómo Noura guarda notas, tareas, proyectos, calendario, voz e IA en una carpeta normal que te pertenece, donde todo es un plugin.
tab: getting-started
group: Empieza aquí
order: 2
contentType: Conceptual
---

Noura es un espacio de trabajo de escritorio de código abierto bajo licencia MIT para personas e IA. Abre cualquier carpeta en tu ordenador y empieza a escribir notas en Markdown de inmediato. Los espacios de trabajo cerrados y con formatos propietarios encierran tu segundo cerebro personal o el conocimiento de tu empresa en nubes y bases de datos privadas. Noura lo guarda todo como archivos Markdown simples en una carpeta que es tuya.

Todo fuera de los archivos y el editor es un plugin. Noura incluye ocho plugins integrados: Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs. Actívalos o desactívalos por carpeta, instala plugins de la comunidad o añade los tuyos para cubrir lo que tú o tu empresa necesitéis: temporizadores Pomodoro, chat de equipo, llamadas, CRM o herramientas internas. Cada plugin guarda sus datos como Markdown simple en la misma carpeta.

Como todo es Markdown y la IA lee y escribe Markdown con fiabilidad, la IA puede gestionar todo tu segundo cerebro personal o tu empresa directamente en una carpeta. Puede crear y asignar tareas, escribir y actualizar documentación, organizar proyectos, guardar datos que quieras que recuerde y ayudar a crear nuevos plugins para tu espacio de trabajo.

> [!NOTE] Para probar Noura, sigue [Instalar y empezar](/es/docs/getting-started/quickstart/) y abre tu primera carpeta. Para ver los detalles de la estructura de carpetas y `.noura/`, consulta [Cómo funcionan los espacios de trabajo](/es/docs/getting-started/how-workspaces-work/).

## Una carpeta, archivos que te pertenecen

Tu segundo cerebro personal o espacio de empresa vive en el disco como archivos normales que siguen siendo legibles fuera de Noura. Cada nota, tarea, proyecto, evento, transcripción, chat y registro de plugin está en la misma carpeta. No necesitas una cuenta ni conexión a internet para trabajar en local, y puedes hacer copias de seguridad, versionar con Git o editar esos archivos en cualquier otra aplicación.

Un guardado termina solo cuando los bytes actualizados se escriben en disco. Los índices locales de búsqueda permanecen fuera de la carpeta del espacio de trabajo, así que si los borras, Noura los reconstruye a partir de tus archivos la próxima vez que la abras. Los ID estables mantienen los enlaces funcionando tras mover o renombrar archivos. El documento público [Formato del espacio de trabajo](/es/docs/reference/workspace-format/) detalla toda la estructura y sus reglas.

## Construido sobre plugins

Noura mantiene un núcleo pequeño para los archivos y el editor Markdown. Todo lo demás es un plugin WebAssembly con los mismos límites de capacidad. Hoy incluye ocho plugins integrados: Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs. Cada uno es opcional y reemplazable por espacio de trabajo.

Como todas las funciones fuera de los archivos y el editor viven en plugins, Noura se adapta a cómo trabajas tú o tu empresa. Instala plugins de la comunidad, crea los tuyos en TypeScript o Rust o pídele a un Orb que te ayude a construir uno nuevo. Los plugins pueden añadir temporizadores Pomodoro, chat de equipo, llamadas, CRM o herramientas internas. Todos guardan su estado persistente en Markdown dentro de la misma carpeta.

Puedes cambiar qué plugins están activos en cada carpeta desde **Settings > Plugins** sin usar la terminal. Activar un plugin añade sus vistas a la aplicación y pone sus herramientas a disposición de la IA bajo tus reglas de aprobación. La lista activa se guarda en `enabled_plugins` dentro de `.noura/workspace.yaml`. Los espacios nuevos activan `calendar`, `dictation`, `graph`, `projects`, `tasks` y `transcription` de forma predeterminada, mientras que `chat` y `orbs` permanecen desactivados hasta que los actives.

Las aprobaciones de permisos se guardan en la carpeta de datos de tu dispositivo, nunca dentro del propio espacio de trabajo, así que otra persona que edite una carpeta sincronizada no puede conceder permisos en tu ordenador. Desactivar un plugin oculta sus vistas y detiene sus herramientas, pero deja sus archivos en el disco. Consulta [Descripción general de plugins](/es/docs/plugins/overview/) para gestionar o instalar plugins, o [Crear un plugin](/es/docs/plugins/build/) para desarrollar uno en TypeScript o Rust.

## Personas e IA en la misma carpeta

Los modelos de IA leen, editan y escriben Markdown simple de forma fiable. Como cada nota, tarea, proyecto, documento, transcripción y plugin de Noura guarda su estado en Markdown dentro de una única carpeta, la IA puede gestionar directamente todo tu espacio personal o de empresa. En el chat o mediante rutinas automáticas, la IA puede:

- Crear, actualizar y asignar tareas junto a tus notas y transcripciones de reuniones
- Escribir y actualizar documentación y organizar proyectos entre carpetas
- Guardar hechos, decisiones y preferencias que quieras que recuerde en archivos Markdown simples
- Ayudar a personalizar Noura creando nuevos plugins para tu espacio de trabajo

El plugin **Chat** añade el chat del espacio de trabajo y el plugin **Orbs** añade los Orbs. Los Orbs son rutinas de IA guardadas como archivos Markdown con herramientas declaradas, un modo de aprobación y disparadores opcionales por horario o evento como `transcription.finished`. Además de ejecutar rutinas periódicas sobre tu carpeta, los Orbs pueden ayudarte a crear plugins adaptados a tu espacio de trabajo.

Puedes añadir claves API de cualquiera de los 303 proveedores de texto incluidos desde `models.dev`, iniciar sesión con una suscripción ChatGPT Plus o Pro, o ejecutar modelos locales sin conexión mediante Ollama o un servidor compatible con OpenAI. Las claves API se guardan en el almacén de credenciales de tu sistema operativo, nunca en archivos del espacio de trabajo, índices, registros ni instantáneas de sincronización.

El núcleo de Noura verifica cada llamada a herramientas fuera del entorno aislado del plugin. Los chats empiezan en **Auto**, que ejecuta lecturas y cambios reversibles y pide confirmación para acciones importantes. Cambia a **Ask** si prefieres que pregunte antes de cada cambio. El rastreo de origen (*taint tracking*) marca resultados no confiables de fuentes como `web`, `member`, `plugin`, `mcp`, `command`, `download` y `browser`, y pausa antes de realizar llamadas salientes que incluyan texto del espacio de trabajo.

Para clientes de IA externos, Noura incluye un servidor Model Context Protocol (MCP) integrado por stdio (`noura mcp` y `noura-mcp`). Expone 7 herramientas del núcleo más las herramientas aprobadas de los plugins activos para un espacio de trabajo a la vez. Los clientes MCP externos se ejecutan sin pedir confirmación por llamada, así que conecta únicamente aplicaciones de confianza. Consulta [Chat de IA y proveedores](/es/docs/guide/ai-chat/), [Orbs](/es/docs/guide/orbs/) y [Servidor MCP](/es/docs/guide/mcp-server/) para más detalles.

## Sincronización cifrada opcional

Los espacios de trabajo locales no requieren cuenta ni tienen límites de cantidad o tamaño de archivo. Para sincronizar entre dispositivos o trabajar con otras personas, activa la sincronización cifrada de extremo a extremo con el servicio alojado de Noura (`https://sync.noura.app`) o tu propia instancia del servidor con licencia MIT.

Los dispositivos cifran cada archivo antes de subirlo y conservan todas las claves de descifrado. El servidor almacena solo texto cifrado y metadatos de enrutamiento. Los planes alojados permiten dispositivos ilimitados por cuenta, hasta 4 miembros por espacio en Free y hasta 20 miembros en Standard y Plus. El autoalojamiento funciona con SQLite o PostgreSQL sin límites de plan. Propietarios y administradores pueden asignar roles (Owner, Admin, Editor, Viewer), restringir el acceso a subcarpetas y compartir enlaces de notas de solo lectura con caducidad. Consulta [Sincronización cifrada](/es/docs/guide/encrypted-sync/) y [Autoalojamiento](/es/docs/self-hosting/overview/).

## Siguientes pasos

- [Instalar y empezar](/es/docs/getting-started/quickstart/): descarga Noura, abre una carpeta y escribe tu primera nota.
- [Cómo funcionan los espacios de trabajo](/es/docs/getting-started/how-workspaces-work/): qué vive en `.noura/`, cómo sobreviven los ID a los cambios de ruta y cómo se gestionan las ediciones externas.
- [Tareas](/es/docs/guide/tasks/), [Proyectos](/es/docs/guide/projects/) y [Calendario](/es/docs/guide/calendar/): trabaja con tareas, tableros de proyecto y eventos en Markdown simple.
- [Sincronización cifrada](/es/docs/guide/encrypted-sync/): compara planes alojados, configura dispositivos y gestiona kits de recuperación.
- [Crear un plugin](/es/docs/plugins/build/): escribe y prueba tu propio plugin WebAssembly.
