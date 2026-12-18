---
title: Encrypted Sync and Sharing
navLabel: Encrypted sync
description: Enable end-to-end encrypted sync, compare hosted plan limits, invite up to 20 members, share read-only note links, and manage recovery kits.
tab: guide
group: Sync & Recovery
order: 7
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
2. Leave **Server address** set to `https://sync.noura.app` for hosted sync, or enter your self-hosted `https://` address (`http://` is allowed only on the same computer).
3. Click **Sign in with your browser**, verify that the displayed code matches your browser, and finish authenticating.
4. Open **Settings > Sync** inside your workspace and click **Turn on sync**.

To bring a synced workspace onto a second computer, sign in on the new device, compare the verification code shown in **Settings > Account** on both screens, click **Codes match**, and approve the request from your existing device. Under **Your workspaces**, click **Download** beside the workspace and select an empty folder.

## Export and store a recovery kit

If you lose every signed-in device, your recovery kit is the only way to restore access to your encrypted workspaces without resetting your device list.

1. Open **Settings > Account** and scroll to **Recovery kit**.
2. Click **Export recovery kit** and choose a folder. Noura writes `Noura recovery kit.noura-kit`.
3. Write down the secret displayed on screen right away. Noura shows it only once.
4. Click **I wrote it down**.

Store the `.noura-kit` file and its secret separately and securely. Whenever you add or remove devices, **Settings > Account** prompts you to export an updated kit so your backup stays current.

To recover on a fresh computer, open **Settings > Account** while signed out, fill in **Kit file path** and **Kit secret**, and click **Recover**. Noura shows changes made since the kit was exported and lets you choose which existing devices to keep before confirming **Recover this account**.

If you lose both every device and your recovery kit, click **Reset devices** and enter the emailed reset code (valid for 10 minutes). In shared workspaces, another owner or admin must verify your new device code over a trusted channel before your account rejoins that workspace.

## Invite members and manage roles

Workspace owners and admins can invite collaborators up to the plan’s member limit (4 on Free, 20 on Standard and Plus).

| Role | What they can do |
| --- | --- |
| **Owner** | Full control, transfer ownership, delete synced copy, manage members, invitations, and restricted folders |
| **Admin** | Invite and remove lower roles, manage members and restricted folders, accept device resets |
| **Editor** | Read and edit workspace files and create share links |
| **Viewer** | Read synced workspace files |

To invite someone:

1. Open **Settings > Sync** and scroll to **People**.
2. Enter **Your name** (shown to the invitee) and click **Invite an admin**, **Invite an editor**, or **Invite a viewer**.
3. Copy the invitation link and send it over a channel you trust. Links expire in 7 days.
4. When your collaborator accepts in **Settings > Account > Join a workspace**, a pending request appears under **New members** on the device that sent the invite.
5. Compare the verification code over a trusted channel (such as a phone call or in person) and click **Codes match**.

To remove a collaborator, click **Remove** next to their name. Noura rotates the workspace key so the removed account can’t decrypt future edits, though they keep copies already stored on their devices.

### Restrict access to a subfolder

Owners and admins can limit sensitive subfolders to selected members under **Settings > Sync > People > Restricted folders**.

1. Type the workspace-relative folder path into **Folder to restrict** and click **Restrict**.
2. Grant specific members **Can view** or **Can edit**.

Removing access rotates that subfolder’s encryption key so future edits stay unreadable to the removed member.

## Share a read-only note link

You can publish a snapshot of a single note without requiring the reader to create an account.

1. Open the note and open the share dialog.
2. Adjust the expiry slider from 1 day to 30 days.
3. Click **Copy link**.

Anyone with the link can read that note’s text as it stood when you created or updated the link; images aren’t shared. Use **Update** next to an existing link to push newer edits, or **Revoke** to cut off access immediately. **All links in this workspace** lets you audit and revoke active links created on any device.

## Pause sync, remove a device, or delete the synced copy

Manage sync state without risking your local files:

- **Pause sync / Resume sync**: Temporarily halt uploads and downloads in **Settings > Sync**.
- **Remove a device**: In **Settings > Account > Devices**, click **Remove** (or **Revoke** for a recovery device). Noura rotates keys for future changes, and warns if a workspace hits its 512-device limit.
- **Turn off sync / Leave workspace**: Stops syncing on this device while keeping every file on disk.
- **Delete synced copy**: Available to owners in **Settings > Sync**. Deletes ciphertext from the server and stops syncing everywhere while leaving local files untouched.

If you drop below your plan’s workspace limit after a downgrade or failed payment, over-plan workspaces become read-only until you click **Keep synced** or update billing in **Manage billing**.

## Next steps

Troubleshoot sync issues, host your own server, or inspect the underlying sync records below.

- Resolve conflicts, held versions, and restore notices in [Troubleshooting](/docs/guide/troubleshooting/).
- Deploy your own sync server with [Self-Hosting Overview](/docs/self-hosting/overview/) and [Sync Server Configuration](/docs/self-hosting/configuration/).
- Learn how Noura tracks file formats and sync records in [Workspace Format](/docs/developers/workspace-format/).
