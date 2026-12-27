---
title: Cómo funcionan los espacios de trabajo de Noura
navLabel: Cómo funcionan los espacios
description: Cómo guarda Noura los datos en carpetas normales, separa los índices locales de los archivos, conserva los ID al mover archivos y gestiona ediciones externas.
tab: getting-started
group: Empieza aquí
order: 4
contentType: Conceptual
---

Un espacio de trabajo de Noura es una carpeta normal en tu ordenador con un manifiesto en `.noura/workspace.yaml`. Los archivos en el disco son la fuente de verdad. Cada índice de base de datos y caché permanece fuera del espacio de trabajo para que Noura pueda reconstruirlos cuando sea necesario.

## Los archivos van primero

Un guardado solo termina cuando los bytes actualizados llegan al disco, no cuando se actualiza antes una caché o fila de base de datos. Cada nota, tarea, proyecto, evento, transcripción y chat es un archivo normal que puedes leer, respaldar, versionar en Git o editar en otra aplicación.

El manifiesto no guarda un nombre visible. Noura usa el nombre de la carpeta, así que renombrar la carpeta renombra el espacio de trabajo. Si borras el índice local SQLite de búsqueda, Noura reconstruye el mismo estado a partir de tus archivos la próxima vez que abras la carpeta.

## Qué hay dentro de `.noura/`

Los metadatos del espacio de trabajo se guardan en `.noura/` para mantener la raíz de la carpeta limpia para tus archivos. La mayoría se queda en tu dispositivo y unas pocas subcarpetas se sincronizan.

| Ruta | Propósito | Se sincroniza |
| --- | --- | --- |
| `.noura/workspace.yaml` | Manifiesto del espacio (`id`, `format_version`, `created`, `updated`, `enabled_plugins`, `ignore`) | Local |
| `.noura/settings/` | Ajustes de plugins del espacio como `calendar.yaml` y `transcription.yaml`, además de `noura.yaml` | Sí |
| `.noura/grants/` y `.noura/approvals/` | Concesiones firmadas para Orbs y aprobaciones de llamadas individuales | Sí |
| `.noura/history/<object-id>/` | Instantáneas guardadas al conciliar ediciones externas en objetos gestionados | No |
| `.noura/history/raw-<digest>/` | Instantáneas guardadas al resolver conflictos de notas o reemplazos externos | No |
| `.noura/trash/<timestamp>/` | Papelera de respaldo cuando la papelera del sistema no está disponible | No |
| `.noura/chat-mutations/` | Archivos temporales de intención para recuperar escrituras de chat tras un fallo | No |
| `.noura/undo/<run-id>/` | Copias de seguridad para deshacer ejecuciones de IA (se borran tras 30 días o al superar `500 MB`) | No |
| `.noura/sync/` | Registros de sincronización por dispositivo | No |
| `.noura/browser-storage/` | Registros de almacenamiento usados solo en compilaciones de navegador | No |

## Qué permanece fuera del espacio de trabajo

El estado local del dispositivo y los secretos no entran en la carpeta del espacio de trabajo; se guardan en los directorios estándar del sistema operativo.

En la carpeta local de datos de `org.noura.Noura`, Noura guarda `workspaces/<workspace-id>/index.sqlite`, `preferences.json` (apariencia, tamaño de texto, ancho de línea, zoom, corrección ortográfica y estado de la barra lateral), `recent-workspaces.json` y ajustes locales de plugins en `plugin-settings/<plugin-id>.yaml` (por ejemplo, ajustes de Dictado).

Las claves API de proveedores y otros secretos viven en el llavero o gestor de credenciales de tu sistema operativo. Noura nunca entrega credenciales sin cifrar a los plugins ni las escribe en archivos del espacio, SQLite ni registros.

## Los ID estables sobreviven a movimientos y cambios de nombre

La ruta de un archivo solo indica dónde está en este momento. Los archivos Markdown gestionados incluyen `id` y `type` en su frontmatter para que Noura siga reconociéndolos tras moverlos o renombrarlos.

