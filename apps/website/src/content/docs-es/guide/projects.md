---
title: Proyectos
navLabel: Proyectos
description: Crea proyectos, gestiona pestañas de tablero, lista y archivos, agrupa tareas existentes sin duplicarlas y revisa el formato Markdown de proyectos.
tab: guide
group: Tareas y planificación
order: 5
contentType: How-to
---

El plugin **Proyectos** agrupa tareas relacionadas, una nota de resumen y archivos de apoyo dentro de una misma carpeta del espacio de trabajo. Al mover una tarjeta en un tablero se llama al comando `update` del plugin **Tareas** y se actualiza el archivo Markdown de esa tarea directamente en el disco.

## Activar Proyectos en un espacio de trabajo

Elige Proyectos al crear un espacio de trabajo, o añádelo después:

1. Abre **Ajustes > Complementos**.
2. Haz clic en **Añadir** junto a **Proyectos**. Si ya está en este equipo, activa su interruptor.
3. Cierra los ajustes para abrir la página **Proyectos** desde el carril de navegación izquierdo.

Proyectos funciona por su cuenta si solo necesitas carpetas y seguimiento de estado. Activa también **Tareas** para ver y mover las tareas del proyecto en las vistas **Tablero** y **Lista**. Si Tareas está desactivado, esas secciones te invitan a activarlo en ajustes.

## Crear un proyecto

Haz clic en **Nuevo proyecto** debajo de los proyectos en la barra lateral, o en la página Proyectos si todavía no tienes ninguno. También puedes pulsar <kbd>⌘K</kbd> en macOS (<kbd>Ctrl+K</kbd> en Windows y Linux) y ejecutar **Nuevo proyecto**. Escribe un nombre y confirma para crear la carpeta y la nota de resumen en `Projects/<name>/<name>.md` (o dentro de una carpeta `projects/` existente en minúsculas).

Elige el estado del proyecto en el selector superior de la página:

- **Planificado** (predeterminado para proyectos nuevos)
- **Activo**
- **En espera**
- **Completado**
- **Cancelado**

Cada estado tiene un color fijo en la barra lateral: **Activo** es azul, **En espera** es naranja, **Completado** es verde, **Cancelado** es rojo y **Planificado** es gris.

## Cambiar entre Tablero, Lista y Archivos

Selecciona cualquier proyecto en la barra lateral para abrir su espacio a pantalla completa y alterna entre tres vistas en la parte superior.

| Vista | Qué muestra |
| --- | --- |
| **Tablero** | Tareas del proyecto en columnas de estado (**Por hacer**, **En curso**, **Hecho**, **Cancelado**) con orden por arrastrar y soltar guardado en `kanban_order`. |
| **Lista** | Todas las tareas vinculadas al proyecto con estado, prioridad, responsable y fecha de vencimiento. |
| **Archivos** | Todas las notas, PDF, imágenes y adjuntos guardados dentro de la carpeta del proyecto. |

Para añadir una tarea desde un proyecto, pulsa el botón de tarea del proyecto para abrir **Nombre de la nueva tarea**. Noura vincula la nueva tarea automáticamente a ese proyecto.

Al abrir el archivo `.md` de resumen de un proyecto en el editor Markdown, haz clic en **Abrir proyecto** en la cabecera para ir a su página, donde puedes consultar o cambiar su estado. Eliminar un proyecto pide confirmación antes, y cada edición comprueba la revisión BLAKE3 del archivo para no sobrescribir cambios externos.

## Cómo se conecta Proyectos con tareas existentes

Cualquier archivo de tarea cuya propiedad `project` del frontmatter referencie un proyecto (por ejemplo, `[[Garden]]`) pertenece automáticamente a ese proyecto, aunque el archivo viva en `Tasks/` u otra carpeta.

- Arrastrar una tarjeta entre columnas en **Tablero** actualiza `status` y `kanban_order` directamente en el archivo `.md` de esa tarea.
- Renombrar o mover la carpeta del proyecto conserva su `id` estable y Noura actualiza los enlaces entrantes `[[...]]` para mantener las tareas vinculadas.
- Como la pestaña **Archivos** refleja la carpeta real en el disco, cualquier nota de reunión, PDF o recurso que guardes en `Projects/<name>/` aparece ahí de inmediato.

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

Cuando el chat de IA o el servidor MCP están activos, los asistentes también pueden listar, crear y actualizar proyectos mediante las herramientas del plugin Proyectos. Desactivar Proyectos oculta su página, pero deja intactas las carpetas, notas de resumen y archivos de tareas vinculados.

## Siguientes pasos

Conecta tus proyectos con listas de tareas, calendarios y ajustes de plugins.

- Gestiona detalles, filtros y subtareas en [Tareas](/es/docs/guide/tasks/).
- Sitúa fechas de vencimiento e hitos en un calendario con [Calendario](/es/docs/guide/calendar/).
- Revisa las reglas generales en [Formato del espacio de trabajo](/es/docs/reference/workspace-format/).
