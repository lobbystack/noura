---
title: Self-Hosting Overview
navLabel: Overview
description: Deploy the MIT-licensed sync server with Docker, Dokploy, or the standalone binary on SQLite or PostgreSQL.
tab: self-hosting
group: Self-Hosting
order: 1
contentType: How-to
---

Run one `sync-server` binary with a data directory beside it to host encrypted sync yourself. Without a database URL, the server stores state in SQLite inside that directory for a single instance. With a PostgreSQL URL and an S3-compatible bucket, you can run multiple instances behind one database. The server stores ciphertext and routing metadata only, and your devices keep every content key.

> [!NOTE] Every remote client requires HTTPS, so set `NOURA_PUBLIC_ORIGIN` for any address outside loopback.

## Choose your storage mode

Pick SQLite for a single server or PostgreSQL when you want horizontal scaling and shared state across instances.

| Mode | Database | Blob storage | Instances |
| --- | --- | --- | --- |
| Single node | SQLite in `NOURA_DATA_DIR` | Local `blobs/` folder or S3 | One instance |
| Multi-node | PostgreSQL via `NOURA_DATABASE_URL` | Shared S3-compatible bucket | Multiple instances |

## Run with Docker

The container image bundles the static `sync-server` binary and the `account-web` WebAssembly module required for passkey ceremonies and share links. Build it from the repository root and mount a persistent volume at `/data`.

```sh
docker build -f crates/sync-server/Dockerfile -t noura-sync-server .
docker run -d --name noura-sync \
  -v noura-data:/data -p 8080:8080 \
  -e NOURA_PUBLIC_ORIGIN=https://sync.example.com \
  -e NOURA_ALLOWED_EMAILS=you@example.com \
  -e NOURA_SMTP_URL=smtp://user:your_smtp_password_here@mail.example.com \
  noura-sync-server
```

The container listens on `0.0.0.0:8080`, runs as UID 10001 (`noura`), and checks health with `sync-server healthcheck`. Its entrypoint runs `migrate` before `serve`, so an empty volume initializes automatically. On hosts that mount new volumes as `root`, start the container as `root`; the entrypoint changes ownership of `/data` to `noura` and drops privileges before starting the server.

## Deploy with Dokploy

The repository ships `.dokploy/docker-compose.sync-v2.yml`, which configures the image, volume, file-descriptor limit (`nofile: 4096`), and a `40s` stop grace period without embedding secrets or hostnames.

1. Create a Compose service from the repository and set its path to `.dokploy/docker-compose.sync-v2.yml`.
2. Set `NOURA_PUBLIC_ORIGIN`, `NOURA_ALLOWED_EMAILS`, `NOURA_MAIL_FROM`, and either `NOURA_SMTP_URL` or `NOURA_RESEND_API_KEY` in the service environment.
3. Attach your HTTPS domain to `sync-server` on container port `8080`.
4. Deploy the service.

The Compose file sets `NOURA_TRUSTED_PROXY_HEADER` to `x-real-ip` because Traefik overwrites that header on every request, and it publishes no host port so only Traefik reaches the server. If you add another proxy in front of Traefik, update that header to match the outer proxy. To run PostgreSQL instead of SQLite, set `NOURA_DATABASE_URL` and `NOURA_SERVER_SECRET` and keep the same secret across deployments.

## Run the binary directly

Build the server with Cargo and build the `account-web` assets with the helper script when running outside Docker. CI targets `x86_64-unknown-linux-musl` for a fully static binary.

```sh
cargo build -p sync-server --release
scripts/build-account-web.sh /opt/noura/account-web
sync-server migrate --data /var/lib/noura
NOURA_ACCOUNT_WEB_DIR=/opt/noura/account-web \
  sync-server serve --data /var/lib/noura --listen 127.0.0.1:8080
```

`serve` refuses to start against a database that `migrate` hasn’t brought up to date. Passkeys and the encrypted share viewer won’t load unless `NOURA_ACCOUNT_WEB_DIR` points to the built `account-web` folder.

## Commands

Every command honors `NOURA_DATA_DIR`, `NOURA_DATABASE_URL`, and `NOURA_LISTEN`, and explicit flags override those variables.

| Command | Purpose |
| --- | --- |
| `migrate` | Creates or updates the database; creates `server-secret` on first SQLite run. |
| `serve` | Runs HTTP and realtime sync until interrupted, then drains in-flight requests for up to `30s`. |
| `healthcheck` | Queries `GET /v2/ready` and exits `0` if a write succeeds within `5s`. |
| `backup --to FILE` | Copies a live SQLite database and writes its matching secret to `FILE.secret`. |
| `restore --from FILE` | Restores a SQLite backup and optional `--secret FILE` into `--data DIR`. |
| `mark-restored` | Advances the restore generation after a PostgreSQL restore or manual copy. |
| `blobs migrate-to-s3` | Copies disk blob segments to S3, verifies each hash, and deletes local copies. |
| `billing grandfather --plan PLAN` | Assigns existing accounts a kept plan before turning on billing. |
| `billing announce-price` | Records a price change at least 30 days ahead and queues subscriber notices. |
| `version` | Prints the binary version and linked libraries. |

## Back up and restore

Back up the database, the 32-byte server secret, and the blob store together because losing the server secret strands every account ID.

```sh
sync-server backup --to /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

`backup` runs safely while SQLite is online and stamps the copy so `serve` refuses to open it directly. To restore SQLite, stop `serve` and run `restore`:

```sh
sync-server restore --from /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

If the old SQLite file is unreadable, `restore` moves it aside as `sync.sqlite3.damaged-<timestamp>` and prints the path. `serve` can start as soon as the command prints the new restore generation while the blob store check finishes. On PostgreSQL, use `pg_dump` or `pg_basebackup`, keep the server secret with each backup, and run `mark-restored` before starting `serve` after any restore or asynchronous failover.

During a restore check, objects missing from the database move under a `quarantine` prefix and stay for 7 days before deletion; objects that return to the database move back. Clients stay stopped against a restored database until `restore` or `mark-restored` advances the restore generation. When signed state is lost, tell users to use Reset devices or Set up sync again, and expect sessions created after the backup to sign in again.

## Check server health

Point your orchestrator at `sync-server healthcheck` or `GET /v2/ready` to verify that the store can commit writes. `GET /v2/ready` needs no session, has no rate limit, performs a real write at most once every `2s`, and returns HTTP 200 when healthy. `GET /v2/limits` reads from memory only and confirms that the process is alive without testing the database.

Run the server under a supervisor that restarts it on exit. It terminates with an error if the database advances to another restore generation or if the SQLite writer stops. Daily logs live under `logs/` in the data directory for 14 days and record route templates, request IDs, and status codes only. Each log stops accepting request lines at `64 MiB`, then continues logging warnings and errors up to `128 MiB`.

Next, review every environment variable in [Server Configuration](/docs/self-hosting/configuration/). The full canonical operator manual also lives in [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md), and the wire protocol sits in [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md).
