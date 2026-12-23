---
title: Dictado
navLabel: Dictado
description: Descarga modelos locales de voz con licencia comercial, configura atajos globales de dictado, añade palabras personalizadas y pega texto en cualquier app sin conexión.
tab: guide
group: Voz
order: 7
contentType: How-to
---

El plugin **Dictation** transcribe la voz de tu micrófono mediante el motor de voz nativo de Noura (`crates/speech`) e inserta el texto en la aplicación que tenga el foco. El audio en bruto nunca sale de tu ordenador y el dictado funciona por completo sin conexión en cuanto descargas un modelo. Los modelos de voz y las preferencias de dictado se guardan en la carpeta de datos de tu dispositivo (`plugin-settings/dictation.yaml`), así que se aplican a todos tus espacios de trabajo y nunca se sincronizan.

## Descargar un modelo de voz local

Noura incluye un catálogo de 64 modelos de reconocimiento de voz con licencia comercial (`mit`, `apache-2.0`, `cc-by-4.0` y `cc-by-sa-4.0`), además de `silero-vad-v6.2` para detección de actividad de voz en modelos sin streaming. Los modelos descargados para Dictation se comparten con **Meeting Transcription**.

1. Abre **Settings > Plugins** y selecciona **Dictation**. Empieza desactivado en los espacios nuevos, así que actívalo.
2. Bajo **Models**, elige tu idioma en el desplegable superior derecho para ver las notas de precisión (de A a F) para ese idioma.
3. Usa **Search models**, **Live preview** o **Translates** para filtrar el catálogo.
4. Pulsa el botón de descarga junto a un modelo y selecciónalo cuando aparezca en **On this computer**.

| Modelo | Licencia | Tamaño | Espera (30 s de audio en CPU) | Puntos destacados |
| --- | --- | --- | --- | --- |
| **Parakeet Ultra** | `cc-by-4.0` | 740 MB | 2.3s | Opción recomendada; 25 idiomas, nota A en inglés |
| **Parakeet Unified English 0.6B** | `cc-by-4.0` | 731 MB | 2.1s | Solo inglés; admite streaming **Live preview** |
| **Parakeet TDT-CTC 110M** | `cc-by-4.0` | 135 MB | 0.6s | Solo inglés; ligero y rápido en portátiles |
| **Moonshine Streaming Tiny** | `mit` | 50 MB | 0.5s | Solo inglés; streaming **Live preview** |
| **Canary 180M Flash** | `cc-by-4.0` | 218 MB | 1.4s | 4 idiomas; admite traducción |
| **Canary 1B v2** | `cc-by-4.0` | 1.1 GB | 3.6s | 25 idiomas; admite traducción |
| **Whisper Small** | `apache-2.0` | 270 MB | 5.1s | 99 idiomas; admite traducción |
| **Whisper Medium** | `apache-2.0` | 832 MB | 15.6s | 99 idiomas; admite traducción |
| **Whisper Large v3 Turbo** | `apache-2.0` | 886 MB | 21.0s | 100 idiomas; amplia cobertura multilingüe |
| **Qwen3-ASR 0.6B** | `apache-2.0` | 850 MB | 5.7s | 30 idiomas |

Cada fila muestra notas por idioma, un medidor de velocidad de CPU de cuatro barras y el tamaño en disco. Para liberar espacio después, pulsa el icono de papelera junto al modelo descargado y confirma **Delete**.

## Configurar el atajo global y el modo de activación

Pulsa el atajo global de dictado desde cualquier aplicación para empezar a hablar:

- **macOS**: <kbd>Alt+Space</kbd> (Option+Space)
- **Windows y Linux**: <kbd>Ctrl+Space</kbd>

Para cambiar el atajo, abre **Settings > Plugins > Dictation > Shortcuts**, haz clic en la combinación actual y pulsa la nueva. Pulsa <kbd>Esc</kbd> para conservar la anterior o **Reset** para restaurar el valor predeterminado del plugin.

Elige cómo controla la grabación el atajo:

- **Hold or tap** (predeterminado): mantén pulsado 300 ms o más y suelta para detener, o haz una pulsación corta para seguir grabando hasta la siguiente pulsación.
- **Hold**: graba solo mientras mantienes pulsado el atajo.
- **Toggle**: pulsa una vez para empezar y otra para detener.

## Elegir el indicador y los sonidos

Mientras dictas, un pequeño indicador aparece por encima de todas las aplicaciones, también a pantalla completa. Su cinta se mueve con tu voz y luego se convierte en un anillo mientras Noura escribe tu texto. Unos sonidos suaves marcan el inicio, el final y una grabación en la que Noura no oyó nada.

Cambia ambos en **Settings > Plugins > Dictation**:

- **Indicator**: muéstralo arriba (**Top**, predeterminado) o abajo (**Bottom**) en la pantalla donde trabajas, o desactívalo (**Off**).
- **Sounds**: activados de forma predeterminada.

En algunos escritorios Wayland, las aplicaciones no pueden mostrar una ventana por encima de las demás. En ese caso, el dictado solo reproduce sus sonidos y su página de ajustes lo indica.

## Añadir palabras personalizadas y elegir método de pegado

Añade términos técnicos, siglas o nombres propios a tu lista de palabras personalizadas en **Settings > Plugins > Dictation** para mejorar la ortografía del texto reconocido.

Elige entre dos métodos de pegado:

- **Clipboard** (predeterminado): inserta el texto mediante el portapapeles y restaura su contenido previo después. En Linux, Noura restaura el portapapeles tras un temporizador de 500 ms.
- **Typing**: simula pulsaciones de teclas directamente para aplicaciones que bloquean el pegado.

El icono de la barra de menús incluye **Copy Last Dictation** además de submenús de modelo e idioma para volver a copiar texto reciente o cambiar de modelo sin abrir ajustes.

## Permisos del sistema y notas para Linux Wayland

La captura nativa de audio, los atajos globales y el pegado en otras aplicaciones dependen de los permisos del sistema operativo.

- **macOS**: concede acceso a **Microphone** para grabar y a **Accessibility** para que Noura pueda pegar o escribir en otras aplicaciones. Noura los solicita la primera vez que los necesita.
- **Linux X11 y Wayland**: en Wayland, las aplicaciones no pueden vigilar teclas globales directamente. Noura registra los atajos mediante el portal GlobalShortcuts del escritorio (que te pide confirmación una vez). En escritorios sin ese portal, asigna `noura --toggle-dictation` en los ajustes de atajos del sistema. Cada ejecución envía una pulsación seguida de liberación.
- **Pegado en Linux Wayland**: instala `wtype`, `dotool` o `ydotool` para que Noura pueda enviar las teclas de pegado a otras aplicaciones en Wayland.

## Siguientes pasos

Graba reuniones completas con audio del sistema, revisa atajos o resuelve problemas de permisos.

- Captura reuniones con micrófono y audio del sistema en [Transcripción de reuniones](/es/docs/guide/meeting-transcription/).
- Consulta los atajos predeterminados en [Atajos de teclado](/es/docs/guide/keyboard-shortcuts/).
- Revisa soluciones para micrófono, atajos y pegado en [Solución de problemas](/es/docs/reference/troubleshooting/).
