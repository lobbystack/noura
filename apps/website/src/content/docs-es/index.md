---
title: Documentación de Noura
navLabel: Resumen
description: Instala Noura, organiza un espacio de trabajo basado en archivos simples, activa plugins, sincroniza entre dispositivos y amplía la aplicación.
tab: getting-started
group: Resumen
order: 1
contentType: Landing
---

Noura es el espacio de trabajo de escritorio abierto y con licencia MIT para personas e IA. Guarda tu segundo cerebro personal o el conocimiento de tu empresa como archivos Markdown simples en una carpeta que es tuya. Como todo es Markdown, la IA puede gestionar esa carpeta directamente para crear y asignar tareas, redactar documentación, organizar proyectos y guardar lo que quieras que recuerde.

Todo fuera de los archivos y el editor es un plugin. Noura incluye siete plugins integrados para Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones e IA, y crece mediante plugins de la comunidad, propios o creados con Orbs para herramientas como temporizadores Pomodoro, chat de equipo, llamadas o CRM.

## Primeros pasos

Empieza aquí para instalar Noura y entender cómo funciona una carpeta de espacio de trabajo.

- [Qué es Noura](/es/docs/getting-started/what-is-noura/): cómo una sola carpeta Markdown, un núcleo pequeño en Rust, plugins WebAssembly, IA nativa en Markdown y sincronización cifrada forman un cerebro abierto para tu vida o empresa.
- [Instalar y empezar](/es/docs/getting-started/quickstart/): descarga Noura para macOS, Windows o Linux, abre una carpeta y escribe tu primera nota.
- [Cómo funcionan los espacios de trabajo](/es/docs/getting-started/how-workspaces-work/): qué vive en `.noura/`, qué permanece en tu dispositivo y cómo gestiona Noura los cambios de ruta y las ediciones externas.

## Uso de Noura

Guías para notas, archivos, planificación, voz, IA, Orbs, MCP, sincronización y permisos.

- [Notas y Markdown](/es/docs/guide/notes-and-markdown/): da formato al texto en el editor de vista previa en vivo, añade enlaces e incrustaciones, usa bloques destacados y resuelve conflictos de edición.
- [Archivos y búsqueda](/es/docs/guide/files-and-search/): busca por nombre de archivo o texto completo, filtra resultados, ignora carpetas y abre archivos PDF e imágenes.
- [Atajos de teclado](/es/docs/guide/keyboard-shortcuts/): combinaciones predeterminadas para macOS, Windows y Linux.
- [Grafo](/es/docs/guide/graph/): mira cómo se enlazan tus archivos, busca en el mapa y elige qué tipos de archivo se muestran.
- [Tareas](/es/docs/guide/tasks/): crea tareas, filtra vistas, edita detalles y subtareas y revisa el formato de archivo de las tareas.
- [Proyectos](/es/docs/guide/projects/): agrupa tareas y archivos existentes en tableros, listas y carpetas de proyecto.
- [Calendario](/es/docs/guide/calendar/): gestiona calendarios y eventos y consulta tareas con fecha por mes, semana o día.
- [Dictado](/es/docs/guide/dictation/): descarga modelos de voz locales y dicta en Noura o en cualquier aplicación de escritorio sin conexión.
- [Transcripción de reuniones](/es/docs/guide/meeting-transcription/): graba el micrófono y el audio del sistema en local y guarda transcripciones y resúmenes en Markdown.
- [Chat de IA y proveedores](/es/docs/guide/ai-chat/): conecta proveedores en la nube, ChatGPT Plus o Pro, u Ollama para chatear con tu espacio de trabajo.
- [Orbs](/es/docs/guide/orbs/): define rutinas de IA programadas o activadas por eventos en Markdown para gestionar tareas, documentos, memoria y nuevos plugins con permisos firmados y protección Regla de dos.
- [Servidor MCP](/es/docs/guide/mcp-server/): conecta clientes de IA externos por stdio mediante el protocolo Model Context Protocol.
- [Sincronización cifrada](/es/docs/guide/encrypted-sync/): sincroniza espacios de trabajo con cifrado de extremo a extremo, compara planes alojados y gestiona kits de recuperación.
- [Compartir y permisos](/es/docs/guide/sharing-and-permissions/): invita a miembros, asigna roles, restringe subcarpetas y comparte enlaces de notas de solo lectura con caducidad.

## Núcleo y plugins de un vistazo

Los archivos, la búsqueda, el editor Markdown y los visores de PDF e imágenes siempre se ejecutan en el núcleo Rust de Noura. Todo lo demás se distribuye como un plugin WebAssembly opcional bajo los mismos límites de capacidad que los plugins de terceros.

| Capa | Funciones | Estado en espacios nuevos |
| --- | --- | --- |
| Núcleo Rust | Árbol de archivos, búsqueda por nombre y texto completo, editor Markdown en vivo, visor de PDF, visor de imágenes, **Settings** | Siempre activo |
| Plugins integrados | Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción | Activados |
| Plugin de IA | Chat de IA, ajustes de proveedores, Orbs | Desactivado hasta que lo actives en `Settings > Plugins` |

## Plugins, autoalojamiento y referencia

Crea plugins WebAssembly, ejecuta tu propio servidor de sincronización o consulta las especificaciones de formato y la guía de solución de problemas.

- [Descripción general de plugins](/es/docs/plugins/overview/): cómo amplían Noura en Markdown los plugins WebAssembly integrados, comunitarios o propios, y cómo funcionan los permisos por dispositivo.
- [Crear un plugin](/es/docs/plugins/build/): escribe, prueba y empaqueta un plugin WebAssembly en TypeScript o Rust, o usa Orbs para personalizar plugins en tu espacio de trabajo.
- [Capacidades e interfaces](/es/docs/plugins/capabilities-and-interfaces/): los permisos que declaran los plugins y las API del host que invocan.
- [Autoalojamiento](/es/docs/self-hosting/overview/): ejecuta el servidor de sincronización con licencia MIT para tus dispositivos o equipo.
- [Configuración del servidor](/es/docs/self-hosting/configuration/): variables de entorno, opciones de almacenamiento y comprobaciones de despliegue.
- [Formato del espacio de trabajo](/es/docs/reference/workspace-format/): manifiesto, frontmatter, enlaces y reglas de configuración.
- [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/): límites de confianza, aislamiento y reglas de almacenamiento.
- [Solución de problemas](/es/docs/reference/troubleshooting/): resuelve problemas habituales de archivos, sincronización, indexación, plugins, voz, IA y arranque.
