# How do I run my own Noura sync server?

You run one binary, `sync-server`, with a data directory beside it. With no database URL it keeps everything in SQLite in that directory, on one instance. With a PostgreSQL URL you can run several instances on one database. The server stores only ciphertext and the metadata that [§29 of the sync protocol](workspace-format/sync-v2.md#29-what-the-server-stores) lists, and your devices keep the keys.

## Start the server

Use the container image, or run the binary yourself. Either way, a device needs an HTTPS origin to reach the server, so set `NOURA_PUBLIC_ORIGIN` on anything but a loopback address.

### Run the container image

Build the image from the repository root, then start it with a volume for `/data`:

```sh
docker build -f crates/sync-server/Dockerfile -t noura-sync-server .
docker run -d --name noura-sync \
  -v noura-data:/data -p 8080:8080 \
  -e NOURA_PUBLIC_ORIGIN=https://sync.example.com \
  -e NOURA_ALLOWED_EMAILS=you@example.com \
  -e NOURA_SMTP_URL=smtp://user:your_smtp_password_here@mail.example.com \
  noura-sync-server
```

The image holds the static binary and the account-web module that the account pages load. It runs as the user `noura` (UID 10001), listens on `0.0.0.0:8080` and keeps its data in `/data`. Its `HEALTHCHECK` runs `sync-server healthcheck`.

The entrypoint runs `migrate` before `serve`, so an empty volume starts on its own. On a platform that mounts volumes as root, start the container as root: the entrypoint hands `/data` to `noura` and drops root before the server starts.

### Deploy on Dokploy

`.dokploy/docker-compose.sync-v2.yml` runs the image with its health check and a named volume for `/data`. The file holds no secret and no hostname, so you set those in Dokploy.

1. Create a Compose service from this repository, and set the compose path to `.dokploy/docker-compose.sync-v2.yml`.
2. In the service's environment, set `NOURA_PUBLIC_ORIGIN`, `NOURA_ALLOWED_EMAILS`, `NOURA_MAIL_FROM` and either `NOURA_SMTP_URL` or `NOURA_RESEND_API_KEY`. To sell plans, also set the `NOURA_POLAR_*` variables ([Sell plans with Polar](#sell-plans-with-polar)).
3. Add your domain to the `sync-server` service on container port 8080, with HTTPS on.
4. Deploy.

The server keeps SQLite, the server secret, blob segments and logs in the volume, so back up that volume or run `backup` on a schedule. To use PostgreSQL, also set `NOURA_DATABASE_URL` and `NOURA_SERVER_SECRET`, and keep the same secret across deployments.

The file sets `NOURA_TRUSTED_PROXY_HEADER` to `x-real-ip`, which Traefik overwrites on every request, and publishes no port, so only Traefik reaches the server. If you put another proxy in front of Traefik, set this variable to the header that proxy controls. The file also gives the server 40 seconds to stop and restarts it after it exits.

### Run the binary

Build `sync-server` with `cargo build -p sync-server --release`, and `scripts/build-account-web.sh` for the pages' module. CI builds the binary for `x86_64-unknown-linux-musl`, which links nothing at run time.

```sh
sync-server migrate --data /var/lib/noura
NOURA_ACCOUNT_WEB_DIR=/opt/noura/account-web \
  sync-server serve --data /var/lib/noura --listen 127.0.0.1:8080
```

`serve` refuses a database that `migrate` hasn't brought up to date. Passkeys and the share viewer need `NOURA_ACCOUNT_WEB_DIR`.

## Commands

Each command reads `NOURA_DATA_DIR`, `NOURA_DATABASE_URL` and `NOURA_LISTEN`, and the flags override them:

| Command | What it does |
|---|---|
| `migrate [--data DIR] [--database-url URL]` | Creates or updates the database. In SQLite mode the first run creates the server secret. |
| `serve [--data DIR] [--database-url URL] [--listen ADDRESS] [--origin ORIGIN]` | Serves until it gets an interrupt or a terminate signal, then closes realtime channels and waits up to 30 seconds for requests in flight. |
| `healthcheck [--listen ADDRESS]` | Exits 0 when a Noura sync server answers `GET /v2/ready` within 5 seconds. |
| `backup --to FILE [--data DIR]` | Copies a running SQLite database, and writes the secret to `FILE.secret`. |
| `restore --from FILE [--secret FILE] [--data DIR]` | Puts a SQLite backup into a data directory. |
| `mark-restored [--data DIR] [--database-url URL]` | Records a restore you did with other tools. |
| `blobs migrate-to-s3 [--data DIR]` | Moves blob segments from the data directory to S3. |
| `billing grandfather --plan PLAN [--data DIR] [--database-url URL]` | Gives every account the server holds a plan it keeps once the server sells plans. |
| `billing announce-price --plan PLAN --effective DATE …` | Records a price change and mails its notices. |
| `version` | Prints the version and the libraries the binary links. |

## Settings

`serve` reads these variables:

| Variable | Default | Meaning |
|---|---|---|
| `NOURA_DATA_DIR` | `data` | The data directory |
| `NOURA_LISTEN` | `127.0.0.1:8080` | The address and port |
| `NOURA_DATABASE_URL` | none | The PostgreSQL URL; without one the server uses SQLite |
| `NOURA_SERVER_SECRET` | none | PostgreSQL mode: the secret as 64 hexadecimal digits |
| `NOURA_SERVER_SECRET_FILE` | none | PostgreSQL mode: a mounted file that holds the secret |
| `NOURA_PUBLIC_ORIGIN` | `http://localhost:{port}` on loopback | The HTTPS origin people reach the server at |
| `NOURA_ALLOWED_EMAILS` | empty | The addresses that may sign up, separated by commas, or `*` for anyone; empty admits nobody |
| `NOURA_MAIL_FROM` | `Noura <noura@localhost>` | The sender of sign-in mail |
| `NOURA_SMTP_URL` | none | Send mail through this SMTP server |
| `NOURA_RESEND_API_KEY` | none | Send mail through Resend, when no SMTP URL is set |
| `NOURA_RESEND_ENDPOINT` | Resend's | Another endpoint for that API |
| `NOURA_ACCOUNT_WEB_DIR` | none | The account-web build; the image sets it |
| `NOURA_RETAINED_BYTES` | 1 GiB | The log weight each domain keeps behind a checkpoint |
| `NOURA_WORKSPACE_QUOTA_BYTES` | unlimited | The storage quota of each workspace |
| `NOURA_POLICY_CACHE_BYTES` | 256 MiB | About how much memory the verified policy chains the server keeps may take |
| `NOURA_S3_BUCKET` | none | Keep blob segments in this bucket |
| `NOURA_S3_ENDPOINT` | AWS | The endpoint of an S3-compatible service |
| `NOURA_S3_VIRTUAL_HOSTED` | false | Address the bucket as a subdomain of the endpoint's host instead of a path under it |
| `AWS_ACCESS_KEY_ID` | none | The credential ID for the bucket, from the environment or the machine's role |
| `AWS_SECRET_ACCESS_KEY` | none | The secret key for the bucket, with `AWS_ACCESS_KEY_ID` |
| `AWS_REGION` | `us-east-1` | The bucket's region, such as `auto` for R2 or `us-east-va` for OVH Object Storage |
| `NOURA_TRUSTED_PROXY_HEADER` | none | The header your reverse proxy sets to the client's IP |
| `NOURA_MAX_CONNECTIONS` | 1024 | How many connections stay open at once, realtime channels included; further ones wait |
| `NOURA_POLAR_ACCESS_TOKEN` | none | Sell plans through Polar with this organization access token |
| `NOURA_POLAR_WEBHOOK_SECRET` | none | The secret of Polar's webhook endpoint, `whsec_` and the rest |
| `NOURA_POLAR_API` | `https://api.polar.sh` | Polar's API, or `https://sandbox-api.polar.sh` for its sandbox |
| `NOURA_POLAR_PRODUCTS` | none | Which Polar product sells each plan, as `plan=product_id` pairs separated by commas |
| `NOURA_MERCHANT_NAME`, `NOURA_MERCHANT_ADDRESS`, `NOURA_MERCHANT_EMAIL`, `NOURA_MERCHANT_PHONE` | none | Who sells the plans: legal name, street address and email (required to sell plans), plus an optional phone number, which the account pages and the mail about plans show |
| `NOURA_TERMS_URL`, `NOURA_TERMS_URL_FR` | `https://noura.app/terms/`, `https://noura.app/fr/terms/` | The terms in English and in French, which that mail links to |
| `NOURA_SIGN_UPS_PER_DAY` | 5 with plans, else unlimited | New accounts a day from one client IP |
| `NOURA_BLOCKED_EMAIL_DOMAINS` | none | A file of email domains that may not sign up, one a line, on top of the built-in list |

Keep the process's file descriptor limit above `NOURA_MAX_CONNECTIONS`. Give a container at least 40 seconds to stop, so the 30-second wait ends before the runtime kills it. A server that gets killed leaves its lease behind for up to 90 seconds.

`NOURA_RETAINED_BYTES` bounds the history a device can catch up from without a new bootstrap. `NOURA_WORKSPACE_QUOTA_BYTES` counts live data, policy changes and epoch bundles, and history gives way to the quota while those fit. It applies whether or not your server sells plans, on top of each plan's storage.

The server keeps each busy workspace's verified policy chain in memory, up to `NOURA_POLICY_CACHE_BYTES` for all of them. A chain grows with the workspace's members, devices and policy changes: one with 50 members of 3 devices each and 1,000 changes takes about 300 MiB, and one with 20 members and 200 changes about 25 MiB. The server verifies a chain that doesn't fit again on each request, which took 0.4 seconds for that 50-member workspace, so raise the setting if your server holds workspaces that large.

### Choose who can sign up

Only addresses in `NOURA_ALLOWED_EMAILS` can create an account, and an empty list admits nobody. Set it to `*` to let anyone sign up. A `*` mixed into a list of addresses counts for nothing, so a slip in the list can't open your server. Sign-up and email sign-in also need a mail transport. A sign-in link works once, and the page it opens signs you in with a script. A mail scanner that only fetches the link leaves it working, but one that also runs the page's scripts can use it up.

### Know when sign-in mail fails

When the mail service can't be reached, or answers that it's busy, the server tries a sign-in email up to 3 more times within about 2 minutes. An email that still doesn't go out leaves this line in the day's file in the data directory's `logs` folder, with the reason and without the address:

```text
ERROR a sign-in email failed to send cause=the mail service's daily quota is used up
```

Watch for `a sign-in email failed to send`, because the person who asked for the link sees only that it hasn't come.

If `NOURA_ALLOWED_EMAILS` is `*`, a failure that would stop mail to anyone also makes the sign-in and sign-up pages say that email is down. The notice goes away when an email goes out, or 15 minutes after the last failure. With a list of addresses the pages never show it, since it could tell a visitor which addresses are on the list. On a server that sells plans, only each visitor's first requests of the day can bring up the notice, as many as `NOURA_SIGN_UPS_PER_DAY`. Later ones could tell which addresses have an account.

### Sell plans with Polar

Your server sells no plans by default. Every account then gets the limits you set with the variables above, which are unlimited unless you set them. To sell the plans of [§20 of the sync protocol](workspace-format/sync-v2.md#plans), connect a [Polar](https://polar.sh) organization. Polar acts as the merchant of record: it runs checkout, collects tax, sends invoices, processes refunds and hosts the customer portal.

1. In Polar, create one product for each plan you sell, with a recurring price.
2. Create an organization access token with the scopes `products:read`, `checkouts:write`, `customer_sessions:write`, `subscriptions:write` and `refunds:write`.
3. Add a webhook endpoint at `https://sync.example.com/billing/polar/webhook` in the Raw format, on API version 2026-10, for the events `order.paid`, `subscription.created`, `subscription.active`, `subscription.updated`, `subscription.canceled`, `subscription.uncanceled`, `subscription.past_due`, `subscription.revoked`, `subscription.paused` and `subscription.resumed`.
4. If your server already holds accounts, choose the plan they keep, as [Keep existing accounts off the free plan](#keep-existing-accounts-off-the-free-plan) describes.
5. Set the three `NOURA_POLAR_*` variables (plus optional `NOURA_POLAR_API`) and the three required `NOURA_MERCHANT_*` variables (`NOURA_MERCHANT_NAME`, `NOURA_MERCHANT_ADDRESS`, `NOURA_MERCHANT_EMAIL`, plus optional `NOURA_MERCHANT_PHONE`), and restart the server.

`NOURA_POLAR_PRODUCTS` maps your plan IDs to Polar's product IDs:

```sh
NOURA_POLAR_PRODUCTS=standard_year=your_product_id_here,standard_month=your_product_id_here
```

The plan IDs are `standard_year`, `standard_month`, `plus_year`, `plus_month`, `plus_100gb_year` and `plus_100gb_month`. You can leave out plans you don't sell. The server checks the mapping at start and refuses an unknown plan ID, or a token without its webhook secret.

Once billing is on, an account without a paid subscription gets the plan you grandfathered it with, or else the `free` plan, and the account page shows its plan, usage, **Upgrade** and **Manage billing**. A paying account also gets **Cancel plan**, **Refund last payment** within 14 days of a payment, and **Withdraw from contract here** for a customer in the EU or the UK within 14 days of subscribing. The server mails each subscriber a contract after the first payment, a confirmation of each cancellation and refund, and reminders before each renewal, as [§26](workspace-format/sync-v2.md#billing) lists. The account pages about plans, and the mail about plans, come in English and in French: the browser's language picks one, and a link at the bottom of the page switches. Link to `https://sync.example.com/account/upgrade?plan=plus_year` from your website: the page signs the visitor in first, then opens Polar's checkout. After a payment, Polar sends the buyer back to the account page, which waits up to 8 seconds for Polar's webhook. If the plan still isn't active, the page tells the buyer not to pay again. The server reads the secrets only from the environment and never logs them, nor the portal links it creates.

To change a plan's price, announce it at least 30 days ahead. The server mails each subscriber to the plan a notice with the old and new clauses, and a reminder in the last 30 days:

```sh
sync-server billing announce-price --plan plus_year --effective 2027-03-01 \
  --old-en "USD 96 a year" --new-en "USD 108 a year" \
  --old-fr "96 $ US par année" --new-fr "108 $ US par année"
```

The command only sends the notices, so change the price in Polar yourself.

With billing on, sign-up also refuses addresses at known disposable email domains, and counts new accounts per client IP and UTC day under `NOURA_SIGN_UPS_PER_DAY`. To block more domains, mount a file and point `NOURA_BLOCKED_EMAIL_DOMAINS` at it.

#### Keep existing accounts off the free plan

Accounts that signed up before you sold plans would get the `free` plan the moment you restart with billing on. That plan refuses pushes once an account stores more than 100 MB, and lets history shrink to fit. Before you turn billing on, give them a plan to keep:

```sh
sync-server billing grandfather --plan operator
```

The command gives every account the server holds now the plan you name, and records your decision:

- `operator` keeps the limits those accounts have now
- a plan ID, such as `plus_year`, gives them that plan's limits
- `free` records the decision and gives them nothing

A grandfathered account keeps its plan until a paid subscription replaces it, and returns to it when the subscription ends. Accounts that sign up later start on `free`. Run the command again to give the plan to accounts that have none yet; it leaves the others alone. `serve` refuses to start with billing configured on a server that holds accounts until you run it once.

### Set the trusted proxy header

Sign-in limits count per client IP. Behind a reverse proxy, every connection comes from the proxy, so set `NOURA_TRUSTED_PROXY_HEADER` to the header it sets, such as `x-real-ip`. With a list such as `x-forwarded-for`, the server reads the last address, which your proxy added.

Set it only when a proxy overwrites or appends to that header on every request. If clients can reach the server directly, they can name any address and escape the limit. With no setting, the server ignores all such headers and uses the connection's address. It counts an IPv6 client by its /64, and it stores a keyed hash of the address in its counters.

### Change the rate limits

The defaults let a new device download a workspace of 100,000 objects and 10 GB of attachments in about 20 minutes. Each variable takes a whole number:

| Variable | Default | Counts per device |
|---|---|---|
| `NOURA_RATE_PUSHES_PER_SECOND` | 10 | Pushes |
| `NOURA_RATE_PUSH_BYTES_PER_MINUTE` | 67108864 (64 MiB) | Push bodies |
| `NOURA_RATE_UPLOAD_BYTES_PER_MINUTE` | 536870912 (512 MiB) | Blob uploads |
| `NOURA_RATE_READ_BYTES_PER_MINUTE` | 134217728 (128 MiB) | Pulls, chain and checkpoint fetches, policy and keys |
| `NOURA_RATE_BOOTSTRAP_BYTES_PER_MINUTE` | 536870912 (512 MiB) | `live`, `manifest` and blob range reads |
| `NOURA_RATE_OTHER_REQUESTS_PER_MINUTE` | 600 | Other sync requests |
| `NOURA_RATE_SIGN_IN_PER_MINUTE` | 30, per client IP | Device grants, magic links, passkeys and reset codes |

Keep each byte budget above 1 MiB, the largest single request or response. A smaller push or upload budget refuses a full-size request in every window. A session with no card yet counts against its account. A request over a limit gets HTTP 429 with `rate_limited` and `retry_after_seconds`, and the desktop app waits and tries again. In PostgreSQL mode, all instances count against one allowance. With billing on, each account also has the daily transfer budget of its plan, which these variables don't change.

## The server secret

Account IDs derive from a 32-byte server secret, so losing it strands every account. The database holds a key check of the secret, and `serve`, `migrate`, `restore` and `mark-restored` refuse a missing or different secret.

- **SQLite**: the first `migrate` creates `server-secret` in the data directory. Don't delete or replace it.
- **PostgreSQL**: create the secret with `openssl rand -hex 32` and give every instance the same value through `NOURA_SERVER_SECRET` or a file that `NOURA_SERVER_SECRET_FILE` names. `migrate` refuses to run without it.

Keep the secret with each backup. `backup` writes it beside the SQLite copy, and on PostgreSQL you store it yourself. A restore under another secret would change every account ID. If you lose the secret, you can only start over with a fresh `migrate`, and people then turn their folders on again as new workspaces under new accounts.

## Run PostgreSQL

Point `NOURA_DATABASE_URL` at a database and run `migrate` once with the secret, then start as many `serve` instances as you need. Each instance keeps only its log files in its data directory, and all instances need one shared blob store, so use S3. Add `sslmode=require` to the URL for a hosted database.

Three PostgreSQL settings protect what your server knows and what it can recover:

- **Keep `track_commit_timestamp` off.** It would date every record, and `serve` refuses to start with it on.
- **Keep WAL retention short and archive no WAL** if the database shouldn't date pushes. The write-ahead log and its archives hold commit times.
- **Use synchronous replication** for a failover target. An asynchronous standby can lose commits that devices already saw, and you then must run `mark-restored`.

## Store blobs in S3

By default blob segments live under `blobs` in the data directory. Set `NOURA_S3_BUCKET` to use a bucket, with `NOURA_S3_ENDPOINT` for an S3-compatible service. The standard AWS variables give the credentials and region: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `AWS_REGION` (default `us-east-1`); `AWS_SESSION_TOKEN` works too.

With an endpoint, the server addresses the bucket path-style by default, as `https://<endpoint>/<bucket>`, which Cloudflare R2 accepts. Set `NOURA_S3_VIRTUAL_HOSTED=true` for services that require virtual-hosted bucket URLs, as `https://<bucket>.<endpoint host>`. OVH Object Storage is one: for its US East (Vint Hill) region, set `NOURA_S3_ENDPOINT=https://s3.us-east-va.io.cloud.ovh.us`, `NOURA_S3_VIRTUAL_HOSTED=true` and `AWS_REGION=us-east-va`, and the server reaches the bucket at `https://<bucket>.s3.us-east-va.io.cloud.ovh.us`.

To move an existing store, stop `serve`, then run the migration with the same S3 variables set, including `NOURA_S3_VIRTUAL_HOSTED` and the `AWS_*` credentials:

```sh
NOURA_S3_BUCKET=your_bucket_name_here sync-server blobs migrate-to-s3 --data /var/lib/noura
```

It checks each segment's hash before it deletes the local copy. Run it again after an interruption, and set `NOURA_S3_BUCKET` when you start `serve`.

## Back up and restore

Back up the database, the secret and the blob store together. On SQLite, `backup` copies the database while `serve` runs:

```sh
sync-server backup --to /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

The copy carries a stamp, and `serve` refuses a stamped database, so you can't start it by accident. On PostgreSQL, use `pg_dump` or `pg_basebackup`, and store the secret with each backup.

### Restore SQLite

Stop `serve`, then run `restore` with the old data directory or a fresh one. It finds the secret beside the backup unless you pass `--secret FILE`:

```sh
sync-server restore --from /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

`serve` may start as soon as the command prints the new restore generation, while the blob store check finishes.

If the old database is too damaged to read, `restore` can't see a lease in it, so make sure `serve` has stopped. The command keeps the damaged file beside the new database as `sync.sqlite3.damaged-` plus the time, and prints the name. Delete it once you no longer need it.

### Restore PostgreSQL or fail over

Restore the database with its own tools, or promote the standby, then run `mark-restored` before `serve`:

```sh
sync-server mark-restored --data /var/lib/noura --database-url "$NOURA_DATABASE_URL"
```

Run `mark-restored` after any restore or failover that can lose commits, and after you copy a SQLite file back by hand. Clients stop syncing with a database you put back without it, and stay stopped until it runs. Both commands refuse to run while an instance holds a lease on the database. A crashed instance's lease ends on its own.

### What a restore does to the blob store

The restore checks the blob store against the database. Objects the database doesn't know move under the `quarantine` prefix, and the server deletes them after 7 days. An object the database comes to know again moves back. Blobs the database lists but the store lacks wait for devices to upload them again.

### What a restore does to people

Files stay on devices, and devices write lost content again as new operations. Each person's device compares what it accepted with what the server holds:

- **Lost content**: the device writes it again from its files, and the app lists what it wrote. A change that no surviving device applied is gone.
- **Lost account link**: that account's devices stop until its person resets their devices. Other members stop syncing workspaces shared with that account until an owner or admin accepts the reset.
- **Lost policy change, epoch record or envelope**: the workspace stops on devices that relied on it, until an owner sets the workspace up again.

Tell your users after a restore that lost signed state, and point them at Reset devices and Set up sync again. Their sessions from after the backup are gone too, so they sign in again.

## Check that the server is healthy

Run `sync-server healthcheck --listen 127.0.0.1:8080`. It asks `GET /v2/ready`, which takes a real write through the store, so it fails when the server can't commit anything, and it answers 200 at most one write every 2 seconds. It takes no session and has no rate limit, so an HTTP health check can use that path. `GET /v2/limits` answers from memory and shows only that the process is up.

`GET /version` returns the server's version, and the commit its image was built from when CI built it. Anyone can read it without signing in.

The server exits with an error in two cases that only a restart cures: its database moved to another restore generation, or its SQLite writer stopped. Run it under something that restarts it.

The server writes daily log files to `logs` in the data directory and keeps them for 14 days. They hold route templates, request IDs and status codes. Each file stops taking request lines at 64 MiB and goes on with warnings and errors up to 128 MiB.
