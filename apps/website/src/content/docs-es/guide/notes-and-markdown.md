---
title: Escribir notas y Markdown
navLabel: Notas y Markdown
description: Usa el editor Markdown en vivo, la barra de formato, enlaces, incrustaciones, bloques destacados, tablas, buscar y reemplazar, y recuperación de conflictos.
tab: guide
group: Notas y archivos
order: 1
contentType: How-to
---

Noura abre los archivos Markdown en un editor de vista previa en vivo que oculta los marcadores de formato hasta que el cursor, la selección o una coincidencia de búsqueda activa los tocan. Los archivos siguen siendo Markdown estándar en el disco, y abrir y cerrar una nota sin editarla la deja idéntica byte a byte.

## Dar formato con la barra de herramientas o atajos

La barra de formato aparece sobre cada nota Markdown editable y una barra más pequeña flota sobre el texto seleccionado. Cada botón coincide con un atajo de la lista de [Atajos de teclado](/es/docs/guide/keyboard-shortcuts/).

Usa la barra para cambiar estilos de párrafo (**Texto**, **Título 1**, **Título 2**, **Título 3**) y activar **Negrita** (`**text**`), **Cursiva** (`*text*`), **Subrayado** (`<u>text</u>`) o **Tachado** (`~~text~~`). También puedes insertar **Enlace**, **Cita**, **Código en línea**, **Lista con viñetas**, **Lista numerada** o **Lista de verificación**, y usar **Deshacer**, **Rehacer** o **Buscar** al final de la barra.

## Sintaxis Markdown admitida

Además de párrafos estándar, encabezados (ATX `#` y setext `===` o `---`), énfasis, listas, citas y bloques de código cercados, el editor dibuja estas construcciones directamente en línea.

| Construcción | Ejemplo | Comportamiento |
| --- | --- | --- |
| Listas de tareas | `- [ ] Draft` / `- [x] Ship` | Marca o desmarca con un clic o <kbd>⌘↩</kbd> / <kbd>Ctrl+Enter</kbd>. Anida con <kbd>⇥</kbd> / <kbd>Tab</kbd>. |
| Resaltado | `==important==` | Se muestra resaltado. |
| Comentario en línea | `%%draft note%%` | Permanece oculto mientras el cursor está en otro sitio. |
| Bloque destacado | `> [!tip] Title` | Se muestra etiquetado según su tipo y color. Añade `+` o `-` tras el corchete de cierre para hacerlo plegable. |
| Tabla | Tabla GitHub Flavored Markdown | Se dibuja como cuadrícula cuando el cursor está fuera de la tabla. |
| Matemáticas | `$x + 1$` o `$$…$$` | Se muestra como código fuente formateado. |
| Etiqueta | `#planning` | Se dibuja con estilo dentro del texto de la nota. |
| ID de bloque | `Water at dawn. ^tip` | Se dibuja con estilo al final de una línea o en la línea siguiente al bloque. |
| Frontmatter (archivos sin gestionar) | Bloque YAML al inicio del archivo | Se muestra como texto literal en archivos Markdown sin `id`. |

Los colores integrados para bloques destacados cubren `note`, `tip`, `success`, `question`, `warning`, `danger`, `example` y `quote`. Los alias se asignan a esas familias: `hint`, `important`, `check`, `done`, `help`, `faq`, `caution`, `attention`, `failure`, `fail`, `missing`, `error`, `bug` y `cite`. Cualquier nombre de tipo personalizado se muestra con su etiqueta en mayúscula inicial.

## Añadir enlaces e incrustaciones

Escribe `[[` dentro de una nota Markdown para abrir sugerencias de enlaces bajo el cursor. Usa las flechas para moverte, <kbd>↩</kbd> / <kbd>Enter</kbd> o <kbd>⇥</kbd> / <kbd>Tab</kbd> para insertar, y <kbd>⎋</kbd> / <kbd>Escape</kbd> para cerrar la lista.

