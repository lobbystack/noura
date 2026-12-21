---
title: Autoalojamiento
navLabel: Resumen
description: Despliega el servidor de sincronización con licencia MIT mediante Docker, Dokploy o el binario independiente sobre SQLite o PostgreSQL.
tab: self-hosting
group: Autoalojamiento
order: 1
contentType: How-to
---

Ejecuta un único binario `sync-server` con un directorio de datos junto a él para alojar tú mismo la sincronización cifrada. Sin una URL de base de datos, el servidor guarda el estado en SQLite dentro de ese directorio para una sola instancia. Con una URL de PostgreSQL y un bucket compatible con S3, puedes ejecutar varias instancias frente a una misma base de datos. El servidor almacena solo texto cifrado y metadatos de enrutamiento; tus dispositivos conservan todas las claves de contenido.

> [!NOTE] Todo cliente remoto requiere HTTPS, así que define `NOURA_PUBLIC_ORIGIN` para cualquier dirección fuera de loopback.

## Elegir modo de almacenamiento

Elige SQLite para un solo servidor o PostgreSQL si necesitas escalar horizontalmente y compartir estado entre instancias.

| Modo | Base de datos | Almacenamiento de blobs | Instancias |
| --- | --- | --- | --- |
| Un nodo | SQLite en `NOURA_DATA_DIR` | Carpeta local `blobs/` o S3 | Una instancia |
| Varios nodos | PostgreSQL mediante `NOURA_DATABASE_URL` | Bucket compartido compatible con S3 | Varias instancias |

## Ejecutar con Docker

La imagen del contenedor incluye el binario estático `sync-server` y el módulo WebAssembly `account-web` necesario para ceremonias de *passkeys* y enlaces compartidos. Compílala desde la raíz del repositorio y monta un volumen persistente en `/data`.

```sh
docker build -f crates/sync-server/Dockerfile -t noura-sync-server .
docker run -d --name noura-sync \
  -v noura-data:/data -p 8080:8080 \
  -e NOURA_PUBLIC_ORIGIN=https://sync.example.com \
  -e NOURA_ALLOWED_EMAILS=you@example.com \
  -e NOURA_SMTP_URL=smtp://user:your_smtp_password_here@mail.example.com \
  noura-sync-server
```

El contenedor escucha en `0.0.0.0:8080`, corre con UID 10001 (`noura`) y comprueba la salud con `sync-server healthcheck`. Su punto de entrada ejecuta `migrate` antes de `serve`, así que un volumen vacío se inicializa automáticamente. En equipos que monten volúmenes nuevos como `root`, inicia el contenedor como `root`; el punto de entrada cambia la propiedad de `/data` a `noura` y suelta privilegios antes de arrancar el servidor.

## Desplegar con Dokploy

El repositorio incluye `.dokploy/docker-compose.sync-v2.yml`, que configura la imagen, el volumen, el límite de descriptores de archivo (`nofile: 4096`) y un periodo de gracia de apagado de `40s` sin incrustar secretos ni nombres de host.

1. Crea un servicio Compose desde el repositorio y apunta su ruta a `.dokploy/docker-compose.sync-v2.yml`.
2. Define `NOURA_PUBLIC_ORIGIN`, `NOURA_ALLOWED_EMAILS`, `NOURA_MAIL_FROM` y `NOURA_SMTP_URL` o `NOURA_RESEND_API_KEY` en el entorno del servicio.
3. Asocia tu dominio HTTPS a `sync-server` en el puerto `8080` del contenedor.
4. Despliega el servicio.

El archivo Compose fija `NOURA_TRUSTED_PROXY_HEADER` a `x-real-ip` porque Traefik sobrescribe esa cabecera en cada petición, y no publica puertos en el host para que solo Traefik llegue al servidor. Si añades otro proxy delante de Traefik, actualiza esa cabecera para que coincida con el proxy exterior. Para usar PostgreSQL en lugar de SQLite, define `NOURA_DATABASE_URL` y `NOURA_SERVER_SECRET` y conserva el mismo secreto entre despliegues.

## Ejecutar el binario directamente

Compila el servidor con Cargo y genera los recursos `account-web` con el script auxiliar si lo ejecutas fuera de Docker. CI compila para `x86_64-unknown-linux-musl` para obtener un binario completamente estático.

