---
title: Server Configuration
navLabel: Server Configuration
description: Reference for sync-server environment variables, S3 storage, email transports, rate limits, and optional Polar billing.
tab: self-hosting
group: Self-Hosting
order: 2
contentType: Reference
---

`sync-server serve` reads all runtime configuration from environment variables. Command flags override `NOURA_DATA_DIR`, `NOURA_DATABASE_URL`, `NOURA_LISTEN`, and `NOURA_PUBLIC_ORIGIN`. Without optional billing variables, every account shares the limits you configure here.

## Core settings

These variables control storage location, network binding, access allowlists, and process limits.

| Variable | Default | Purpose |
| --- | --- | --- |
| `NOURA_DATA_DIR` | `data` | Directory holding logs, and SQLite plus `server-secret` in SQLite mode. |
| `NOURA_LISTEN` | `127.0.0.1:8080` | Bind address and port. |
| `NOURA_DATABASE_URL` | none | PostgreSQL connection URL; omit to use SQLite. |
| `NOURA_SERVER_SECRET` | none | PostgreSQL server secret as 64 hex digits. |
| `NOURA_SERVER_SECRET_FILE` | none | Path to a file containing the PostgreSQL server secret. |
| `NOURA_PUBLIC_ORIGIN` | `http://localhost:{port}` on loopback | Public HTTPS origin clients use to reach the server. |
| `NOURA_ALLOWED_EMAILS` | empty | Comma-separated emails allowed to sign up, or `*` for anyone; empty admits nobody. |
| `NOURA_ACCOUNT_WEB_DIR` | none | Directory containing the `account-web` build; the container sets `/usr/share/noura/account-web`. |
| `NOURA_TRUSTED_PROXY_HEADER` | none | Header your reverse proxy sets to the client IP, such as `x-real-ip`. |
| `NOURA_MAX_CONNECTIONS` | `1024` | Maximum open connections, including realtime channels; extras wait in backlog. |

A `*` mixed alongside specific addresses in `NOURA_ALLOWED_EMAILS` is ignored so a typo can’t accidentally open registration. Keep the process file-descriptor limit above `NOURA_MAX_CONNECTIONS`.

## Email delivery

Sign-up and email sign-in require either an SMTP URL or a Resend API key. If you set both, `NOURA_SMTP_URL` takes precedence.

| Variable | Default | Purpose |
| --- | --- | --- |
| `NOURA_MAIL_FROM` | `Noura <noura@localhost>` | Sender address for sign-in and plan notices. |
| `NOURA_SMTP_URL` | none | SMTP server connection URL for mail delivery. |
| `NOURA_RESEND_API_KEY` | none | Resend HTTPS API key, used when `NOURA_SMTP_URL` isn’t set. |
| `NOURA_RESEND_ENDPOINT` | Resend default | Custom endpoint URL for the Resend-compatible API. |

## Server secret and PostgreSQL

Account IDs derive from a 32-byte server secret, and the database stores a key check that `serve`, `migrate`, `restore`, and `mark-restored` verify on startup. In SQLite mode, the first `migrate` creates `server-secret` inside `NOURA_DATA_DIR`, and passing `NOURA_SERVER_SECRET` or `NOURA_SERVER_SECRET_FILE` fails. In PostgreSQL mode, generate a secret with `openssl rand -hex 32` and pass the identical value to every instance.

```sh
export NOURA_DATABASE_URL="postgres://noura:your_db_password_here@db.internal:5432/sync?sslmode=require"
export NOURA_SERVER_SECRET="$(openssl rand -hex 32)"
sync-server migrate
```

Three PostgreSQL rules protect privacy and consistency:

- Keep `track_commit_timestamp` off; `serve` refuses to start if it’s enabled.
- Keep WAL retention short and skip WAL archiving if you don’t want commit times on disk.
- Use synchronous replication for standby failover so promoted standbys don’t drop committed records.

## Retention, quotas, and policy cache

These byte limits bound retained log history, per-workspace storage, and in-memory policy verification.

| Variable | Default | Purpose |
| --- | --- | --- |
| `NOURA_RETAINED_BYTES` | `1073741824` (`1 GiB`) | History weight kept behind each domain’s checkpoint before pruning. |
| `NOURA_WORKSPACE_QUOTA_BYTES` | unlimited | Live data, policy changes, and epoch bundle quota per workspace. |
| `NOURA_POLICY_CACHE_BYTES` | `268435456` (`256 MiB`) | Approximate memory budget for cached verified policy chains. |

A workspace with 20 members and 200 policy changes uses roughly `25 MiB` of policy cache. A workspace with 50 members of 3 devices each and 1,000 policy changes uses about `300 MiB`; when a chain exceeds the cache, the server re-verifies it per request, which took `0.4s` in testing. Raise `NOURA_POLICY_CACHE_BYTES` if you host large shared workspaces.

## Object storage (S3, R2, and OVH)

Blob segments live under `blobs/` in `NOURA_DATA_DIR` until you set `NOURA_S3_BUCKET`. Authentication and region use standard AWS environment variables: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION` (default `us-east-1`), and optional `AWS_SESSION_TOKEN` or instance roles.

| Variable | Default | Purpose |
| --- | --- | --- |
| `NOURA_S3_BUCKET` | none | Bucket name storing encrypted `1 MiB` blob segments. |
| `NOURA_S3_ENDPOINT` | AWS default | Custom endpoint URL for an S3-compatible service. |
| `NOURA_S3_VIRTUAL_HOSTED` | `false` | Accepts `true`, `1`, `false`, or `0`; uses subdomain bucket addressing when `true`. |

With a custom endpoint, `sync-server` uses path-style URLs (`https://endpoint/bucket`) by default, which Cloudflare R2 accepts with `AWS_REGION=auto`. Providers such as OVH Object Storage require virtual-hosted URLs (`https://bucket.endpoint_host`):

