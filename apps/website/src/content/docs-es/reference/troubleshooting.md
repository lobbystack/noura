---
title: Solución de problemas
navLabel: Solución de problemas
description: Resuelve conflictos de sincronización, reconstruye índices de búsqueda, recoge registros de diagnóstico censurados, ejecuta comprobaciones smoke y corrige problemas de plugins o voz.
tab: reference
group: Referencia y ayuda
order: 3
contentType: Troubleshooting
---

Si Noura encuentra algún fallo, tus archivos del espacio de trabajo permanecen seguros en el disco. Aquí tienes cómo resolver conflictos de sincronización, reconstruir un índice desactualizado, recoger registros de diagnóstico sin datos sensibles, ejecutar `--smoke` y corregir fallos habituales de plugins, IA o voz.

## Resolver conflictos de sincronización y avisos de recuperación

Noura nunca sobrescribe en silencio ediciones que divergen. Abre **Ajustes > Sincronización**. Lo que espera tu decisión está arriba, y Noura hace una sola pregunta a la vez sobre cada archivo:

- **Conflictos**: cuando dos dispositivos editan el mismo archivo no textual o campo de frontmatter, Noura muestra una fila por versión, con el texto que solo tiene esa versión y un botón **Conservar**. Si el archivo se eliminó en un lado, su fila tiene un botón **Eliminar** en su lugar.
- **Versiones por revisar**: si un archivo local difiere de la copia sincronizada al conectar una carpeta, elige **Conservar sincronizada**, **Conservar local** o **Conservar ambas**.
- **Notas pendientes**: cuando la edición de un colaborador impide fusionar una nota de texto, o un cambio de nombre la saca de una carpeta restringida, pulsa **Conservar la versión válida**.
- **Eliminados en otro dispositivo mientras este no estaba**: elige **Eliminar** para aceptar la eliminación o **Conservar** para restaurar el archivo.
- **Espacio lleno / Plan limit**: elimina archivos o libera espacio cuando aparezca **Espacio lleno**, o pulsa **Administrar facturación** en **Ajustes > Cuenta** tras un pago fallido.
- **Sincronización detenida / Chain mismatch**: si el servidor se restauró desde una copia anterior, usa **Restablecer dispositivos** en **Ajustes > Cuenta** o **Configurar la sincronización de nuevo** en **Ajustes > Sincronización**. Confirmar **Configurar la sincronización de nuevo** cierra el espacio en el servidor para todos los miembros dejando los archivos en cada equipo; luego vuelves a invitar a los miembros.

> [!IMPORTANT] Si perdiste tu kit de recuperación y ves **Este kit no puede recuperar tu cuenta**, una restauración del servidor es anterior a los dispositivos de tu kit. Ejecuta **Restablecer dispositivos** y verifica tu nuevo código con un propietario o administrador en cualquier espacio compartido.

## Reconstruir un índice de búsqueda desactualizado o ausente

Como `index.sqlite` es una caché derivada, puedes borrarlo con seguridad siempre que los resultados de búsqueda no coincidan con el disco.

1. Cierra Noura (y detén cualquier servidor MCP externo que apunte al espacio).
2. Localiza el archivo `index.sqlite` del espacio (y cualquier `index.sqlite-wal` o `index.sqlite-shm` junto a él) dentro de la carpeta local de datos de la aplicación:
   - **macOS**: `~/Library/Application Support/org.noura.Noura/`
   - **Windows**: `%LOCALAPPDATA%\noura\Noura\data\`
   - **Linux**: `~/.local/share/noura/`
3. Borra `index.sqlite` y sus archivos acompañantes `-wal` / `-shm`.
4. Vuelve a abrir Noura y abre el espacio de trabajo.

Noura reconstruye todo el índice desde tus archivos Markdown en `index.sqlite.next` y lo sustituye de forma atómica al terminar. Tus notas, tareas y ajustes no cambian durante la reconstrucción.

Si un archivo reside en una carpeta en la nube que lo mantiene solo en línea como marcador, Noura conserva su fila actual y lo marca como no descargado en lugar de bloquearse leyendo de la red. Descárgalo en local para que Noura pueda leerlo e indexarlo.

## Recoger registros de diagnóstico censurados

Noura escribe registros locales estructurados en `logs/noura.log` dentro de la carpeta de datos de la aplicación, rotando al llegar a 1 MB y guardando hasta 3 archivos rotados (`noura.log.1` a `noura.log.3`).

Para compartir un informe de fallo sin filtrar títulos ni rutas de notas:

1. Abre **Ajustes > Acerca de Noura**.
2. Pulsa **Copiar diagnóstico**.
3. Pega el informe en tu mensaje de soporte o incidencia.

El informe copiado incluye la versión de Noura, el SO y arquitectura, el recuento de archivos indexados, recuentos de problemas por tipo y las últimas 200 líneas del registro. Antes de copiar, Noura censura nombres conocidos de espacios de trabajo y recientes, rutas de archivo, nombres de archivo con extensión, campos con nombre (como `path=`, `name=`, `title=` y `query=`) y texto entrecomillado.

> [!TIP] Para aumentar el detalle temporalmente al depurar un arranque desde terminal, ejecuta Noura con `RUST_LOG=debug`. No compartas públicamente archivos `noura.log` sin censurar, ya que pueden contener rutas locales.

## Ejecutar comprobaciones smoke del paquete

Las compilaciones empaquetadas incluyen la opción `--smoke`, que comprueba que cada plugin incluido arranca en Wasmtime, verifica el entorno de colaboración y abre una ventana hasta dibujar el primer fotograma. Ejecútala desde terminal si una instalación nueva no arranca o si falta Tareas o Calendario:

```bash
# macOS
/Applications/Noura.app/Contents/MacOS/Noura --smoke

