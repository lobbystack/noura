---
title: Compartir y permisos
navLabel: Compartir y permisos
description: Invita a miembros del espacio de trabajo, asigna roles Propietario, Administrador, Editor y Lector, restringe subcarpetas y publica enlaces de notas de solo lectura con caducidad.
tab: guide
group: Sincronización y permisos
order: 13
contentType: How-to
---

Cuando activas la sincronización cifrada de extremo a extremo en un espacio de trabajo (consulta [Sincronización cifrada](/es/docs/guide/encrypted-sync/)), los propietarios y administradores pueden invitar a colaboradores, restringir subcarpetas sensibles con claves de cifrado separadas y publicar enlaces de solo lectura con caducidad para notas concretas. Los planes alojados permiten hasta 4 miembros por espacio en Free y hasta 20 en Standard y Plus; el autoalojamiento elimina esos límites.

## Roles de miembros

Asigna a cada colaborador el rol más restringido que necesite.

| Rol | Qué puede hacer |
| --- | --- |
| **Propietario** | Control total, transferir propiedad, borrar la copia sincronizada, gestionar miembros, invitaciones y carpetas restringidas |
| **Administrador** | Invitar y eliminar roles inferiores, gestionar miembros y carpetas restringidas, aceptar restablecimientos de dispositivos |
| **Editor** | Leer y editar archivos del espacio de trabajo y crear enlaces compartidos |
| **Lector** | Leer archivos sincronizados del espacio de trabajo |

## Invitar a un miembro al espacio de trabajo

Las invitaciones vinculan cuentas criptográficamente mediante un código de verificación para que el servidor de sincronización no pueda colar el dispositivo de un atacante.

1. Abre **Ajustes > Sincronización** y baja hasta **Personas**.
2. Escribe **Tu nombre** (se mostrará al invitado) y pulsa **Invitar administrador**, **Invitar editor** o **Invitar lector**.
3. Copia el enlace de invitación y envíalo por un canal de confianza. Los enlaces caducan a los 7 días.
4. Cuando tu colaborador acepte en **Ajustes > Cuenta > Unirse a un espacio**, aparecerá una solicitud pendiente en **Nuevos miembros** en el dispositivo que envió la invitación.
5. Comparad el código de verificación por un canal de confianza (como una llamada telefónica o en persona) y pulsa **Los códigos coinciden**.

Cuando un colaborador pierde todos sus dispositivos y ejecuta **Restablecer dispositivos**, un propietario o administrador debe verificar su nuevo código por un canal confiable antes de que su cuenta vuelva a entrar en un espacio compartido.

## Eliminar a un miembro o revocar acceso

Para eliminar a un colaborador, abre **Ajustes > Sincronización > Personas** y pulsa **Quitar** junto a su nombre. Noura rota la clave del espacio de trabajo para que esa cuenta no pueda descifrar cambios futuros. Las copias ya descargadas en sus equipos siguen en esas máquinas.

Para revocar un solo dispositivo o un kit de recuperación en vez de toda la cuenta, usa **Ajustes > Cuenta > Dispositivos** (consulta [Sincronización cifrada](/es/docs/guide/encrypted-sync/)).

## Restringir el acceso a una subcarpeta

Los propietarios y administradores pueden limitar subcarpetas sensibles a miembros concretos en **Ajustes > Sincronización > Personas > Carpetas restringidas**.

1. Escribe la ruta relativa de la carpeta en **Carpeta por restringir** y pulsa **Restringir**.
2. Concede **Puede ver** o **Puede editar** a los miembros elegidos.

Noura crea un archivo marcador `.noura-domain` dentro de la carpeta restringida y cifra su contenido con una clave separada. Quitar a un miembro de esa carpeta rota la clave para que los cambios futuros le resulten ilegibles. Si un cambio de nombre saca una nota de texto de una carpeta restringida e impide combinar cambios, Noura retiene la versión y muestra **Conservar la versión válida** en **Ajustes > Sincronización**.

## Compartir un enlace de nota de solo lectura con caducidad

Editores, administradores y propietarios pueden publicar una instantánea de solo lectura de una nota sin exigir cuenta a quien la lee.

1. Abre la nota y abre el diálogo para compartir.
2. Ajusta el control de caducidad entre 1 y 30 días.
3. Pulsa **Copiar enlace**.

Cualquiera con el enlace podrá leer el texto de la nota tal como estaba al crear o actualizar el enlace. Las imágenes no se incluyen en las instantáneas compartidas.

- Pulsa **Actualizar** junto a un enlace existente para publicar ediciones más recientes en la misma dirección.
- Pulsa **Revocar** para cortar el acceso al instante.
- Abre **Todos los enlaces de este espacio** para auditar y revocar enlaces activos creados desde cualquier dispositivo.

> [!NOTE] Las páginas web de enlaces compartidos e invitaciones las sirve el servidor de sincronización (`account-web`). Revisa la limitación sobre páginas servidas por navegador en [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/) si manejas material muy sensible.

## Siguientes pasos

Configura cuentas de sincronización, autoaloja el servicio o revisa los controles criptográficos.

- Conecta dispositivos y exporta kits de recuperación en [Sincronización cifrada](/es/docs/guide/encrypted-sync/).
- Elimina límites de planes alojados desplegando tu propia instancia en [Autoalojamiento](/es/docs/self-hosting/overview/).
- Revisa primitivas del protocolo y límites conocidos en [Formato del espacio de trabajo](/es/docs/reference/workspace-format/) y [Arquitectura y seguridad](/es/docs/reference/architecture-and-security/).
