---
title: Archivos y búsqueda
navLabel: Archivos y búsqueda
description: Encuentra notas por nombre o texto completo, filtra resultados, gestiona archivos y pestañas, ignora carpetas e inspecciona PDF e imágenes.
tab: guide
group: Notas y archivos
order: 2
contentType: How-to
---

Un solo cuadro busca nombres de archivo, contenido y comandos. La ventana del espacio de trabajo incluye un árbol de archivos manejable con teclado, un panel lateral acoplado, exclusiones `.gitignore` y visores integrados de PDF e imágenes.

## Buscar archivos, contenido y comandos

Pulsa <kbd>⌘K</kbd> en macOS o <kbd>Ctrl+K</kbd> en Windows y Linux para abrir la búsqueda. Al escribir, los resultados se agrupan en **Archivos**, **Contenido** y **Comandos**.

- Salta directamente a nombres de archivo con <kbd>⌘O</kbd> o <kbd>Ctrl+O</kbd> (chip de filtro **Nombres**).
- Salta directamente a búsqueda de texto completo con <kbd>⇧⌘F</kbd> o <kbd>Ctrl+Shift+F</kbd> (chip de filtro **Contenido**).
- Haz clic en la equis del chip o pulsa <kbd>⌫</kbd> / <kbd>Backspace</kbd> con el cuadro vacío para volver a buscar en todo.
- Sin filtro activo, elige **Mostrar todo** en un grupo para cambiar a ese grupo y ver todas las coincidencias.

La búsqueda por nombre compara las letras de cada palabra escrita en orden, sin distinguir mayúsculas ni acentos. Las coincidencias exactas aparecen primero, seguidas de prefijos, otras coincidencias en el nombre y coincidencias en la ruta (incluidas carpetas y extensiones).

La búsqueda de texto completo trata lo escrito como texto plano, no como sintaxis de consulta. Todas las palabras deben coincidir, las palabras parciales coinciden desde el inicio de palabra y los acentos se ignoran. Los resultados se cargan de 50 en 50, priorizando coincidencias en el título sobre el cuerpo.

## Filtrar búsquedas de contenido

Cuando el chip **Contenido** está activo, aparecen tres filtros bajo el cuadro de búsqueda para acotar espacios de trabajo grandes.

- **Tipo**: elige **Todas** o cualquier tipo de objeto gestionado presente en el índice (por ejemplo, `Note`, `Task` o `Project`).
- **Carpeta**: introduce una ruta relativa del espacio de trabajo (como `Notes/Ideas`) para buscar solo en esa carpeta y sus subcarpetas.
- **Etiqueta**: introduce un nombre de etiqueta para buscar archivos cuya propiedad `tags` del frontmatter la incluya, sin distinguir mayúsculas ni un `#` inicial.

## Gestionar archivos en la barra lateral

Haz clic derecho en cualquier archivo o carpeta (o pulsa <kbd>⇧F10</kbd> / <kbd>Menu</kbd> con el foco en el árbol) para abrir su menú.

- **Abrir en pestaña nueva** o **Abrir en el panel lateral**: abre un documento junto a aquello en lo que trabajas.
- **Nueva nota** y **Nueva carpeta**: crea elementos directamente dentro de la carpeta seleccionada.
- **Renombrar** y **Duplicar**: renombra elementos en el sitio o copia cualquier archivo descargado.
- **Mostrar en el Finder** (macOS), **Mostrar en el Explorador** (Windows) o **Mostrar en archivos** (Linux), y **Copiar ruta**.
- **Mover a la papelera**: envía el elemento a la papelera del sistema (las carpetas piden confirmación antes), o a `.noura/trash/` si no hay papelera del sistema disponible.

Arrastra archivos y carpetas para moverlos dentro del espacio de trabajo, o escribe letras con el foco en el árbol para saltar a un nombre coincidente.

> [!IMPORTANT] Los archivos que Noura no abre en una pestaña se entregan a la aplicación predeterminada del sistema, salvo ejecutables, scripts, instaladores y accesos directos (como `.exe`, `.app`, `.sh`, `.bat`, `.dmg`, `.msi`, `.py`, `.js`, `.url` o archivos Unix marcados como ejecutables). Noura bloquea su ejecución para que un espacio de trabajo no confiable no pueda ejecutar código.

## Trabajar con pestañas, páginas y el panel lateral