```markdown
---
id: task_01k...
type: task
status: todo
priority: medium
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Resumir los cambios visibles para el usuario.
```

- Cada `id` combina un prefijo de tipo en minúsculas, `_` y un ULID en minúsculas.
- Si mueves o renombras un archivo gestionado desde Noura, tu explorador de archivos o Git, su `id` no cambia. Noura actualiza los enlaces wiki (`[[...]]`) que apuntan a él y deja el resto de cada archivo idéntico byte a byte.
- Los archivos Markdown simples sin `id` ni `type` permanecen sin gestionar hasta que los adoptes.
- Los objetos nuevos se guardan por defecto en carpetas en plural con mayúscula inicial (`Notes/`, `Tasks/`, `Projects/<title>/<title>.md`, `Meetings/<title>/`, `Calendars/`, `Events/` y `Chats/`). Si ya existe una carpeta en minúsculas como `notes/`, Noura la usa en lugar de crear un duplicado.
- Los enlaces entrantes (*backlinks*) y menciones sin enlazar salen del índice de búsqueda, no de campos ocultos en tus notas.

> [!TIP] Desactivar un plugin como Tareas o Calendario deja sus archivos como Markdown gestionado válido con todas sus propiedades intactas.

## Archivos ignorados y carpetas ocultas

Noura excluye de forma predeterminada las carpetas internas y de compilación del árbol de archivos y del índice de búsqueda. Puedes añadir más exclusiones con sintaxis `.gitignore`.

- Noura omite `.noura/`, `.git/`, cualquier archivo o carpeta que empiece por punto y las carpetas `node_modules/` y `target/` en el nivel raíz.
- Los marcadores de almacenamiento en la nube como `.Note.md.icloud` siguen apareciendo como archivos no descargados en lugar de ocultarse.
- La sincronización cifrada hace excepciones para `.noura/settings/`, `.noura/grants/`, `.noura/approvals/`, `.agents/skills/` y los marcadores `.noura-domain`. Los escáneres siguen excluyendo esas rutas de los objetos del espacio de trabajo.
- Añade patrones `.gitignore` adicionales en `Ajustes > Espacio de trabajo` bajo **Archivos ignorados** (por ejemplo, `drafts/`). Noura los guarda en `ignore` dentro de `.noura/workspace.yaml`.

## Ediciones externas y gestión de conflictos

Puedes editar archivos del espacio de trabajo en otra aplicación mientras Noura está abierto. Noura vigila la carpeta y comprueba revisiones de contenido (hashes BLAKE3 de los bytes del archivo) para no sobrescribir cambios en silencio.

Cuando otra aplicación edita una parte distinta de una nota abierta, el guardado automático combina el cambio y conserva los saltos de línea intactos, cualquier marca de orden de bytes (BOM) y si el archivo termina en salto de línea.

Cuando otra aplicación edita las mismas líneas que tú cambiaste, el guardado automático se pausa y abre **Elige una versión**. Compara **Mi versión** y **Versión del archivo**, y elige **Seguir editando**, **Usar la del archivo** o **Usar la mía**. Antes de reemplazar nada, Noura guarda una copia en `.noura/history/`.

Si el frontmatter tiene YAML no válido o valores `id` y `type` incoherentes, Noura deja el archivo intacto en el disco. Sigue apareciendo en búsquedas sin formato y se abre como código fuente con un aviso para que puedas corregirlo.

Si dos archivos comparten el mismo `id`, Noura deja ambos intactos y detiene las acciones que buscan objetos por ID con `identity_conflict` hasta que resuelvas el duplicado.

## Siguientes pasos

- [Archivos y búsqueda](/es/docs/guide/files-and-search/): gestiona archivos, patrones de exclusión y filtros de búsqueda.
- [Sincronización cifrada](/es/docs/guide/encrypted-sync/): comparte espacios de trabajo entre dispositivos y personas.
- [Formato del espacio de trabajo](/es/docs/reference/workspace-format/): especificación completa del formato.
