---
title: Proyectos
navLabel: Proyectos
description: Crea proyectos, gestiona pestañas de tablero, lista y archivos, agrupa tareas existentes sin duplicarlas y revisa el formato Markdown de proyectos.
tab: guide
group: Tareas y planificación
order: 5
contentType: How-to
---

El plugin **Projects** agrupa tareas relacionadas, una nota de resumen y archivos de apoyo dentro de una misma carpeta del espacio de trabajo. Al mover una tarjeta en un tablero se llama al comando `update` del plugin **Tasks** y se actualiza el archivo Markdown de esa tarea directamente en el disco.

## Activar Projects en un espacio de trabajo

Los espacios nuevos activan Projects de forma predeterminada en `.noura/workspace.yaml`. Para gestionarlo manualmente:

1. Abre **Settings > Plugins**.
2. Activa **Projects** para el espacio de trabajo actual.
3. Cierra los ajustes para abrir la página **Projects** desde el carril de navegación izquierdo.

Projects funciona por su cuenta si solo necesitas carpetas y seguimiento de estado. Activa también **Tasks** para ver y mover las tareas del proyecto en las vistas **Board** y **List**. Si Tasks está desactivado, esas secciones te invitan a activarlo en ajustes.

## Crear un proyecto

Haz clic en **New project** en la cabecera de la página Projects, o pulsa <kbd>⌘K</kbd> en macOS (<kbd>Ctrl+K</kbd> en Windows y Linux) fuera de una nota y ejecuta **New project**. Escribe un nombre y confirma para crear la carpeta y la nota de resumen en `Projects/<name>/<name>.md` (o dentro de una carpeta `projects/` existente en minúsculas).

Elige el estado del proyecto en el selector superior de la página:

- **Planned** (predeterminado para proyectos nuevos)
- **Active**
- **On hold**
- **Completed**
- **Cancelled**

Cada estado tiene un color fijo en la barra lateral: `Active` es azul, `On hold` es naranja, `Completed` es verde, `Cancelled` es rojo y `Planned` es gris.

## Cambiar entre Board, List y Files

Selecciona cualquier proyecto en la barra lateral para abrir su espacio a pantalla completa y alterna entre tres vistas en la parte superior.

| Vista | Qué muestra |
| --- | --- |
| **Board** | Tareas del proyecto en columnas de estado (`To do`, `In progress`, `Done`, `Cancelled`) con orden por arrastrar y soltar guardado en `kanban_order`. |
| **List** | Todas las tareas vinculadas al proyecto con estado, prioridad, responsable y fecha de vencimiento. |
| **Files** | Todas las notas, PDF, imágenes y adjuntos guardados dentro de la carpeta del proyecto. |

Para añadir una tarea desde un proyecto, pulsa el botón de tarea del proyecto para abrir **New task name**. Noura vincula la nueva tarea automáticamente a ese proyecto.

Al abrir el archivo `.md` de resumen de un proyecto en el editor Markdown, aparece un pequeño panel junto a la nota para consultar o cambiar su estado mientras escribes. Eliminar un proyecto pide confirmación antes, y cada edición comprueba la revisión BLAKE3 del archivo para no sobrescribir cambios externos.

## Cómo se conecta Projects con tareas existentes

Cualquier archivo de tarea cuya propiedad `project` del frontmatter referencie un proyecto (por ejemplo, `[[Garden]]`) pertenece automáticamente a ese proyecto, aunque el archivo viva en `Tasks/` u otra carpeta.

- Arrastrar una tarjeta entre columnas en **Board** actualiza `status` y `kanban_order` directamente en el archivo `.md` de esa tarea.
- Renombrar o mover la carpeta del proyecto conserva su `id` estable y Noura actualiza los enlaces entrantes `[[...]]` para mantener las tareas vinculadas.
- Como la pestaña **Files** refleja la carpeta real en el disco, cualquier nota de reunión, PDF o recurso que guardes en `Projects/<name>/` aparece ahí de inmediato.

## Formato de archivo Markdown de proyectos

El archivo de resumen de un proyecto usa `type: project` y una propiedad `status` encima de tus notas en Markdown.

```markdown
---
id: project_01k00000000000000000000000
type: project
status: active
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Objetivos, hitos y enlaces a documentos de referencia para esta versión.
```

| Propiedad | Valores permitidos | Predeterminado |
| --- | --- | --- |
| `status` | `planned`, `active`, `on-hold`, `completed`, `cancelled` | `planned` |

Cuando el chat de IA o el servidor MCP están activos, los asistentes también pueden listar, crear y actualizar proyectos mediante las herramientas del plugin Projects. Desactivar Projects oculta su página, pero deja intactas las carpetas, notas de resumen y archivos de tareas vinculados.

## Siguientes pasos

Conecta tus proyectos con listas de tareas, calendarios y ajustes de plugins.

- Gestiona detalles, filtros y subtareas en [Tareas](/es/docs/guide/tasks/).
- Sitúa fechas de vencimiento e hitos en un calendario con [Calendario](/es/docs/guide/calendar/).
- Revisa las reglas generales en [Formato del espacio de trabajo](/es/docs/reference/workspace-format/).