Abre el **panel lateral** acoplado a la derecha con <kbd>⌥⌘\\</kbd> o <kbd>Ctrl+Alt+\\</kbd> para mantener abierta una nota de referencia, un PDF o la vista de un plugin junto a tu pestaña principal.

- Reordena las páginas del carril izquierdo arrastrándolas o pulsando <kbd>⌥↑</kbd>/<kbd>⌥↓</kbd> (<kbd>Alt+Up</kbd>/<kbd>Alt+Down</kbd>) cuando una página tiene el foco.
- Activa **Archivos en barras de complementos** en `Ajustes > General` si quieres que el árbol de archivos siga visible bajo la sección lateral de un plugin.
- Vuelve a abrir una pestaña cerrada con <kbd>⇧⌘T</kbd> / <kbd>Ctrl+Shift+T</kbd>, salta entre pestañas con <kbd>⌘1</kbd> a <kbd>⌘8</kbd> o <kbd>Ctrl+1</kbd> a <kbd>Ctrl+8</kbd> (<kbd>9</kbd> para la última) y muévete por el historial con <kbd>⌘[</kbd>/<kbd>⌘]</kbd> o <kbd>Alt+Left</kbd>/<kbd>Alt+Right</kbd>.

## Ignorar archivos y carpetas

Noura siempre excluye `.noura/`, `.git/`, las demás entradas que empiezan por punto y las carpetas `node_modules/` y `target/` en el nivel raíz del árbol y del índice. Los marcadores de almacenamiento en la nube como `.Note.md.icloud` siguen visibles como archivos no descargados.

Para excluir carpetas o patrones adicionales:

1. Abre `Ajustes > Espacio de trabajo`.
2. Bajo **Archivos ignorados**, escribe un patrón `.gitignore` como `drafts/` y elige **Agregar** (o pulsa <kbd>↩</kbd> / <kbd>Enter</kbd>).
3. Haz clic en el botón de cerrar junto a cualquier patrón para dejar de ignorarlo.

Los patrones se guardan en `ignore` dentro de `.noura/workspace.yaml`, y Noura reindexa el espacio de trabajo en cuanto cambia la lista.

## Ver archivos PDF

Abre cualquier `.pdf` de hasta `512 MB` directamente en una pestaña. Las páginas se renderizan por mosaicos fuera del hilo de interfaz para que el desplazamiento y el zoom sigan fluidos incluso en documentos largos.

- **Paneles**: alterna **Miniaturas** para miniaturas de páginas u **Índice** si el PDF incluye tabla de contenido.
- **Navegación y zoom**: avanza página a página, pulsa <kbd>⌥⌘G</kbd> / <kbd>Ctrl+Alt+G</kbd> para ir a una página concreta, pellizca o mantén Command/Ctrl al desplazarte para hacer zoom bajo el puntero, o usa los botones de `25%` a `400%` y **Ajustar al ancho**.
- **Buscar y copiar**: pulsa <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> para buscar dentro del PDF (<kbd>↩</kbd> / <kbd>Enter</kbd> y <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> recorren coincidencias), arrastra para seleccionar texto, pulsa <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> o clic derecho **Copiar**, y abre enlaces de las páginas.
- **PDF protegidos**: introduce la contraseña (hasta 127 caracteres) en el aviso para abrir el documento. Noura borra su copia de la contraseña tras usarla y nunca la guarda ni registra.

## Ver imágenes

Abre archivos `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`, `.svg`, `.bmp` y `.avif` de hasta `20 MB` en una pestaña.

- Las imágenes se abren ajustadas a la pestaña sin ampliarse más allá de su tamaño real. Haz zoom del `5%` al `1600%` con <kbd>⌘+</kbd>/<kbd>⌘-</kbd>/<kbd>⌘0</kbd> (o sus equivalentes con `Ctrl`), pellizco o Command/Ctrl y rueda. El zoom de la interfaz no altera el tamaño en pantalla de la imagen.
- Pulsa <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> con foco, o clic derecho **Copiar imagen**, para copiar los píxeles decodificados. El menú contextual también ofrece **Copiar ruta** y el comando para mostrar el archivo en tu sistema.

Si Noura detecta problemas en el espacio de trabajo como ID duplicados o archivos ilegibles, los lista en la página inicial de **Archivos** bajo **Requiere atención**. Consulta [Solución de problemas](/es/docs/reference/troubleshooting/) si un archivo no se abre o no se indexa.