- **Notas y rutas**: enlaza por título (`[[Garden]]`) o por ruta relativa sin `.md` cuando dos archivos comparten nombre (`[[Projects/Garden/Garden]]`).
- **Encabezados y bloques**: añade `#` tras el destino (`[[Garden#Beds]]`, `[[Garden#Spring#Tasks]]` o `[[Garden#^tip]]`). Escribe `#` dentro de `[[…]]` para ver sugerencias de encabezados. Deja el nombre vacío (`[[#Beds]]`) para saltar dentro de la misma nota.
- **Etiquetas**: añade `|` y el texto visible (`[[Garden|the beds]]`). Dentro de una fila de tabla, escapa la barra (`[[Garden\|the beds]]`) para no dividir la celda.
- **Seguir enlaces**: haz clic en un enlace o pulsa <kbd>⌥↩</kbd> / <kbd>Alt+Enter</kbd> sobre él. <kbd>⌘</kbd>+clic, <kbd>Ctrl</kbd>+clic o clic central abre el destino en una pestaña nueva. Los enlaces a notas Markdown inexistentes ofrecen crear el archivo, y los enlaces `http`, `https` y `www.` se abren en tu navegador.
- **Incrustar notas**: escribe `![[Garden]]` o `![[Garden#Beds]]` solo en una línea para mostrar una vista previa con el título y el texto de la nota.
- **Incrustar imágenes**: usa `![[diagram.png|300]]` o `![Diagram|300x200](diagram.png)` para definir el ancho o el ancho y alto en puntos lógicos. Noura muestra imágenes del espacio de trabajo `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `bmp` y `avif` de hasta `20 MB`. Los SVG comprimidos con gzip y las referencias a archivos externos dentro de un SVG no se renderizan; las URL `data:` incrustadas sí. Las imágenes remotas esperan a que pulses **Cargar imagen**.
- **Incrustar archivos PDF**: usa `![[Report.pdf#page=2]]` para mostrar una página concreta en línea con el botón **Abrir en pestaña**. Los PDF protegidos te piden abrirlos en una pestaña para introducir la contraseña.

## Renombrar notas y editar código fuente

El título de una nota es siempre su nombre de archivo sin `.md`. Un encabezado de nivel 1 que coincida con ese nombre oculta el campo de título separado para evitar repeticiones. Pulsa <kbd>F2</kbd> dentro de la nota para mostrar y enfocar el campo de nombre.

- **Notas gestionadas** (con frontmatter `id` y `type` válidos): muestran solo el cuerpo de la nota. Si un plugin aporta una única acción como **Abrir proyecto** o **Abrir tarea**, aparece en la cabecera. Un plugin con más que mostrar, como Transcripción, coloca sus controles en la parte superior de la nota.
- **Archivos Markdown sin gestionar** (sin `id`): muestran el archivo completo, incluido cualquier bloque frontmatter.
- **Frontmatter dañado**: si las propiedades al principio de un archivo Markdown no se pueden leer, Noura abre todo el archivo como código fuente y muestra el aviso **No se pueden leer las propiedades** para que puedas corregirlo.
- **Archivos de texto plano y código**: Noura abre `.txt`, `.json`, `.jsonc`, `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.svelte`, `.rs`, `.toml`, `.yaml`, `.yml`, `.css`, `.scss`, `.html`, `.htm`, `.xml`, `.csv`, `.sql`, `.py`, `.sh`, `.mdx`, `.c`, `.cpp`, `.h`, `.go`, `.java`, `.rb`, `.php`, `.swift`, `.kt`, `.ini`, `.conf`, `.log`, `.vue`, además de `Makefile`, `Dockerfile`, `LICENSE` y `NOTICE`, directamente como código fuente sin renderizado Markdown.

## Buscar y reemplazar dentro de una nota

Pulsa <kbd>⌘F</kbd> o <kbd>Ctrl+F</kbd> (o haz clic en la lupa de la barra de herramientas) para abrir la barra de búsqueda sobre la nota.

1. Escribe tu consulta. Noura resalta todas las coincidencias y destaca la actual con un tono más fuerte.
2. Pulsa <kbd>↩</kbd> / <kbd>Enter</kbd> (o el botón abajo) para la siguiente coincidencia, y <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> (o el botón arriba) para la anterior.
3. Escribe texto en **Reemplazar con** y elige **Reemplazar** o **Reemplazar todo**.
4. Pulsa <kbd>⎋</kbd> / <kbd>Escape</kbd> para cerrar la barra.

## Guardado automático y conflictos de edición

El guardado automático arranca `300 ms` después de dejar de escribir o cada 2 segundos si escribes sin pausa. Pulsa <kbd>⌘S</kbd> o <kbd>Ctrl+S</kbd> para guardar al instante. Noura conserva los saltos de línea existentes, cualquier marca de orden de bytes (BOM) y si el archivo termina en salto de línea.

Cuando otra aplicación modifica el archivo mientras está abierto en Noura:

- **Secciones distintas editadas**: el guardado automático combina el cambio externo en tu nota abierta de forma automática.
- **Misma sección editada**: el guardado automático se pausa y abre **Elige una versión**, mostrando **Mi versión** y **Versión del archivo** lado a lado. Elige **Seguir editando**, **Usar la del archivo** o **Usar la mía**. Antes de reemplazar cualquiera, Noura guarda una copia en `.noura/history/`.
- **Archivo movido o borrado fuera de Noura**: el guardado automático se pausa y conserva tu texto sin guardar hasta que restaures el archivo o decidas qué hacer.

## Personalizar ajustes de lectura

Abre `Ajustes > Editor` bajo **Este equipo** para ajustar cómo se ven las notas en este equipo. Estas preferencias se guardan en la carpeta de datos de la aplicación, nunca en el espacio de trabajo.

- **Tamaño del texto**: elige **Pequeña** (15 pt), **Normal** (16 pt) o **Grande** (18 pt).
- **Ancho de línea**: elige **Estrecho** (640 pt), **Normal** (768 pt) o **Ancho completo**.
- **Revisar ortografía**: activa o desactiva el corrector ortográfico del sistema si está disponible.