```sh
NOURA_S3_BUCKET=your_bucket_name_here
NOURA_S3_ENDPOINT=https://s3.us-east-va.io.cloud.ovh.us
NOURA_S3_VIRTUAL_HOSTED=true
AWS_REGION=us-east-va
AWS_ACCESS_KEY_ID=your_access_key_id_here
AWS_SECRET_ACCESS_KEY=your_secret_access_key_here
```

To migrate an existing disk store to S3, stop `serve`, export the same `NOURA_S3_*` and `AWS_*` variables, and run:

```sh
sync-server blobs migrate-to-s3 --data /var/lib/noura
```

The command verifies each segment’s BLAKE3 hash before deleting the local copy and resumes safely if interrupted. Keep `NOURA_S3_BUCKET` set when you restart `serve`.

## Rate limits

Default limits allow a new device to bootstrap 100,000 objects and `10 GB` of attachments in about 20 minutes. Every variable accepts a whole number, and counts share one store allowance across all PostgreSQL instances.

| Variable | Default | Scope |
| --- | --- | --- |
| `NOURA_RATE_PUSHES_PER_SECOND` | `10` | Pushes per device. |
| `NOURA_RATE_PUSH_BYTES_PER_MINUTE` | `67108864` (`64 MiB`) | Push body bytes per device. |
| `NOURA_RATE_UPLOAD_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | Blob upload bytes per device. |
| `NOURA_RATE_READ_BYTES_PER_MINUTE` | `134217728` (`128 MiB`) | Pull, chain, checkpoint, policy, and key bytes per device. |
| `NOURA_RATE_BOOTSTRAP_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | `live`, `manifest`, and blob range bytes per device. |
| `NOURA_RATE_OTHER_REQUESTS_PER_MINUTE` | `600` | Other sync requests per device. |
| `NOURA_RATE_SIGN_IN_PER_MINUTE` | `30` | Device grants, magic links, passkeys, and reset codes per client IP. |

Keep every byte limit above `1 MiB`, the largest single request or response. Exceeded limits return HTTP 429 with `rate_limited` and `retry_after_seconds`, and desktop clients retry automatically.

## Reverse proxy and connections

Configure `NOURA_TRUSTED_PROXY_HEADER` only when a reverse proxy overwrites or appends the header on every request and clients can’t bypass the proxy. For list headers such as `x-forwarded-for`, the server reads the last entry appended by your proxy. IPv6 clients count by `/64`, and rate counters store a keyed hash of the address.

Set container stop timeouts to at least `40s` so the server’s `30s` shutdown drain finishes cleanly. A crashed server leaves its store lease behind for up to `90s` before expiring automatically.

## Optional Polar billing

Leave the Polar variables unset to skip billing completely. To sell hosted plans through Polar as merchant of record, set all three core `NOURA_POLAR_*` variables and all three required `NOURA_MERCHANT_*` variables together.

| Variable | Default | Purpose |
| --- | --- | --- |
| `NOURA_POLAR_ACCESS_TOKEN` | none | Organization token with `products:read`, `checkouts:write`, `customer_sessions:write`, `subscriptions:write`, and `refunds:write`. |
| `NOURA_POLAR_WEBHOOK_SECRET` | none | Raw webhook secret starting with `whsec_`. |
| `NOURA_POLAR_PRODUCTS` | none | Comma-separated `plan=product_id` pairs for `standard_year`, `standard_month`, `plus_year`, `plus_month`, `plus_100gb_year`, and `plus_100gb_month`. |
| `NOURA_POLAR_API` | `https://api.polar.sh` | Polar HTTPS API base; use `https://sandbox-api.polar.sh` for testing. |
| `NOURA_MERCHANT_NAME` | none | Legal seller name shown on account pages and plan email. |
| `NOURA_MERCHANT_ADDRESS` | none | Street address shown on account pages and plan email. |
| `NOURA_MERCHANT_EMAIL` | none | Support email shown on account pages and plan email. |
| `NOURA_MERCHANT_PHONE` | none | Optional seller phone number. |
| `NOURA_TERMS_URL` | `https://noura.app/terms/` | English terms URL linked in billing email. |
| `NOURA_TERMS_URL_FR` | `https://noura.app/fr/terms/` | French terms URL linked in billing email. |
| `NOURA_SIGN_UPS_PER_DAY` | `5` with billing, else unlimited | New accounts allowed per client IP per UTC day. |
| `NOURA_BLOCKED_EMAIL_DOMAINS` | none | Path to a newline-delimited domain blocklist layered on top of built-in disposable domains. |

Point your Polar webhook endpoint at `https://sync.example.com/billing/polar/webhook` using the Raw format on API version `2026-10` for `order.paid` and the subscription lifecycle events (`created`, `active`, `updated`, `canceled`, `uncanceled`, `past_due`, `revoked`, `paused`, and `resumed`). Before restarting with billing enabled on a server that already holds accounts, run `sync-server billing grandfather --plan operator` (or a plan ID, or `free`); `serve` refuses to start with billing enabled until you do. To announce a price change at least 30 days ahead, run `sync-server billing announce-price` with `--plan`, `--effective`, `--old-en`, `--new-en`, `--old-fr`, and `--new-fr`, then update the price in Polar yourself.

See [Self-Hosting Overview](/docs/self-hosting/overview/) for deployment commands and backup steps, or read the full operator guide in [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md).
