---
title: Orbs
navLabel: Orbs
description: Define rutinas de IA programadas y activadas por eventos como archivos Markdown, revisa concesiones firmadas, entiende la Regla de dos y gestiona presupuestos y aislamiento.
tab: guide
group: IA y Orbs
order: 10
contentType: How-to
---

Un **Orb** es una rutina de IA definida como un archivo Markdown en tu espacio de trabajo. Declara las herramientas que puede invocar, un modo de aprobación y disparadores opcionales por horario o evento. Los Orbs viven en `Orbs/<title>/<title>.md` (`type: orb`) junto a `Memory.md`, `Heartbeat.md` y registros de ejecución en `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

Como cada nota, tarea, proyecto y registro de plugin de una carpeta Noura es Markdown simple, los Orbs pueden gestionar directamente tu segundo cerebro personal o tu espacio de empresa. Ejecuta Orbs programados, por evento o bajo demanda para crear y asignar tareas, escribir y actualizar documentación, organizar proyectos y guardar hechos en `Memory.md`. Además, pueden ayudarte a personalizar Noura creando nuevos plugins para tu espacio de trabajo. Instala y revisa cualquier plugin generado en **Settings > Plugins** (consulta [Crear un plugin](/es/docs/plugins/build/)).

## Crear y ejecutar un Orb

Activa el plugin **AI** en **Settings > Plugins** y configura al menos un proveedor antes de ejecutar Orbs (consulta [Chat de IA y proveedores](/es/docs/guide/ai-chat/)). Ejecuta cualquier Orb manualmente desde el cuadro de texto en **AI > Home**, con un horario cron o cuando un plugin emita un evento como `transcription.finished`.

```yaml
---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
  - tasks__list
  - tasks__create
approval: auto
triggers:
  - schedule 30 8 * * 1-5
  - event transcription.finished
