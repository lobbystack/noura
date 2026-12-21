---
title: Configuración del servidor
navLabel: Configuración del servidor
description: Referencia de variables de entorno de sync-server, almacenamiento S3, correo electrónico, límites de tasa y facturación opcional con Polar.
tab: self-hosting
group: Autoalojamiento
order: 2
contentType: Reference
---

`sync-server serve` lee toda la configuración en ejecución desde variables de entorno. Los argumentos de línea de comandos prevalecen sobre `NOURA_DATA_DIR`, `NOURA_DATABASE_URL`, `NOURA_LISTEN` y `NOURA_PUBLIC_ORIGIN`. Sin las variables opcionales de facturación, todas las cuentas comparten los límites configurados aquí.

## Ajustes principales

Estas variables controlan la ubicación de almacenamiento, el enlace de red, las listas de acceso y los límites del proceso.

| Variable | Predeterminado | Propósito |
| --- | --- | --- |
| `NOURA_DATA_DIR` | `data` | Directorio con registros y, en modo SQLite, la base y `server-secret`. |
| `NOURA_LISTEN` | `127.0.0.1:8080` | Dirección y puerto de escucha. |
| `NOURA_DATABASE_URL` | ninguno | URL de conexión PostgreSQL; omítela para usar SQLite. |
| `NOURA_SERVER_SECRET` | ninguno | Secreto del servidor PostgreSQL en 64 dígitos hexadecimales. |
| `NOURA_SERVER_SECRET_FILE` | ninguno | Ruta a un archivo con el secreto del servidor PostgreSQL. |
| `NOURA_PUBLIC_ORIGIN` | `http://localhost:{port}` en loopback | Origen público HTTPS que usan los clientes para conectarse. |
| `NOURA_ALLOWED_EMAILS` | vacío | Correos separados por comas autorizados para registrarse, o `*` para todos; vacío no admite a nadie. |
| `NOURA_ACCOUNT_WEB_DIR` | ninguno | Directorio con la compilación de `account-web`; el contenedor fija `/usr/share/noura/account-web`. |
| `NOURA_TRUSTED_PROXY_HEADER` | ninguno | Cabecera donde tu proxy inverso escribe la IP del cliente, como `x-real-ip`. |
| `NOURA_MAX_CONNECTIONS` | `1024` | Máximo de conexiones abiertas, incluidos canales en tiempo real; las adicionales esperan en cola. |

Un `*` mezclado con direcciones concretas en `NOURA_ALLOWED_EMAILS` se ignora para evitar que un error tipográfico abra el registro por accidente. Mantén el límite de descriptores de archivo del proceso por encima de `NOURA_MAX_CONNECTIONS`.

## Envío de correo

El registro y el inicio de sesión por correo necesitan una URL SMTP o una clave API de Resend. Si defines ambas, prevalece `NOURA_SMTP_URL`.

| Variable | Predeterminado | Propósito |
| --- | --- | --- |
| `NOURA_MAIL_FROM` | `Noura <noura@localhost>` | Dirección remitente para avisos de acceso y plan. |
| `NOURA_SMTP_URL` | ninguno | URL de conexión del servidor SMTP. |
| `NOURA_RESEND_API_KEY` | ninguno | Clave API HTTPS de Resend, usada si `NOURA_SMTP_URL` no está definida. |
| `NOURA_RESEND_ENDPOINT` | predeterminado de Resend | URL personalizada para una API compatible con Resend. |

## Secreto del servidor y PostgreSQL

Los ID de cuenta derivan de un secreto de 32 bytes y la base guarda una comprobación de clave que `serve`, `migrate`, `restore` y `mark-restored` verifican al arrancar. En modo SQLite, el primer `migrate` crea `server-secret` dentro de `NOURA_DATA_DIR`, y pasar `NOURA_SERVER_SECRET` o `NOURA_SERVER_SECRET_FILE` produce un error. En modo PostgreSQL, genera un secreto con `openssl rand -hex 32` y pasa el mismo valor a todas las instancias.

```sh
export NOURA_DATABASE_URL="postgres://noura:your_db_password_here@db.internal:5432/sync?sslmode=require"
export NOURA_SERVER_SECRET="$(openssl rand -hex 32)"
sync-server migrate
```

Tres reglas de PostgreSQL protegen la privacidad y la consistencia:

