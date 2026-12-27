---
title: Transcripción de reuniones
navLabel: Transcripción de reuniones
description: Graba el micrófono y el audio del sistema en local, guarda transcripciones y resúmenes en Markdown y dispara Orbs al terminar la reunión.
tab: guide
group: Voz
order: 8
contentType: How-to
---

El plugin **Transcripción** captura tu micrófono y el audio del sistema en local mediante el motor nativo de voz de Noura (`crates/speech`) y escribe notas y transcripciones de reuniones directamente como archivos Markdown en tu espacio de trabajo. Ningún bot externo entra en tu llamada, el audio en bruto nunca pasa por servidores de Noura y la grabación funciona sin conexión en cuanto descargas un modelo de voz.

## Activar Transcripción y elegir un modelo

Abre **Ajustes > Complementos** y haz clic en **Añadir** junto a **Transcripción**. Después abre su página y elige un modelo del catálogo compartido de 64 modelos (`mit`, `apache-2.0`, `cc-by-4.0` y `cc-by-sa-4.0`, más `silero-vad-v6.2` para detección de actividad de voz en modelos sin streaming).

1. Bajo **Modelos**, elige tu idioma en el desplegable superior derecho para ver las notas de precisión (de A a F) para ese idioma.
2. Filtra con **Buscar modelos**, **Vista en directo** o **Traduce** si necesitas texto en tiempo real o traducción.
3. Pulsa el botón de descarga junto a un modelo y selecciónalo cuando aparezca en **En este equipo**.

Los modelos descargados aquí se comparten con **Dictado**, así que descargas cada archivo una sola vez. Para comparar velocidad de CPU y puntos fuertes entre modelos recomendados como **Parakeet Ultra** (740 MB, 25 idiomas), **Parakeet Unified English 0.6B**, **Whisper Small** y **Whisper Large v3 Turbo**, consulta la tabla en [Dictado](/es/docs/guide/dictation/). Para eliminar un modelo sin usar, pulsa el icono de papelera y confirma **Eliminar**.

## Grabar una reunión

Cuando otra aplicación activa tu micrófono, Noura puede mostrar una notificación ofreciéndote empezar a grabar, aunque nunca empieza sola.

1. Inicia una sesión desde la barra de menús (**Iniciar transcripción**), la paleta de comandos (**Nueva transcripción**) o el atajo global <kbd>Ctrl+Alt+T</kbd>. En una nota de reunión que ya tengas, haz clic en **Iniciar** en la parte superior. Si ahí ves **Descargar modelo de voz**, haz clic y descarga primero un modelo.
2. Habla con normalidad durante la llamada o clase. Noura captura tu micrófono y el audio del sistema en local.
3. Haz clic en **Detener** en la parte superior de la nota, elige **Detener transcripción** en la barra de menús o pulsa <kbd>Ctrl+Alt+T</kbd> de nuevo.

Al detener la sesión, Noura escribe la nota de reunión y la transcripción en Markdown dentro de `Meetings/<title>/` de forma predeterminada, o en la carpeta del proyecto vinculado si eliges esa regla.

## Configurar ajustes de transcripción del espacio de trabajo

Las opciones propias de cada espacio están en **Ajustes > Complementos > Transcripción** y se guardan en `.noura/settings/transcription.yaml`, que se sincroniza con el espacio de trabajo entre dispositivos.

| Ajuste | Opciones y comportamiento |
| --- | --- |
| **Carpeta** | Guarda las reuniones dentro de la carpeta del proyecto vinculado o siempre en `Meetings/`. |
| **Conservar audio** | Descarta la grabación tras transcribir (predeterminado), guarda un archivo WAV en la carpeta de la reunión (se sincroniza) o la guarda en los datos locales del dispositivo durante los días indicados (30 por defecto). |
| **Proveedor** | Elige qué proveedor de IA configurado genera el resumen de la reunión y extrae tareas. |
| **Idioma** | Anula el idioma usado en los resúmenes generados. |
| **Instrucciones del resumen** | Añade instrucciones propias para guiar la estructura y el detalle del resumen. |

Para generar resúmenes automáticos, conecta un proveedor en **Ajustes > Complementos > Transcripción**. Los modelos de voz permanecen en la carpeta local de datos y nunca se sincronizan.

## Activar Orbs tras una reunión

Cuando termina una transcripción, el plugin emite el evento `transcription.finished`. Cualquier Orb que declare `event transcription.finished` en su lista `triggers` puede ejecutarse automáticamente justo después de la llamada para convertir compromisos en tareas o redactar un resumen de seguimiento.

```yaml
triggers:
  - event transcription.finished
```

Consulta [Orbs](/es/docs/guide/orbs/) para revisar concesiones firmadas, presupuestos y reglas de aprobación en ejecuciones activadas por eventos.

## Permisos del sistema y notas para Linux Wayland

Grabar micrófono y audio del sistema requiere permisos del sistema operativo:

- **macOS**: concede acceso a **Microphone** cuando se te solicite en la primera captura. Grabar el audio del sistema requiere macOS 14.4 o posterior.
- **Linux X11 y Wayland**: en Wayland, Noura registra atajos globales mediante el portal GlobalShortcuts del escritorio. En escritorios sin ese portal, asigna `noura --shortcut transcription/transcription` en los ajustes de atajos del sistema.
- **Audio del sistema en Linux**: la grabación de audio del sistema lee de la fuente de monitor predeterminada de tu servidor de sonido.

## Siguientes pasos

Configura el dictado por voz, automatiza seguimientos o diagnostica problemas de captura de audio.

- Dicta texto corto en cualquier aplicación con [Dictado](/es/docs/guide/dictation/).
- Conecta un proveedor de resúmenes en [Chat de IA y proveedores](/es/docs/guide/ai-chat/).
- Ejecuta Orbs automáticamente con `transcription.finished` en [Orbs](/es/docs/guide/orbs/).
- Corrige problemas de audio, atajos o fuente de monitor en [Solución de problemas](/es/docs/reference/troubleshooting/).
