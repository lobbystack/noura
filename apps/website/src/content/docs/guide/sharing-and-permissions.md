---
title: Sharing and Permissions
navLabel: Sharing & Permissions
description: Invite workspace members, assign Owner, Admin, Editor, and Viewer roles, restrict access to subfolders, and publish expiring read-only note links.
tab: guide
group: Sync & Sharing
order: 13
contentType: How-to
---

Once end-to-end encrypted sync is enabled for a workspace (see [Encrypted Sync](/docs/guide/encrypted-sync/)), owners and admins can invite collaborators, restrict sensitive subfolders with separate encryption keys, and publish expiring read-only note links. Hosted plans allow up to 4 members per workspace on Free and up to 20 members on Standard and Plus; self-hosting removes those plan ceilings.

## Member roles

Assign each collaborator the narrowest role they need.

| Role | What they can do |
| --- | --- |
| **Owner** | Full control, transfer ownership, delete synced copy, manage members, invitations, and restricted folders |
| **Admin** | Invite and remove lower roles, manage members and restricted folders, accept device resets |
| **Editor** | Read and edit workspace files and create share links |
| **Viewer** | Read synced workspace files |

## Invite a workspace member

Invitations pair accounts cryptographically over a verification code so the sync server can’t sneak in an attacker’s device.

1. Open **Settings > Sync** and scroll to **People**.
2. Enter **Your name** (shown to the invitee) and click **Invite an admin**, **Invite an editor**, or **Invite a viewer**.
3. Copy the invitation link and send it over a channel you trust. Links expire in 7 days.
4. When your collaborator accepts in **Settings > Account > Join a workspace**, a pending request appears under **New members** on the device that sent the invite.
5. Compare the verification code over a trusted channel (such as a phone call or in person) and click **Codes match**.

When a collaborator loses all devices and runs **Reset devices**, an owner or admin must verify their new device code over a trusted channel before their account rejoins any shared workspace.

## Remove a member or revoke access

To remove a collaborator, open **Settings > Sync > People** and click **Remove** next to their name. Noura rotates the workspace key so the removed account can’t decrypt future edits. Copies that were already downloaded to their devices remain on those machines.

To revoke a single device or recovery kit instead of an entire account, use **Settings > Account > Devices** (see [Encrypted Sync](/docs/guide/encrypted-sync/)).

## Restrict access to a subfolder

Owners and admins can limit sensitive subfolders to selected members under **Settings > Sync > People > Restricted folders**.

1. Type the workspace-relative folder path into **Folder to restrict** and click **Restrict**.
2. Grant specific members **Can view** or **Can edit**.

Noura writes a `.noura-domain` marker file inside the restricted folder and encrypts its contents under a separate key. Removing a member from a restricted folder rotates that subfolder’s key so future edits stay unreadable to them. If a rename moves a text note outside a restricted folder and breaks a merge, Noura holds the version and prompts **Keep the last good version** under **Settings > Sync**.

## Share an expiring read-only note link

Editors, admins, and owners can publish a read-only snapshot of a single note without requiring the reader to create an account.

1. Open the note and open the share dialog.
2. Adjust the expiry slider from 1 day to 30 days.
3. Click **Copy link**.

Anyone with the link can read that note’s text as it stood when you created or last updated the link. Images aren’t included in share snapshots.

- Click **Update** beside an existing link to push newer edits to the same address.
- Click **Revoke** to cut off access immediately.
- Open **All links in this workspace** to audit and revoke active links created on any device.

> [!NOTE] Share-link and invitation web pages are served by the sync server (`account-web`). Review the browser-served share page limitation in [Architecture and Security](/docs/reference/architecture-and-security/) if you handle high-sensitivity material.

## Next steps

Configure sync accounts, self-host the sync service, or review cryptographic controls.

- Connect devices and export recovery kits in [Encrypted Sync](/docs/guide/encrypted-sync/).
- Remove hosted plan limits by deploying your own instance in [Self-Hosting Overview](/docs/self-hosting/overview/).
- Review sync protocol primitives and known limits in [Workspace Format](/docs/reference/workspace-format/) and [Architecture and Security](/docs/reference/architecture-and-security/).