- Mantén `track_commit_timestamp` desactivado; `serve` se niega a arrancar si está habilitado.
- Mantén corta la retención de WAL y evita archivarlo si no quieres conservar horas de confirmación en disco.
- Usa replicación síncrona para conmutación en espera de modo que las réplicas promovidas no pierdan registros confirmados.

## Retención, cuotas y caché de políticas

Estos límites en bytes acotan el historial conservado, el almacenamiento por espacio de trabajo y la verificación en memoria de políticas.

| Variable | Predeterminado | Propósito |
| --- | --- | --- |
| `NOURA_RETAINED_BYTES` | `1073741824` (`1 GiB`) | Peso de historial conservado tras el punto de control de cada dominio antes de podar. |
| `NOURA_WORKSPACE_QUOTA_BYTES` | ilimitado | Cuota de datos en vivo, cambios de política y paquetes de época por espacio. |
| `NOURA_POLICY_CACHE_BYTES` | `268435456` (`256 MiB`) | Presupuesto aproximado de memoria para cadenas de políticas verificadas en caché. |

Un espacio con 20 miembros y 200 cambios de política consume cerca de `25 MiB` de caché. Uno con 50 miembros de 3 dispositivos cada uno y 1.000 cambios consume unos `300 MiB`; cuando una cadena excede la caché, el servidor la vuelve a verificar en cada petición (`0.4s` en pruebas). Aumenta `NOURA_POLICY_CACHE_BYTES` si alojas espacios compartidos grandes.

## Almacenamiento de objetos (S3, R2 y OVH)

Los segmentos de blobs viven en `blobs/` dentro de `NOURA_DATA_DIR` hasta que defines `NOURA_S3_BUCKET`. La autenticación y región usan las variables estándar de AWS: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION` (`us-east-1` por defecto) y opcionalmente `AWS_SESSION_TOKEN` o roles de instancia.

| Variable | Predeterminado | Propósito |
| --- | --- | --- |
| `NOURA_S3_BUCKET` | ninguno | Nombre del bucket que almacena segmentos cifrados de `1 MiB`. |
| `NOURA_S3_ENDPOINT` | predeterminado de AWS | URL personalizada para un servicio compatible con S3. |
| `NOURA_S3_VIRTUAL_HOSTED` | `false` | Acepta `true`, `1`, `false` o `0`; usa subdominios de bucket cuando es `true`. |

Con un punto final personalizado, `sync-server` usa URL estilo ruta (`https://endpoint/bucket`) de forma predeterminada, compatible con Cloudflare R2 junto a `AWS_REGION=auto`. Proveedores como OVH Object Storage requieren URL con host virtual (`https://bucket.endpoint_host`):

```sh
NOURA_S3_BUCKET=your_bucket_name_here
NOURA_S3_ENDPOINT=https://s3.us-east-va.io.cloud.ovh.us
NOURA_S3_VIRTUAL_HOSTED=true
AWS_REGION=us-east-va
AWS_ACCESS_KEY_ID=your_access_key_id_here
AWS_SECRET_ACCESS_KEY=your_secret_access_key_here
```

Para migrar un almacén local a S3, detén `serve`, exporta las mismas variables `NOURA_S3_*` y `AWS_*`, y ejecuta:

```sh
sync-server blobs migrate-to-s3 --data /var/lib/noura
```

El comando verifica el hash BLAKE3 de cada segmento antes de borrar la copia local y se reanuda de forma segura si se interrumpe. Mantén `NOURA_S3_BUCKET` definido cuando vuelvas a arrancar `serve`.

## Límites de tasa

Los límites predeterminados permiten que un dispositivo nuevo cargue 100.000 objetos y `10 GB` de adjuntos en unos 20 minutos. Cada variable acepta un número entero y los contadores se comparten entre todas las instancias PostgreSQL.

| Variable | Predeterminado | Ámbito |
| --- | --- | --- |
| `NOURA_RATE_PUSHES_PER_SECOND` | `10` | Envíos (`push`) por dispositivo. |
| `NOURA_RATE_PUSH_BYTES_PER_MINUTE` | `67108864` (`64 MiB`) | Bytes de cuerpo en envíos por dispositivo. |
| `NOURA_RATE_UPLOAD_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | Bytes de subida de blobs por dispositivo. |
| `NOURA_RATE_READ_BYTES_PER_MINUTE` | `134217728` (`128 MiB`) | Bytes de lectura de pull, cadena, punto de control, políticas y claves por dispositivo. |
| `NOURA_RATE_BOOTSTRAP_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | Bytes de `live`, `manifest` y rangos de blobs por dispositivo. |
| `NOURA_RATE_OTHER_REQUESTS_PER_MINUTE` | `600` | Otras peticiones de sincronización por dispositivo. |
| `NOURA_RATE_SIGN_IN_PER_MINUTE` | `30` | Concesiones, enlaces mágicos, *passkeys* y códigos de reinicio por IP. |

