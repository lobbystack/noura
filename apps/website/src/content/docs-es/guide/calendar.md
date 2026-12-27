---
title: Calendario
navLabel: Calendario
description: Activa Calendario, alterna entre vistas de mes, semana y día, crea calendarios y eventos con color y muestra tareas con fecha junto a tus eventos.
tab: guide
group: Tareas y planificación
order: 6
contentType: How-to
---

El plugin **Calendario** examina tu espacio de trabajo sin conexión y muestra cada objeto con una propiedad `due`, `date` o `start` en las vistas **Mes**, **Semana** y **Día**. Tus propios calendarios y eventos viven como archivos Markdown normales en `Calendars/` y `Events/`, mientras que las tareas con fecha y otros objetos de plugins aparecen automáticamente en calendarios integrados.

## Activar Calendario en un espacio de trabajo

Los espacios nuevos activan Calendario de forma predeterminada en `.noura/workspace.yaml`. Para alternarlo por espacio de trabajo:

1. Abre **Ajustes > Complementos**.
2. Activa **Calendario** para el espacio de trabajo actual.
3. Cierra los ajustes para abrir la página **Calendario** desde el carril de navegación izquierdo.

## Cambiar entre las vistas Mes, Semana y Día

Usa el selector de vista en la cabecera de Calendario para elegir cuánto tiempo se muestra en pantalla:

- **Mes**: cuadrícula de seis semanas de domingo a sábado alrededor del mes seleccionado.
- **Semana**: siete días de domingo a sábado.
- **Día**: un solo día enfocado.

Usa **Mes anterior** y **Mes siguiente** (o sus equivalentes para la semana y el día) para retroceder o avanzar, y pulsa **Hoy** para volver al instante a la fecha actual en la zona horaria de tu dispositivo. Cada vista muestra hasta 5.000 entradas.

## Crear y gestionar calendarios

Tus calendarios personalizados son archivos Markdown guardados en `Calendars/`. La barra lateral lista cada calendario personalizado junto a los calendarios integrados generados para otros tipos de objetos con fecha (como **Tareas**).

- Cada entrada usa el color de su calendario: `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown` o `gray` (`blue` por defecto).
- Desmarca cualquier calendario en la barra lateral para ocultar sus entradas en las vistas de mes, semana y día. Las preferencias de visibilidad se guardan en `.noura/settings/calendar.yaml` y se sincronizan con el espacio de trabajo.

## Crear, inspeccionar y editar eventos

Los eventos de calendario viven como archivos Markdown en `Events/`, vinculados a su calendario padre por ID estable.

- Haz clic en cualquier entrada de la cuadrícula para abrir una ventana emergente junto a ella.
- Los elementos **event** personalizados se editan ahí mismo y se guardan directamente en su archivo Markdown.
- Otros elementos con fecha, como tareas, muestran su título y horario con un botón **Abrir** para saltar al archivo o vista del plugin correspondiente.

Define `start` como fecha (`YYYY-MM-DD`) para un evento de todo el día, o usa una marca de tiempo RFC 3339 con desfase explícito para un evento con hora. Añade un valor opcional `end` con el mismo formato para eventos de varios días o con duración.

## Mover un evento

- **Arrastra** un evento a otro día o, en las vistas Semana y Día, a otra hora. La hora cambia en pasos de 15 minutos.
- **Arrastra su borde inferior** en las vistas Semana y Día para cambiar cuándo termina.
- **Con el teclado**: selecciona un evento y pulsa una flecha mientras mantienes <kbd>⌥</kbd> en macOS o <kbd>Ctrl</kbd> en Windows y Linux. Añade <kbd>⇧</kbd> (<kbd>Shift</kbd>) para mover solo el final.

Pulsa <kbd>Escape</kbd> mientras arrastras para cancelar. Después de mover un evento, elige **Deshacer** en el aviso o pulsa <kbd>⌘Z</kbd> (<kbd>Ctrl+Z</kbd>).

Las tareas y las reuniones no se mueven, porque Calendar no puede modificar sus archivos. Tampoco se mueve un evento con una regla de repetición, como una propiedad `rrule` de otra aplicación. Aun así, puedes cambiar su hora en su ventana emergente.

## Mostrar tareas con fecha junto a eventos

Calendario funciona entre plugins sin duplicar archivos. Cualquier objeto del espacio de trabajo con propiedad `due`, `date` o `start` aparece automáticamente en la cuadrícula, incluidas las tareas creadas con el plugin **Tareas**.

- Las tareas aparecen bajo un calendario integrado **Tareas** en la barra lateral para que puedas mostrarlas u ocultarlas independientemente de tus calendarios de eventos.
- Calendario solo escribe en sus propios archivos `calendar` y `event` y en `.noura/settings/calendar.yaml`. Actualizar o eliminar una tarea se hace en el archivo propio de la tarea.

## Formato de archivo Markdown de calendarios y eventos

Un archivo de calendario guarda su nombre visible en el nombre del archivo y su color en el frontmatter:

```markdown
---
id: calendar_01k00000000000000000000000
type: calendar
color: blue
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---
```

Un archivo de evento apunta a su calendario mediante el `id` estable de ese calendario:

```markdown
---
id: event_01k00000000000000000000000
type: event
calendar: calendar_01k00000000000000000000000
start: 2026-09-04T14:00:00-04:00
end: 2026-09-04T15:00:00-04:00
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Revisar los hitos de la versión y los problemas abiertos.
```

| Tipo | Propiedad | Valores permitidos | Predeterminado |
| --- | --- | --- | --- |
| `calendar` | `color` | `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, `gray` | `blue` |
| `event` | `calendar` | `id` estable de un archivo `calendar` | Obligatorio |
| `event` | `start` | `YYYY-MM-DD` (todo el día) o marca RFC 3339 con desfase | Obligatorio |
| `event` | `end` | `YYYY-MM-DD` o marca RFC 3339 con desfase | Vacío |

## Siguientes pasos

Combina Calendario con tareas, proyectos y ajustes de plugins.

- Gestiona fechas de vencimiento y subtareas en [Tareas](/es/docs/guide/tasks/).
- Sigue los hitos dentro de carpetas de proyecto en [Proyectos](/es/docs/guide/projects/).
- Revisa las reglas comunes de fechas y frontmatter en [Formato del espacio de trabajo](/es/docs/reference/workspace-format/).