# Linux
noura --smoke

# Windows (PowerShell)
& "C:\Program Files\Noura\Noura.exe" --smoke
```

El comando imprime qué plugins incluidos se inicializaron y si pasó la comprobación del entorno de colaboración, y termina con código `0` (o imprime un error y sale antes de 120s si no se dibuja la ventana).

## Corregir problemas de plugins y vigilancia de archivos

Si un plugin falla o los cambios externos dejan de aparecer de inmediato, revisa estas causas:

- **Plugin detenido tras fallos**: si un plugin falla, supera 256 MiB de memoria o agota el tiempo tres veces en un minuto, Noura lo detiene hasta que abras su página en **Ajustes > Complementos** y pulses **Reintentar**, o reinicies Noura.
- **No instalado en este equipo**: el `.noura/workspace.yaml` del espacio lista un plugin que aún no está instalado en este dispositivo. Instálalo o desactívalo en el espacio de trabajo.
- **Capacidad rechazada (`capability-not-declared`)**: abre la página del plugin en **Ajustes > Complementos** y pulsa **Modificar** junto a **Permisos**. Luego vuelve a activar el permiso.
- **Vigilante detenido en Linux**: si Linux alcanza su límite de `inotify`, Noura pasa a reescaneos periódicos. Aumenta `fs.inotify.max_user_watches` en tu sistema para recargas instantáneas.
- **Carpeta o archivo ilegible**: revisa los permisos de archivo del sistema en esa ruta. Noura continúa funcionando y registra `unreadable_folder` o `unreadable_file` en diagnósticos.

## Corregir problemas de voz, atajos y pegado

Los fallos de voz y atajos globales suelen deberse a modelos ausentes, permisos del sistema o reglas del compositor Wayland:

- **El dictado no arranca**: abre **Ajustes > Complementos > Dictado** y comprueba que al menos un modelo aparezca seleccionado bajo **En este equipo**.
- **Atajo rechazado o ignorado**: en **Ajustes > Complementos > Dictado**, busca **Estas teclas no se pudieron registrar. Elige otras.** y elige una combinación que no use ya tu sistema operativo.
- **Atajos en Wayland**: acepta el aviso del portal GlobalShortcuts del escritorio, o asigna `noura --toggle-dictation` (o `noura --shortcut transcription/transcription`) en los ajustes de atajos del entorno.
- **El texto no se pega en otra aplicación**: en macOS, activa el permiso **Accessibility** para Noura en Ajustes del Sistema. En Linux Wayland, instala `wtype`, `dotool` o `ydotool`. Para aplicaciones que bloquean el portapapeles, cambia el método de pegado a **Escritura**.
- **Sin audio del sistema en Linux**: comprueba que tu servidor de sonido exponga una fuente de monitor predeterminada para captura en bucle (*loopback*).

## Corregir errores de proveedores de IA y MCP

Revisa credenciales y configuración local cuando el chat de IA o herramientas externas no conecten:

- **Error de autenticación o facturación**: los errores del proveedor se muestran en una frase clara y el código técnico queda en los registros locales. Vuelve a guardar tu clave en **Ajustes > Complementos > Chat**, o comprueba tu saldo y estado del plan ChatGPT Plus/Pro.
- **Ollama inaccesible**: confirma que Ollama está en ejecución en local y acepta peticiones en `http://localhost:11434/v1/` (o actualiza **Dirección** bajo **Local o personalizado**).
- **Orb en pausa**: editar fuera de Noura las herramientas o disparadores permitidos de un Orb lo pausa hasta que apruebes el cambio en el cuadro de revisión.
- **Fallo de conexión MCP**: abre **Ajustes > Herramientas externas** y pulsa **Probar conexión** para verificar la ruta del binario `noura mcp` y el argumento `--workspace`.

## Siguientes pasos

- Aprende cómo separan los espacios de trabajo archivos canónicos e índices locales en [Cómo funcionan los espacios de trabajo](/es/docs/getting-started/how-workspaces-work/).
- Revisa los controles de permisos de plugins en [Descripción general de plugins](/es/docs/plugins/overview/).
- Gestiona kits de recuperación y dispositivos en [Sincronización cifrada](/es/docs/guide/encrypted-sync/) y [Compartir y permisos](/es/docs/guide/sharing-and-permissions/).
