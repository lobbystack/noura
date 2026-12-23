---
title: Grafo
navLabel: Grafo
description: Mira cada archivo como un punto y cada enlace como una línea, encuentra una nota en el mapa y elige qué tipos de archivo se muestran.
tab: guide
group: Notas y archivos
order: 3.5
contentType: How-to
---

El plugin **Grafo** añade una página que muestra tu espacio de trabajo como un mapa. Cada archivo es un punto, y cada enlace entre dos archivos es una línea. Cuantos más enlaces tiene un archivo, más grande es su punto.

## Activar Grafo en un espacio de trabajo

Los espacios nuevos tienen Grafo activado. Para añadirlo a uno que ya usas:

1. Abre **Settings > Plugins**.
2. Activa **Grafo**.
3. Cierra los ajustes y elige **Grafo** en la barra de navegación izquierda.

## Qué muestran los puntos y las líneas

Cada archivo Markdown tiene un punto, igual que los demás archivos que una nota enlaza, como una imagen. Un enlace `[[…]]` traza una línea, y también una propiedad que nombra otro objeto, como el proyecto de una tarea. Las tareas, los proyectos, los eventos y las reuniones tienen los colores que les da Calendario.

Un anillo representa un enlace a una nota que nadie ha creado todavía. Haz clic en él y Noura te ofrece crearla.

Los chats, los Orbs y los archivos ignorados no aparecen en el grafo.

## Moverse por el mapa

- **Ampliar**: gira la rueda del ratón o pellizca el panel táctil.
- **Moverse**: arrastra el fondo o desplázate con dos dedos.
- **Ver los enlaces de un archivo**: apunta a su punto. El resto del mapa se atenúa.
- **Abrir un archivo**: haz clic en su punto. Mantén <kbd>⌘</kbd> en macOS o <kbd>Ctrl</kbd> en Windows y Linux para abrirlo en su propia pestaña.
- **Tirar de un punto**: arrástralo y los puntos de alrededor lo siguen. Vuelve a su sitio la próxima vez que abres la página.
- **Verlo todo**: haz doble clic en el fondo.

## Encontrar un archivo y elegir qué se muestra

Escribe en **Buscar** para iluminar los archivos cuyo nombre coincide. Pulsa <kbd>Intro</kbd> para ir al resultado con más enlaces.

La leyenda de abajo nombra cada tipo de archivo. Haz clic en un tipo para ocultarlo y vuelve a hacer clic para recuperarlo. **Sin enlaces** oculta los archivos que nada enlaza. Tus elecciones se guardan en el espacio de trabajo.

## Usar el teclado

Pulsa <kbd>Tab</kbd> hasta que el mapa tenga el foco y después:

| Tecla | Qué hace |
| --- | --- |
| Flechas | Ir al archivo enlazado de ese lado, o al más cercano |
| <kbd>Intro</kbd> | Abrir el archivo |
| <kbd>+</kbd> y <kbd>-</kbd> | Acercar y alejar |
| <kbd>0</kbd> | Mostrarlo todo |
| <kbd>Esc</kbd> | Soltar el archivo |

Un lector de pantalla recibe el mismo mapa como una lista de archivos, cada uno con los que tiene enlazados.
