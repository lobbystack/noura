---
title: Tareas
navLabel: Tareas
description: Activa el plugin Tasks, crea y filtra tareas, edita detalles y subtareas en el panel derecho y revisa el formato de archivo Markdown.
tab: guide
group: Tareas y planificación
order: 4
contentType: How-to
---

El plugin **Tasks** viene integrado en Noura como un plugin WebAssembly y guarda cada tarea como un archivo Markdown en tu espacio de trabajo. Cada tarea tiene un `id` estable en su frontmatter YAML, así que mover o renombrar el archivo no rompe los enlaces a proyectos ni a notas de origen.

## Activar Tasks en un espacio de trabajo

Los espacios nuevos activan Tasks de forma predeterminada en `enabled_plugins` dentro de `.noura/workspace.yaml`. Puedes activarlo o desactivarlo por carpeta para mantener despejada una carpeta personal de consulta mientras una de trabajo gestiona tareas.

1. Abre **Settings > Plugins**.
2. Activa **Tasks** para el espacio de trabajo actual.
3. Cierra los ajustes para abrir la página **Tasks** desde el carril de navegación izquierdo.

Desactivar Tasks oculta su página y detiene sus herramientas, pero deja todos los archivos `.md` de tareas intactos en el disco.

## Crear una tarea

Haz clic en **New task** en la cabecera de la página Tasks, o pulsa <kbd>⌘K</kbd> en macOS (<kbd>Ctrl+K</kbd> en Windows y Linux) fuera de una nota y ejecuta **New task**. En el campo **New task name**, escribe el nombre y pulsa <kbd>↩</kbd> / <kbd>Enter</kbd>. Noura guarda la tarea en `Tasks/` (o en una carpeta `tasks/` en minúsculas si ya existe).

Cuando el chat de IA o el servidor MCP están activos, los asistentes pueden invocar las herramientas `list`, `create`, `update` y `complete` del plugin Tasks, y otros plugins pueden usar sus comandos `create`, `update`, `complete`, `reopen` y `list`.

## Explorar vistas y filtrar tareas

La barra lateral de Tasks muestra cuatro vistas integradas junto a una vista por proyecto y otra por carpeta, cada una con el recuento de tareas abiertas.

- **Today**: tareas con fecha de hoy o vencidas.
- **Next 7 days**: tareas vencidas y con vencimiento en los próximos siete días.
- **All**: todas las tareas abiertas del espacio de trabajo.
- **Completed**: tareas completadas y canceladas.
- **Proyectos y carpetas**: entradas dedicadas para cada proyecto y cada carpeta con archivos de tareas.

Dentro de cada vista, las tareas se agrupan en **Overdue**, **Today**, **Upcoming**, **No date** y **Completed**. Cada fila incluye un menú para abrir, renombrar, marcar o mover el archivo a la papelera.

Haz clic en **Filters** en la cabecera para acotar la vista actual. Puedes combinar filtros por estado, proyecto (cualquiera, ninguno o uno concreto), responsable (cualquiera, ninguno o un nombre sin distinguir mayúsculas), carpeta y fecha de vencimiento (**Due on or before**). Los filtros activos siguen visibles sobre la lista hasta que los limpies.

## Editar detalles y subtareas

Selecciona cualquier tarea para abrir sus detalles en el panel derecho junto a la lista. Cada cambio se escribe directamente en el archivo Markdown de la tarea tras comprobar su revisión. Si otra aplicación modificó el archivo, Noura te pide recargar en lugar de sobrescribir la versión más reciente.

- **Fila superior**: edita **Due date**, **Status** y **Priority** lado a lado, o abre **More** para **Open in editor** y **Move to Trash**.
- **Título y descripción**: edita el título (el nombre del archivo sin `.md`) y las notas del cuerpo en el mismo sitio.
- **Subtareas**: marca, renombra, elimina o pulsa **Add subtask** para gestionar los elementos de la lista. Las subtareas se guardan como el bloque final de líneas `- [ ]` y `- [x]` al terminar el cuerpo Markdown de la tarea, de modo que el archivo sigue siendo legible en cualquier editor de texto.
- **Proyecto y responsable**: vincula la tarea a un proyecto o asígnala a una persona.

## Formato de archivo Markdown de tareas

Los archivos de tareas incluyen `id`, `type: task`, marcas de tiempo y estas propiedades en frontmatter:

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Resumir los cambios visibles para el usuario.

- [ ] Revisar notas de la versión
- [x] Verificar enlaces del instalador
```

| Propiedad | Valores permitidos | Predeterminado |
| --- | --- | --- |
| `status` | `todo`, `in-progress`, `done`, `cancelled` | `todo` |
| `priority` | `low`, `medium`, `high`, `urgent` | `medium` |
| `assignee` | Texto o vacío | Vacío |
| `project` | Enlace de referencia a un proyecto (por ejemplo, `[[Garden]]`) | Vacío |
| `source` | Enlace de referencia a cualquier nota, reunión o archivo | Vacío |
| `due` | Fecha (`YYYY-MM-DD`) o marca de tiempo RFC 3339 con desfase | Vacío |
| `kanban_order` | Clave de orden usada por las columnas del tablero del proyecto | Gestionada por el tablero |

## Siguientes pasos

Agrupa tareas en tableros y carpetas de proyecto, o sitúa las fechas de vencimiento junto a eventos en un calendario.

- Organiza tareas y archivos relacionados en [Proyectos](/es/docs/guide/projects/).
- Visualiza tareas con fecha junto a eventos en [Calendario](/es/docs/guide/calendar/).
- Consulta las reglas de esquema en [Formato del espacio de trabajo](/es/docs/reference/workspace-format/).