```sh
cargo build -p sync-server --release
scripts/build-account-web.sh /opt/noura/account-web
sync-server migrate --data /var/lib/noura
NOURA_ACCOUNT_WEB_DIR=/opt/noura/account-web \
  sync-server serve --data /var/lib/noura --listen 127.0.0.1:8080
```

`serve` se niega a arrancar contra una base de datos que `migrate` no haya actualizado. Las *passkeys* y el visor cifrado de enlaces compartidos no cargarán a menos que `NOURA_ACCOUNT_WEB_DIR` apunte a la carpeta `account-web` compilada.

## Comandos

Cada comando respeta `NOURA_DATA_DIR`, `NOURA_DATABASE_URL` y `NOURA_LISTEN`, y los argumentos explícitos prevalecen sobre esas variables.

| Comando | Propósito |
| --- | --- |
| `migrate` | Crea o actualiza la base de datos; genera `server-secret` en la primera ejecución SQLite. |
| `serve` | Atiende HTTP y sincronización en tiempo real hasta recibir señal de parada; luego drena peticiones en curso hasta `30s`. |
| `healthcheck` | Consulta `GET /v2/ready` y sale con `0` si una escritura termina en `5s`. |
| `backup --to FILE` | Copia una base de datos SQLite en vivo y guarda su secreto correspondiente en `FILE.secret`. |
| `restore --from FILE` | Restaura una copia SQLite y un `--secret FILE` opcional en `--data DIR`. |
| `mark-restored` | Avanza la generación de restauración tras restaurar PostgreSQL o realizar una copia manual. |
| `blobs migrate-to-s3` | Copia segmentos de blobs del disco a S3, verifica cada hash y elimina las copias locales. |
| `billing grandfather --plan PLAN` | Asigna un plan conservado a cuentas existentes antes de activar facturación. |
| `billing announce-price` | Programa un cambio de precio al menos con 30 días de antelación y encola avisos. |
| `version` | Imprime la versión del binario y las librerías enlazadas. |

## Copias de seguridad y restauración

Respalda juntos la base de datos, el secreto de servidor de 32 bytes y el almacén de blobs, porque perder el secreto deja huérfanos todos los ID de cuenta.

```sh
sync-server backup --to /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

`backup` funciona con seguridad mientras SQLite está en línea y marca la copia para que `serve` rechace abrirla directamente. Para restaurar SQLite, detén `serve` y ejecuta `restore`:

```sh
sync-server restore --from /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

Si el archivo SQLite anterior resulta ilegible, `restore` lo aparta como `sync.sqlite3.damaged-<timestamp>` e imprime la ruta. `serve` puede arrancar en cuanto el comando muestre la nueva generación de restauración mientras termina la comprobación del almacén de blobs. En PostgreSQL, usa `pg_dump` o `pg_basebackup`, guarda el secreto con cada copia y ejecuta `mark-restored` antes de arrancar `serve` tras cualquier restauración o conmutación asíncrona.

Durante una comprobación de restauración, los objetos ausentes de la base de datos se mueven bajo el prefijo `quarantine` durante 7 días antes de borrarse; los objetos que vuelven a aparecer se restauran. Los clientes permanecen detenidos contra una base restaurada hasta que `restore` o `mark-restored` avance la generación. Si se pierde estado firmado, indica a los usuarios que usen Reset devices o Set up sync again, y espera que las sesiones creadas tras la copia vuelvan a iniciar sesión.

## Comprobar la salud del servidor

Apunta tu orquestador a `sync-server healthcheck` o `GET /v2/ready` para confirmar que el almacén acepta escrituras. `GET /v2/ready` no exige sesión ni límite de tasa, ejecuta una escritura real como máximo una vez cada `2s` y responde HTTP 200 si todo va bien. `GET /v2/limits` lee solo de memoria y confirma que el proceso sigue vivo sin probar la base de datos.

Ejecuta el servidor bajo un supervisor que lo reinicie al salir. Termina con error si la base de datos avanza a otra generación de restauración o si se detiene el escritor de SQLite. Los registros diarios se guardan en `logs/` dentro del directorio de datos durante 14 días e incluyen únicamente plantillas de ruta, ID de petición y códigos de estado. Cada archivo deja de aceptar líneas de peticiones al llegar a `64 MiB` y sigue registrando avisos y errores hasta `128 MiB`.

A continuación, revisa cada variable de entorno en [Configuración del servidor](/es/docs/self-hosting/configuration/). El manual completo para operadores también está en [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md), y el protocolo en [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md).