---
Turn meetings into follow-ups. When a transcription ends, create a task for each commitment.
```

También puedes guardar instrucciones reutilizables como *skills* dentro de `.agents/skills/<name>/` con un archivo `SKILL.md` que declare `name` y `description`. Activa o desactiva cada *skill* en **Settings > Plugins > AI > Skills**. Noura calcula el hash BLAKE3 de cada carpeta y avisa si falta frontmatter, no coincide el nombre de la carpeta, hay enlaces simbólicos, más de 500 archivos o supera `20 MiB` antes de cargarla. Cualquier cambio local o sincronizado desactiva la *skill* hasta que la revises y vuelvas a activarla.

Cada archivo de Orb lleva una concesión de capacidades firmada por uno de tus dispositivos en `.noura/grants/`. Si una edición o un plugin amplía lo que un Orb pide hacer, Noura lo pausa y muestra un cuadro de revisión con cada adición (`+`) y eliminación (`-`) hasta que pulses **Approve** o **Keep paused**.

> [!TIP] Cada archivo que un Orb crea, edita o borra se respalda en `.noura/undo`, que permanece local y nunca se sincroniza (se depura tras 30 días o al superar `500 MB`). Pulsa **Undo run** en una ejecución terminada para restaurar archivos sin cambios posteriores.

## Modos de aprobación: aislamiento frente a Full access

El núcleo de Noura evalúa cada llamada a herramientas fuera del entorno aislado del plugin usando el modo de aprobación del Orb y el efecto declarado de la herramienta.

- **Auto (predeterminado)**: las lecturas y los cambios reversibles aprobados se ejecutan solos; las acciones importantes (borrados, escrituras fuera de ámbito, nuevos hosts, superficies de instrucciones, llamadas externas, herramientas no declaradas y gasto) se pausan y preguntan.
- **Ask**: las lecturas se ejecutan solas, pero cada cambio y acción importante pide aprobación.
- **Full access**: ejecuta lecturas, cambios reversibles y acciones importantes sin preguntar, salvo **spend**, que siempre pregunta.

Cuando un Orb ejecuta comandos de shell, Noura aplica un aislamiento del sistema operativo (Seatbelt en macOS, bubblewrap en Linux o contenedores de Windows) sobre carpetas temporales *copy-on-write*, además de un proxy local de salida por comando que comprueba hosts y direcciones IP. Los comandos con **Full access** omiten ese aislamiento del sistema, así que concédelo solo a Orbs de confianza.

Cuando una acción necesita confirmación, la hoja de aprobación (y la lista **Waiting for you** en **AI > Home** y en la página inicial de **Files**) enfoca primero **Deny**. Elige **Allow** para aprobar una vez, o abre su menú para **Allow for this run**, **Allow for 1 hour**, **Allow today** o **Always allow**.

Un Orb que ejecuta comandos también puede crear un plugin e instalarlo con `install_plugin`. En Auto instala sin preguntar un plugin que pides en un mensaje, y su hilo dice qué puede hacer. Cuando un horario o un evento inicia el Orb, pregunta antes si el plugin quiere la red, tus proveedores de IA, el micrófono, otras aplicaciones o los comandos de otros plugins, y otra vez cuando actualiza uno así. Un Orb limitado a algunos archivos también pregunta entonces antes de un plugin que llegaría a los demás.

## Ejecuciones marcadas y la Regla de dos

Un agente genera riesgo de filtración cuando combina datos privados del espacio, contenido externo no confiable y comunicación saliente. Noura rastrea etiquetas de origen (*taint labels*) para que una ejecución que haya leído entrada no confiable haga una pausa antes de enviar texto del espacio hacia fuera.

Noura etiqueta cada resultado no confiable con su origen:

- `web`: búsquedas web y páginas obtenidas
- `member`: archivos editados por última vez por otra cuenta en un espacio compartido (o con autor desconocido si existen otros miembros)
- `plugin` y `mcp`: salidas de herramientas de plugins y MCP
- `command`: comandos que accedieron a la red, se ejecutaron sin aislamiento o con Full access, o prepararon un archivo etiquetado
- `download`: archivos descargados por un comando con red o por el navegador
- `browser`: instantáneas, capturas y texto de páginas del navegador

Una vez que una ejecución queda marcada (*tainted*), Noura pausa y pregunta antes de:

- Abrir una URL no vista antes o una URL que transporte texto del espacio
- Hacer una búsqueda web cuya consulta incluya texto del espacio
- Escribir, rellenar o subir texto del espacio en un navegador
- Llamar a una herramienta de plugin o MCP con acceso a red usando texto del espacio
- Conectar un comando a un host nuevo
- Escribir en memoria fuera de la carpeta del Orb
- Copiar texto en un archivo visible para más miembros

La hoja de aprobación resalta coincidencias de 12 o más caracteres normalizados, indica el archivo privado de origen y señala qué marcó la ejecución.

> [!IMPORTANT] El rastreo de origen bajo la Regla de dos reduce el riesgo de filtración, pero no es una barrera total. Una ejecución que aún no ha leído contenido no confiable podría ser desviada por texto malicioso en tus propias notas, y las heurísticas de coincidencia pueden pasar por alto secretos divididos en trozos muy pequeños. Mantén el modo **Ask** activo en espacios sensibles.

## Presupuestos, disparadores y parada de ejecuciones

Varios límites evitan que las ejecuciones programadas o descontroladas consuman recursos sin freno:

- **Presupuestos por ejecución**: las ejecuciones se pausan tras 50 respuestas, 30 minutos de trabajo (2 horas si fueron disparadas por evento u horario), 2.000.000 de tokens leídos, 200.000 tokens escritos o 3 denegaciones seguidas. Pulsa **Continue** para conceder otro ciclo.
- **Límites de disparadores**: los disparadores inician como máximo 20 ejecuciones por Orb y hora. Tras 7 días de inactividad, Noura pausa todos los disparadores hasta que respondas.
- **Parada de emergencia**: pulsa **Stop all Orbs** en **Settings > Plugins > AI** para revocar de golpe todas las concesiones de Orbs.

Si apagas el ordenador por la noche, los planes de sincronización de pago ofrecen **Keep Orbs running** en **Settings > Plugins > AI > Keep running** (ejecuta Orbs en los servidores de Noura usando concesiones opacas de 45 segundos mientras tus equipos están apagados), o puedes vincular un ordenador siempre encendido con **Add runner** comparando su código de emparejamiento de 8 dígitos.

## Siguientes pasos

Conecta proveedores, activa Orbs tras tus reuniones o inspecciona el modelo de amenazas.

- Configura proveedores y chats normales en [Chat de IA y proveedores](/es/docs/guide/ai-chat/).
- Activa Orbs desde `transcription.finished` en [Transcripción de reuniones](/es/docs/guide/meeting-transcription/).
- Comprende las reglas de capacidad de plugins en [Descripción general de plugins](/es/docs/plugins/overview/) y [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/).