Mantén cada límite de bytes por encima de `1 MiB`, el tamaño máximo de una sola petición o respuesta. Superar un límite devuelve HTTP 429 con `rate_limited` y `retry_after_seconds`, y los clientes de escritorio reintentan automáticamente.

## Proxy inverso y conexiones

Configura `NOURA_TRUSTED_PROXY_HEADER` solo cuando un proxy inverso sobrescribe o añade la cabecera en cada petición y los clientes no pueden saltárselo. Para cabeceras de lista como `x-forwarded-for`, el servidor lee la última entrada añadida por el proxy. Los clientes IPv6 se agrupan por `/64` y los contadores guardan un hash con clave de la dirección.

Ajusta el tiempo de parada de los contenedores a al menos `40s` para que el drenaje de `30s` termine limpiamente. Un servidor caído deja su concesión activa hasta `90s` antes de expirar sola.

## Facturación opcional con Polar

Deja vacías las variables de Polar para omitir la facturación por completo. Para vender planes alojados a través de Polar como comerciante registrado (*merchant of record*), define juntas las tres variables principales `NOURA_POLAR_*` y las tres obligatorias `NOURA_MERCHANT_*`.

| Variable | Predeterminado | Propósito |
| --- | --- | --- |
| `NOURA_POLAR_ACCESS_TOKEN` | ninguno | Token de organización con `products:read`, `checkouts:write`, `customer_sessions:write`, `subscriptions:write` y `refunds:write`. |
| `NOURA_POLAR_WEBHOOK_SECRET` | ninguno | Secreto de webhook sin procesar que empieza por `whsec_`. |
| `NOURA_POLAR_PRODUCTS` | ninguno | Pares `plan=product_id` separados por comas para `standard_year`, `standard_month`, `plus_year`, `plus_month`, `plus_100gb_year` y `plus_100gb_month`. |
| `NOURA_POLAR_API` | `https://api.polar.sh` | Base HTTPS de la API de Polar; usa `https://sandbox-api.polar.sh` para pruebas. |
| `NOURA_MERCHANT_NAME` | ninguno | Nombre legal del vendedor mostrado en cuentas y correos. |
| `NOURA_MERCHANT_ADDRESS` | ninguno | Dirección postal mostrada en cuentas y correos. |
| `NOURA_MERCHANT_EMAIL` | ninguno | Correo de soporte mostrado en cuentas y correos. |
| `NOURA_MERCHANT_PHONE` | ninguno | Teléfono opcional del vendedor. |
| `NOURA_TERMS_URL` | `https://noura.app/terms/` | URL de términos en inglés enlazada en correos de facturación. |
| `NOURA_TERMS_URL_FR` | `https://noura.app/fr/terms/` | URL de términos en francés enlazada en correos de facturación. |
| `NOURA_SIGN_UPS_PER_DAY` | `5` con facturación; si no, ilimitado | Cuentas nuevas permitidas por IP y día UTC. |
| `NOURA_BLOCKED_EMAIL_DOMAINS` | ninguno | Ruta a una lista de dominios bloqueados por línea añadida a los dominios desechables integrados. |

Apunta el webhook de Polar a `https://sync.example.com/billing/polar/webhook` usando formato Raw y versión de API `2026-10` para `order.paid` y los eventos de ciclo de vida de suscripciones (`created`, `active`, `updated`, `canceled`, `uncanceled`, `past_due`, `revoked`, `paused` y `resumed`). Si tu servidor ya tiene cuentas, ejecuta `sync-server billing grandfather --plan operator` (o un ID de plan o `free`) antes de reiniciar con facturación; `serve` se niega a arrancar hasta hacerlo. Para anunciar un cambio de precio al menos 30 días antes, ejecuta `sync-server billing announce-price` con `--plan`, `--effective`, `--old-en`, `--new-en`, `--old-fr` y `--new-fr`, y después actualiza el precio en Polar manualmente.

Consulta [Autoalojamiento](/es/docs/self-hosting/overview/) para los comandos de despliegue y copia de seguridad, o lee la guía completa para operadores en [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md).
