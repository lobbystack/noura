---
title: Sincronización cifrada
navLabel: Sincronización cifrada
description: Activa la sincronización cifrada de extremo a extremo, compara planes alojados, vincula otros dispositivos, exporta kits de recuperación y gestiona la sincronización de forma segura.
tab: guide
group: Sincronización y permisos
order: 12
contentType: How-to
---

Los espacios de trabajo locales de Noura no requieren cuenta ni se conectan a ningún servidor. Cuando quieras mantener carpetas sincronizadas entre dispositivos o colaborar con otras personas, activa la sincronización cifrada de extremo a extremo usando el servicio alojado de Noura o tu propio servidor autoalojado. Tus dispositivos cifran cada archivo antes de subirlo y las claves de descifrado nunca salen de los dispositivos miembros.

## Planes de sincronización alojada

Usa Noura en local para siempre sin límites de espacios de trabajo ni de tamaño de archivo. Los planes alojados añaden almacenamiento cifrado y colaboración en dispositivos ilimitados por cuenta:

| Plan | Precio (anual / mensual) | Espacios sincronizados | Almacenamiento | Tamaño máx. de archivo | Miembros por espacio |
| --- | --- | --- | --- | --- | --- |
| **Gratis** | $0 | 1 | 100 MB | 5 MB | 4 |
| **Standard** | $4/mes ($48/año) o $5/mes | 1 | 1 GB | 5 MB | 20 |
| **Plus** | $8/mes ($96/año) o $10/mes | 10 | 10 GB | 200 MB | 20 |
| **Plus (100 GB)** | $16/mes ($192/año) o $20/mes | 10 | 100 GB | 200 MB | 20 |

Si autoalojas el servidor de sincronización con licencia MIT, no se aplica ninguno de los límites de los planes alojados.

> [!NOTE] Los índices locales SQLite de búsqueda (`index.sqlite`) y las carpetas `.noura/undo` nunca se sincronizan. Cada ordenador construye su propio índice a partir de los archivos sincronizados en disco.

## Iniciar sesión y conectar un espacio de trabajo

Configurar la sincronización cifrada conecta tu ordenador a un servidor y aprueba cada dispositivo adicional comparando un código de verificación.

1. Abre **Ajustes > Cuenta**.
2. Si alojas tu propio servidor, pulsa **Usar otro servidor** e introduce su dirección `https://` (`http://` solo se permite en el mismo ordenador). Si no, Noura usa `https://sync.noura.app`.
3. Pulsa **Continuar en el navegador**. Inicia sesión o crea una cuenta, y comprueba que el código coincida con el de Noura.
4. Abre **Ajustes > Sincronización** dentro de tu espacio de trabajo y pulsa **Activar sincronización**.

Para llevar un espacio sincronizado a un segundo ordenador, inicia sesión en el nuevo equipo, compara el código de verificación en **Ajustes > Cuenta** en ambas pantallas, pulsa **Los códigos coinciden** y aprueba la solicitud desde tu dispositivo existente. Bajo **Tus espacios**, pulsa **Descargar** junto al espacio y elige una carpeta vacía.

## Exportar y guardar un kit de recuperación

Si pierdes todos los dispositivos con sesión iniciada, el kit de recuperación es la única forma de recuperar acceso a tus espacios cifrados sin reiniciar la lista de dispositivos.

1. Abre **Ajustes > Cuenta** y baja hasta **Kit de recuperación**.
2. Pulsa **Exportar kit de recuperación** y elige una carpeta. Noura guarda `Noura recovery kit.noura-kit`.
3. Anota de inmediato el secreto que aparece en pantalla. Noura lo muestra una sola vez.
4. Pulsa **Lo anoté**.

Guarda el archivo `.noura-kit` y su secreto por separado y en un lugar seguro. Cada vez que añadas o quites dispositivos, **Ajustes > Cuenta** te recuerda exportar un kit actualizado para mantener tu respaldo al día.

Para recuperar la cuenta en un ordenador nuevo, abre **Ajustes > Cuenta** con la sesión cerrada, pulsa **Recuperar con un kit**, elige el archivo del kit, escribe su secreto y pulsa **Recuperar**. Noura muestra los cambios ocurridos desde que se exportó el kit y te deja elegir qué dispositivos existentes mantener antes de volver a pulsar **Recuperar**.

Si pierdes tanto todos tus dispositivos como el kit de recuperación, pulsa **Restablecer dispositivos** e introduce el código recibido por correo (válido durante 10 minutos). En espacios compartidos, otro propietario o administrador debe verificar el código de tu nuevo dispositivo por un canal confiable antes de que tu cuenta vuelva a unirse.

## Pausar sincronización, quitar un dispositivo o borrar la copia sincronizada

Gestiona el estado de sincronización sin arriesgar tus archivos locales:

- **Pausar / Reanudar**: detiene temporalmente subidas y descargas en **Ajustes > Sincronización**.
- **Quitar un dispositivo**: en **Ajustes > Cuenta > Dispositivos**, pulsa **Quitar** (o **Revocar** en un dispositivo de recuperación). Noura rota las claves para cambios futuros y avisa si un espacio alcanza el límite de 512 dispositivos.
- **Desactivar / Salir del espacio**: detiene la sincronización en este equipo y conserva todos los archivos en disco.
- **Eliminar copia sincronizada**: disponible para propietarios en **Ajustes > Sincronización**. Elimina el texto cifrado del servidor y detiene la sincronización en todos lados sin tocar tus archivos locales.

Si superas el límite de espacios de tu plan tras bajar de plan o fallar un pago, los espacios sobrantes pasan a solo lectura hasta que pulses **Mantener sincronizado** o actualices la facturación en **Administrar facturación**.

## Siguientes pasos

Invita a colaboradores, resuelve avisos de sincronización o ejecuta tu propio servidor.

- Gestiona roles de miembros, subcarpetas restringidas y enlaces de notas en [Compartir y permisos](/es/docs/guide/sharing-and-permissions/).
- Resuelve conflictos, versiones retenidas y avisos de restauración en [Solución de problemas](/es/docs/reference/troubleshooting/).
- Despliega tu propio servidor en [Autoalojamiento](/es/docs/self-hosting/overview/) y [Configuración del servidor](/es/docs/self-hosting/configuration/).
