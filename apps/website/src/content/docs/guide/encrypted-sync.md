---
title: Encrypted Sync
navLabel: Encrypted Sync
description: Enable end-to-end encrypted sync, compare hosted plans, link additional devices, export recovery kits, and manage sync state safely.
tab: guide
group: Sync & Sharing
order: 12
contentType: How-to
---

Local Noura workspaces require no account and never touch a server. When you want to keep folders synchronized across devices or collaborate with others, turn on end-to-end encrypted sync using Noura’s hosted service or your own self-hosted server. Your devices encrypt every file before upload, and decryption keys never leave member devices.

## Hosted sync plans

Use Noura locally forever with no limits on local workspace count or file size. Hosted sync plans add encrypted storage and collaboration across unlimited devices per account:

| Plan | Price (yearly / monthly) | Synced workspaces | Storage | Max file size | Members per workspace |
| --- | --- | --- | --- | --- | --- |
| **Free** | $0 | 1 | 100 MB | 5 MB | 4 |
| **Standard** | $4/mo ($48/yr) or $5/mo | 1 | 1 GB | 5 MB | 20 |
| **Plus** | $8/mo ($96/yr) or $10/mo | 10 | 10 GB | 200 MB | 20 |
| **Plus (100 GB)** | $16/mo ($192/yr) or $20/mo | 10 | 100 GB | 200 MB | 20 |

When you self-host the MIT-licensed sync server, no hosted subscription limits apply.

> [!NOTE] Local SQLite search indexes (`index.sqlite`) and `.noura/undo` folders never sync. Every computer builds its own search index directly from the synced files on disk.

## Sign in and connect a workspace

Setting up encrypted sync connects your computer to a sync server and approves each additional device by comparing a verification code.

1. Open **Settings > Account**.
2. If you host your own sync server, click **Use another server** and enter its `https://` address (`http://` is allowed only on the same computer). Otherwise Noura uses `https://sync.noura.app`.
3. Click **Continue in your browser**. Sign in or create an account there, and check that the code matches the one in Noura.
4. Open **Settings > Sync** inside your workspace and click **Turn on sync**.

To bring a synced workspace onto a second computer, sign in on the new device, compare the verification code shown in **Settings > Account** on both screens, click **Codes match**, and approve the request from your existing device. Under **Your workspaces**, click **Download** beside the workspace and select an empty folder.

## Export and store a recovery kit

If you lose every signed-in device, your recovery kit is the only way to restore access to your encrypted workspaces without resetting your device list.

1. Open **Settings > Account** and scroll to **Recovery kit**.
2. Click **Export recovery kit** and choose a folder. Noura writes `Noura recovery kit.noura-kit`.
3. Write down the secret displayed on screen right away. Noura shows it only once.
4. Click **I wrote it down**.

Store the `.noura-kit` file and its secret separately and securely. Whenever you add or remove devices, **Settings > Account** prompts you to export an updated kit so your backup stays current.

To recover on a fresh computer, open **Settings > Account** while signed out, click **Recover with a kit**, choose the kit file, type its secret, and click **Recover**. Noura shows changes made since the kit was exported and lets you choose which existing devices to keep before confirming **Recover this account**.

If you lose both every device and your recovery kit, click **Reset devices** and enter the emailed reset code (valid for 10 minutes). In shared workspaces, another owner or admin must verify your new device code over a trusted channel before your account rejoins that workspace.

## Pause sync, remove a device, or delete the synced copy

Manage sync state without risking your local files:

- **Pause sync / Resume sync**: temporarily halt uploads and downloads in **Settings > Sync**.
- **Remove a device**: in **Settings > Account > Devices**, click **Remove** (or **Revoke** for a recovery device). Noura rotates keys for future changes, and warns if a workspace hits its 512-device limit.
- **Turn off sync / Leave workspace**: stops syncing on this device while keeping every file on disk.
- **Delete synced copy**: available to owners in **Settings > Sync**. Deletes ciphertext from the server and stops syncing everywhere while leaving local files untouched.

If you exceed your plan’s workspace limit after a downgrade or failed payment, extra workspaces become read-only until you click **Keep synced** or update billing in **Manage billing**.

## Next steps

Invite collaborators, troubleshoot sync prompts, or run your own sync server.

- Manage member roles, restricted subfolders, and note links in [Sharing and Permissions](/docs/guide/sharing-and-permissions/).
- Resolve conflicts, held versions, and restore notices in [Troubleshooting](/docs/reference/troubleshooting/).
- Deploy your own sync server with [Self-Hosting Overview](/docs/self-hosting/overview/) and [Server Configuration](/docs/self-hosting/configuration/).
