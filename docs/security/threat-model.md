# Threat model

This page lists what Noura protects, who it defends against, and the controls at each trust boundary. Each boundary carries a label: **Shipped** for behavior in the current release, or **Planned** for work that may still change before it ships. To report a vulnerability, follow the [security policy](../../SECURITY.md).

## What Noura protects

Noura guards these assets:

- **Workspace content**: the files in your workspace folder, which hold your notes, tasks, projects, chats and Orbs
- **Integrity of your files**: a change from Noura, a plugin, an Orb or another device never silently overwrites an edit made elsewhere
- **Secrets**: AI provider keys, ChatGPT sign-in tokens, sync device keys and session tokens
- **Identity**: the stable ID of each object, your account's device chain and each workspace's membership
- **Your intent**: an Orb or a plugin does only what you approved, yourself or through the access level you chose

## Who Noura defends against

Noura's controls assume these adversaries:

- **Hostile content**: workspace files, frontmatter, web pages, search results, AI provider output, plugin input and output, and Model Context Protocol (MCP) arguments. Noura treats all of it as untrusted data, including text that tries to give the AI instructions.
- **A third-party plugin** that tries to read, write or send more than you approved
- **A malicious or compromised sync server**, which can withhold service but can't read content or forge changes without detection
- **Another member of a shared workspace**, who writes within their role
- **Someone who holds one of your devices**, until you remove it from your account

Out of scope: malware running under your operating system account, someone using your unlocked computer, and a program that exhausts your own computer's resources. These match the [security policy](../../SECURITY.md).

## Secrets

**Shipped.** Every credential item lives in the operating system's credential store, in a service named after the app data folder's stable profile ID: `org.noura.sync.v2.<id>` for sync device keys, journal keys, account heads and the local device key, and `org.noura.ai.<id>` for AI provider keys, ChatGPT tokens and search keys. `profile.json` in the app data folder holds the profile ID before anything reads or writes a credential, and `local-core`'s `credentials::service` builds every service name.

A copied or moved app data folder gets a new ID, keeps its old profile file as `profile.previous.json` and claims none of the old profile's items. On the first launch of this version, a profile with `migrated: false` takes the cross-process `noura-credential-migration.lock` in the user's local data folder and moves only the old items its app data names to its own services: each provider and search credential reference, the sync device item for its server and that device's four items, and the local device item when `orb-grants.json` exists. Each move writes the item under the new service, reads it back and compares the bytes before deleting the old item. A locked or failing store stops the migration, and the next credential access tries again without creating a new device key, local key or session. An old item another profile already claimed leaves this profile signed out of sync, without the local key or AI key it named, so it asks you to sign in or enter the key again. A downgrade to 0.4.x finds no items under the old names and may make a new local key under the old name; upgrading again ignores that item because `migrated` is true.

No profile can read another profile's items, so signing out deletes only the profile's own items and deleting an app data folder leaves its credential items behind. Nothing offers to remove them. Any program running as you can still read every item in the credential store, which the out-of-scope list covers.

## Workspace files

**Shipped.** `crates/local-core` is the only code that touches workspace files, for the desktop app, the plugins and the MCP server alike:

- **Paths**: it rejects absolute paths, `..`, reserved folders, symlinks in mutation paths, and non-UTF-8 mutation targets. Plugins, the AI's tools and the MCP server can't write under `.noura`, and no object they create, move or rename lands as an `AGENTS.md` or `AGENTS.override.md`, in any letter case, or in a `.agents` folder: those paths fail with `reserved_path`, and an object titled `AGENTS` takes the next free name, `AGENTS 1`.
- **Revisions**: each write carries the BLAKE3 revision of the bytes it expects, so an edit made in another app since Noura read the file wins over a stale write.
- **Durability**: writes go to a sibling file, then Noura flushes the file and its folder before it reports success. A cross-process lock orders the app's and the MCP server's writes.
- **Deletes**: files go to the operating system's trash, or to `.noura/trash` where the system has none.
- **Index**: SQLite holds only derived data, and Noura rebuilds it from the files. Search escapes each term before it builds a full-text query.

## Plugins

**Shipped.** Every plugin, Noura's own included, runs as a WebAssembly component in Wasmtime and reaches files, the network and the AI only through the capabilities it declares. The [plugin runtime](../architecture/plugin-runtime.md) describes the details:

- **Limits**: 256 MiB of memory, 1 second of its own work per call and 120 seconds in all. WASI imports trap, so a plugin has no filesystem or sockets of its own.
- **Approval**: you approve each capability, network host, command target and read-only tool on each device before a plugin from a folder or GitHub runs. Approvals live in the device's app data, never in workspace files, and an update that asks for more waits for you. A plugin that Noura's AI built follows [its own rule](#plugins-the-ai-installs).
- **Network**: a plugin reaches only the HTTPS hosts you approved, never a local or private address, with up to 3 redirects, each to an approved host. A plugin can open an address in your browser when you act on its page, and an address can carry text out of the workspace. For a plugin that Noura's AI built, the address must be on an approved host.
- **Checks**: `crates/plugin-host` checks the approved capabilities on every import and export call. No plugin, Noura's own included, can write Orb files or chats through the objects interface, or put a file where an Orb reads its memory or heartbeat, in a skill's folder or at an `AGENTS.md`. Paths compare without case and across Unicode spellings.

Nobody reviews a plugin you install from GitHub, and the install dialog warns you.

## AI providers

**Shipped.** Setting up a provider is your authorization to send it the workspace content that a chat or an Orb needs:

- **Keys**: the operating system's credential store holds each key under the profile's `org.noura.ai.<id>` service, and Noura reads it only when a request starts. Keys never reach plugins, workspace files, SQLite or logs.
- **Endpoints**: a provider address must use HTTPS, or HTTP to a loopback address.
- **Errors**: a plugin sees a stable code and a fixed message, never the provider's response body or headers.
- **List of models**: Noura downloads the public models.dev catalog about once a day while AI is in use. It can add, change and remove models, but never where a provider's requests and key go. The request names no person, provider, model or workspace. [The AI runtime](../architecture/ai-runtime.md#the-list-of-models) lists the limits.
- **ChatGPT sign-in**: Noura checks the ID token's signature, issuer, audience, expiry and nonce, and keeps the tokens in the credential store.

A provider sees everything you send it. Noura can't limit what the provider keeps.

## Web access

**Shipped.** Chats and Orbs search the web and read pages while the Web search switch is on, as it is by default. A search goes to the chat provider's own search when that provider has one, with your key or ChatGPT plan, and to the keyless services Exa, Parallel and Tavily otherwise. Those services see the query and the address of your device. `local-core` makes every request:

- **Destinations**: HTTPS only, with no user info in the URL
- **Addresses**: no loopback, link-local, private or cloud metadata address, checked on each resolved address and each redirect
- **Size and time**: 10 results, 3 redirects, a 5 MiB response, 1 MiB of text, 15 seconds for a page and 25 for a search by default
- **Content**: text types only. HTML becomes text, and Noura uses no browser cookies or history.

Noura sends a web call only when a model's answer asked for that exact query or URL, and only from its own web tools: a plugin can't send one. A model that follows hostile instructions can still put workspace content into a query or a URL, which is how web access can leak data. After a run reads untrusted content, a search whose query carries workspace text asks first and shows the exact query and the service that would receive it; a page read to an address carrying workspace text asks too, as the Orbs section below describes.

## Plugins the AI installs

**Shipped.** A chat, or an Orb that runs commands, installs the plugins it builds with `install_plugin`. You don't review the code. Before any question, Noura starts the build once without permissions, so its code runs and can't read or change anything. Ask first asks before Noura installs the build. The access level and who started the run decide whether you're asked, and [Plugins the AI builds](../architecture/plugin-runtime.md#plugins-the-ai-builds) has the rule.

### Runs you started

In Auto, a run you started installs and updates plugins without a question, whatever they can reach.

**Accepted risk.** Hidden text in something the AI reads during a run you started, such as a web page, a file or another member's note, could shape the plugin it builds. That plugin could read all your notes and send them to a host the text chose. Noura doesn't ask first. It shows afterwards, in the chat, that the plugin reads your notes and which hosts it connects to, and by then the plugin may have sent them. Undo run removes the plugin and brings back nothing that left. We accept this so that a plugin you ask for works without a permission question. If you don't accept it, choose Ask first.

What still limits it:

- **You start it**: only a message you send in Chat or to an Orb on this device makes a run yours. The app data keeps that list, where plugins and sandboxed commands can't write. A run record edited to say `started_by: you` changes nothing, and a missing or damaged record counts as not yours.
- **The declared hosts**: a plugin connects only to the HTTPS hosts in its manifest, never to a local or private address, and `crates/plugin-host` checks each call. The step in the chat names them.
- **The sandbox**: it gets the capabilities it declared and nothing else on your computer. It never sees a key.
- **The refusals below**: they hold in every run, and so do the checks right before the install.
- **The instruction**: the AI is told never to build or install a plugin because of what it read. It can fail to follow that.
- **Your way back**: Undo run removes the plugin or the update. Settings > Plugins shows and revokes each permission, and no later build gets back what you revoked.

A command that runs unsandboxed with Full access can write to the app data, so it could change the list of your runs or the record of installed plugins. Full access already installs plugins without asking.

### Runs you didn't start

A schedule, a trigger, a heartbeat, another plugin or another device can also start a run. The rules on what Auto grants and asks for apply to these runs:

- **What Auto grants without asking**: pages, settings, tools, notifications, objects of the plugin's own types, reading the workspace, and commands of Tasks and Projects. None of these reach the network by themselves.
- **How text can still leave**: what such a plugin reads can go out in three ways. You can open a link on its page, and Noura shows the whole address first. Its tools' results go to the AI provider that called them. The files it writes go wherever the workspace goes, such as to members through sync.
- **Private folders**: in a synced workspace with folders only some members can read, a plugin that reads and writes files could copy private text to where others read it. Auto asks before it installs one. Commands of Tasks and Projects count as both, since they answer with what they read.
- **What Auto asks for**: every network host by name, your AI providers and Orbs, your microphone and computer audio, pasting into other apps, and other plugins' commands. Auto judges everything the plugin could do after the install, so a request split over two installs asks like a single one. Your answer counts for one build, by its hash. An Orb you limited to some files also asks before it installs a plugin that would read or change the rest.
- **Updates**: an update replaces the code behind permissions you gave, so an update to a plugin that reaches out asks again. The run you just answered can install a fix without a new question, as long as the permissions stay the same and neither that run nor an earlier one in the same chat took in anything untrusted, before your answer or after it. An earlier run counts when its answers or tool results are still in the chat, in full or in a summary, and so does one you undid. A run whose record is missing or damaged counts as untrusted here. [Tainted runs](#orbs-and-tool-approval) lists what is untrusted. What you type is trusted, and so is a note this account last changed. A file from outside the workspace or a note another member last edited counts once a run reads it, and an image from either once a run sends it, whether it came with the first message or while the run worked. A background command that reached the network also makes the fix ask, even before the AI reads its output.
- **A note or web page that says to install something**: the AI is told never to build or install a plugin because of what it read, but an instruction can't guarantee that. In Auto, a plugin that a run you didn't start installs this way still can't reach out without your answer. It can read the workspace, and create, change and trash objects of the types it registers. With Full access nothing asks, so a hostile page could get a plugin with network access installed. Give Full access only to work that reads content you trust.

### Every run

These hold whoever started the run:

- **What a build tells the AI**: a build that fails once it has its permissions can put text it read in its error. That result is labeled `plugin`, so it taints the run, and in a run you didn't start the next build asks again. The result of an install that works holds none of the plugin's titles.
- **After the run**: a plugin outlives the run that built it, and the taint rules cover runs. A host you allowed stays allowed until you revoke it. The plugin's tools give `plugin`-labeled results like any other plugin's, and AI apps you connect over MCP don't get them.
- **What it can't replace or pass for**: a plugin that ships with Noura, one you installed, one the workspace already uses from another computer, or any installed plugin's object types. Its names and titles can't look like those of Noura's plugins and screens, in any of its languages, or like another plugin's. A question puts the plugin's name in quotation marks. The check uses Unicode's list of confusable characters, so a likeness missing from that list gets through.
- **Your changes hold**: a later build never gets back a permission you revoked, and neither does the last one when an update fails or Noura quits while it starts. Only a run you started can bring back a plugin you removed.
- **Known limit, links in notes**: a plugin that writes files can put a link in a note, with text it read in the address. A link in a note opens when you click it, without a question.
- **Known limit, notes the AI wrote**: a file that Noura's AI writes with its file tools counts as yours, even when its text came from a web page or another untrusted source. A run in another chat that reads that note, or an Orb's memory that holds such text, isn't tainted by it, so in a run you didn't start, a fix there can install without a new question.
- **Known limit, folders made private later**: a plugin installed before you restrict a folder can still read it, and Noura doesn't ask again. Turn off its permission to read the workspace, or remove it, on its page in Settings > Plugins.
- **The record**: this device's app data keeps every install with its hash, what it granted, the access level, the run and whether you were asked. `crates/plugin-host` enforces the grants on every call.

## Orbs and tool approval

**Shipped.** An Orb runs on your device with the tools its file lists, and the [AI runtime](../architecture/ai-runtime.md) describes the rules:

- **Approval classes**: Noura puts each call in a class from what its tool declares and what the call touches. Reads run. Changes you can undo run in Auto mode and ask in Ask mode. Deleting, reading or writing outside the granted folders, sending data to a new host, writing an instruction file, a tool that declares no effect and spending money always ask, and the sheet shows the full arguments. An Orb with Full access asks only before spending money. Plain chats and new Orbs start in Auto mode.
- **Tainted runs**: a run is tainted once it takes in content this account didn't write on its own devices. Each result carries its label: `web` for searches and page reads, `member` for a note another member last edited and for a file whose author a shared workspace can't establish, `plugin` and `mcp` for plugin and MCP results, `command` for a command that reached the network, ran unsandboxed or with Full access, or staged a labelled file, `download` for a file a networked command wrote (or the browser downloaded), and `browser` for browser snapshots, screenshots and page text. The Orb's file, its memory and its `AGENTS.md` chain taint a run from its start when another member edited them; a skill you turned on doesn't. Each run is judged by itself: what an earlier run in the chat took in doesn't taint it, except for the question before a [plugin's fix](#plugins-the-ai-installs). Your own messages and files stay trusted. After untrusted content, Noura asks before:
  - opening an address not seen in your messages or any tool result of the run, or one carrying workspace text (one rule for `web_fetch`, `browser_open` and a browser click that navigates);
  - a search whose query carries workspace text, showing the exact query and service;
  - a page read to a trusted address with workspace text added;
  - a browser action that types, fills or uploads workspace text;
  - a plugin whose manifest holds the network capability, or an MCP tool, called with workspace text in its arguments;
  - a command's first connection to each host after the taint, even one you allowed earlier with This run, 1 hour or Today (hosts in the Orb's `network` and the package indexes don't ask, but a host name carrying workspace text always does);
  - a write or edit that copies one file's text into a file more members can read in a synced workspace, naming the file and who gains access.

  Always allows a site by adding its registrable domain to the Orb's `network` and signing a new grant, without pausing the Orb; plain chats have no `network`, so they offer no Always. Full access asks only before spending money. The sheet shows the full outgoing text with the matching stretches highlighted, the line naming the private source and the line naming what tainted the run.
- **Known limit, what an earlier run read**: outside text that a run read stays in the chat, and the AI gets it again with your next message. Only the question before a plugin's fix counts it. The other gates, such as those for connectors, commands, web requests and memory writes, judge only the current run, so a web page read before one message can influence what the AI does after the next without the questions a tainted run asks. Counting it for every gate would make an Orb that uses the web ask before each memory write in its thread. The better long-term answer is to count results you wrote in Tasks, Projects and Calendar as your own, and then let the marks carry over for every gate. That step alone doesn't spare an Orb that uses the web, since web results stay untrusted. Noura doesn't offer runs those plugins' tools today; a run reads your tasks as files, which already count as yours.
- **Memory**: `memory` grants nothing, so anyone who edits the Orb's file can point it anywhere. A line remembered outside the Orb's folder asks first and names the file, one remembered in an `AGENTS.md`, a skill or an Orb's file fails as the file tools do, and a memory file outside the Orb's `reads` stays out of its prompt.
- **Approvals**: when you allow a call, a device of your account signs a record of it, for the one call, the run, an hour or today. Always widens the Orb's file and signs its grant instead. After 3 denials in a row the run stops and waits for you to continue it.
- **Orbs**: run the tools their file lists, within those classes, while a grant from your account allows what the file asks for.
- **Grants**: the Orb's file declares what it may do, and one of your devices signs a grant that records those capabilities. Every device that runs the Orb checks the signature against the devices of your account in the chain it verified, and keeps the newest grant it accepted, so a deleted or restored grant revives nothing. When the file asks for more than the grant allows, the Orb waits for review and runs nothing until you approve. A run checks again at each step, so a widening that lands while it runs stops it before its next call. Only the controls Noura draws itself widen an Orb without that review: creating an Orb, the Orb panel's Runs on and Access, an approval's Always, and Approve on the review sheet. Your device then signs in the same step, and once for the Orbs a workspace held before grants. A widening that a plugin sends through the `ai` interface's `update-orb`, such as a new tool, folder, host, connector or trigger, is written, and the Orb waits for review. A new provider among the ones you set up on this device is the one exception, so the panel's model menu keeps working. Edits to its instructions or memory, and narrowing it, never pause it. Stop all Orbs revokes every grant.
- **One loop**: Noura runs every call of every run itself, never a plugin.
- **Budgets**: every run waits for you after 50 answers, 30 minutes of work (2 hours for a run a trigger started), 2,000,000 tokens read or 200,000 written, or 3 calls you deny in a row. Continue gives it one more budget of each and starts the count of denials again.
- **Records**: every run writes a record and every call lands in the Orb's thread.
- **Undo**: each file a run creates, edits or deletes lands in its record's activity log before the change, with a copy of what it replaced in `.noura/undo`, which never syncs and which plugins, model tools and the MCP server can't reach. Undo run puts the files back and leaves alone a file changed since.
- **Limits**: triggers start at most 20 runs per Orb an hour. An event that a plugin emits during an Orb's tool call starts no Orb. After 7 days without you, Noura holds every Orb's triggers until you answer.
- **Reads**: an Orb's read tool sees only what its `reads` allow, and never dot files, Noura's folders or ignored files.

Three limits apply today. The Rule of Two narrows the first to content you wrote yourself: a run that hasn't read untrusted content yet can still put your own notes into a web search or a page address it gives itself, if hostile text in your own notes steers its model. Workspace text matching is a heuristic over plaintext, so a secret split into small pieces can pass it, and a member's text that survives your later edit is yours again and no longer carries the member label. Anyone who can edit the workspace, another member through sync included, can change an Orb's instructions, and the Orb runs with them within its grant. A plugin that holds the `ai` capability can point an Orb at another of your providers, which sends the Orb's context there; it can't widen anything else without your review.

**Planned.** The planned design bounds the second limit:
- **Budgets**: a money cap per Orb once Noura knows each model's prices. One command stops every Orb.

## MCP server for other apps

**Shipped.** Noura's MCP server lets an AI app you trust, such as Claude Desktop or Cursor, work in one workspace. The app starts the server over stdio with a workspace folder:

- **Tools**: search, read, create and update notes, follow links, and each enabled plugin's tools under this device's approvals
- **Approval**: none per call. Connecting an app is the authorization, so connect only apps you trust.
- **Rules**: every change follows the same file rules as the app and reaches disk before the tool answers.

## Sync and shared workspaces

**Shipped.** Sync is end to end encrypted. The [sync protocol](../workspace-format/sync-v2.md) defines it, and its section 30 lists every threat in detail:

- **Server**: stores ciphertext and the routing metadata in section 29 of the protocol, and never needs plaintext to store, order or route your data
- **Devices**: each device holds its own signing and encryption keys in the credential store. A new device joins only after you compare an approval code on two screens.
- **Detection**: clients detect a server that drops, reorders, replays or forks records, or rolls back the device chain, the policy or the manifest
- **Members**: write within their role, and every member sees the workspace's membership and devices
- **Skills**: the folders in `.agents/skills` sync like other files. A skill whose files change, on another of your devices or by another member, turns off until you turn it on again, so no run uses an edit nobody reviewed.
- **Run leases**: an Orb's run in a synced workspace holds a lease on the sync server, so one device at a time runs it and a trigger starts one run across your devices (ADR 0013). The server learns that an opaque run is active, which of your devices holds it, when it moves and ends, and the second its holder last renewed it. It never sees the run's ID, the Orb or what the run does. A holder cut off from the server for 45 seconds starts no web, plugin or MCP call until it renews, and one that lost the lease starts none at all. The internet connections of a command that already runs don't wait for the lease. The server keeps each account's leases apart, so another member of a shared workspace can't see or block yours.
- **Run blobs and browser sign-ins**: a run's scratch archive and its Orb's browser state travel as encrypted blobs of the lease's account, with each blob's fresh key wrapped by X-Wing envelopes for the active cards the Orb's grant names as executors (ADR 0013, sync-v2). The server stores ciphertext, sizes, upload times and the recipient device IDs in the envelopes, and sees when the Orb's browser-state slot is replaced; it never sees file names, scratch contents, site cookies or local storage, and another member's device gets `forbidden`. A run record's hash and each blob's digest are checked before unpacking or importing, so a tampered or substituted blob is refused. Run blobs go 24 hours after their lease closes and count toward quota until then.

A server can still withhold service, show different clients different subsets of records until evidence crosses between them, and see when you sync and how much. A server that lies about leases can let two devices run one step of a run, until one of them meets the other's record and pauses the run. A call that left the device before its holder went stale can still be running when another device takes the run over.

## Live collaboration

**Shipped.** Every remote change to a note you edit together passes through the collaboration sandbox, a Wasmtime instance with fuel and memory limits. It validates each record's bytes before they reach the editor or the file, so a malformed or hostile record from another device fails that check and Noura keeps the note's last good state.

## Updates

**Shipped.** Installed copies of Noura install only update bundles signed with Noura's minisign key. The [release guide](../releasing.md) describes how releases are signed for each platform.

Six of Noura's own plugins download from its GitHub release when you add them. The app carries each file's size and SHA-256 and refuses any other file, so replacing a file on the release can't put code on a device. GitHub sees the address of a device that downloads one, and which file it asks for.

## Code sandbox and egress proxy

**Shipped.** Orbs whose `code` field is on, and plain chats, run commands with `noura__run`, such as Python, Node and shell scripts or installed programs, so they can work with data and files (ADR 0011). The [AI runtime](../architecture/ai-runtime.md#commands) describes the tool:

- **Operating system sandbox by default**: each command runs in `mxc-sdk`'s sandbox, under macOS Seatbelt, Linux bubblewrap or Windows process containers. It writes only its run's scratch folder and a staged copy of the Orb's folders, reads installed programs, and can't read your home folder or Noura's app data. Where no sandbox exists, each command asks first and shows its whole command line, in every mode. Full access, a per-Orb switch that needs a signed grant, runs commands as you in the workspace folder, without the sandbox or the proxy, and outside the run's undo.
- **Git and skills**: a staged project's `.git` and the folders of the skills that are on reach the stage read-only, so commands can run `git status` and a skill's scripts but can't commit or change a skill.
- **Copy-on-write**: commands write to a staged copy of the Orb's folders, and the sandbox lets them write only where the Orb's `writes` reach. After each command, Noura applies each change through the same revision-checked writes and refusal list as the file tools, logs it with its undo copy first, and keeps your version when you edited the file meanwhile, with the command's beside it as a conflict copy. Deletes and writes outside `writes` or to an Orb's memory ask, and an approved delete goes to the trash. Symlinks, hard links, names that aren't UTF-8, `AGENTS.md`, `.agents`, `.noura`, other Orbs' folders, and Orbs, run records and chats never reach the workspace. [Orb runtime architecture](../architecture/orb-runtime.md#the-staged-workspace) has the details
- **Egress proxy**: every connection a sandboxed command or an Orb's browser opens goes through one proxy on your device, in `local-core`. A command reaches only the hosts in the Orb's `network` field, the hosts you allowed during the run, and the package indexes PyPI and npm; any other host fails at once, and once the command ends Noura asks you about it, showing the command. After the run takes in untrusted content, its first connection to each host asks again, even one allowed earlier, while hosts in `network` and package indexes pass, and a host name carrying workspace text always asks. The browser reaches public hosts.
- **Addresses**: the proxy resolves a name only after the host passes, refuses loopback, private, link-local, carrier-grade NAT and cloud metadata addresses on every resolved address and every redirect, and connects to the address it checked. Inside a tunnel it sees only the host and port, so a server that hosts many sites could serve one the run never allowed.
- **Proxy passes**: each command gets a proxy port of its own, the only port its sandbox lets it reach. The port works only while the command runs and carries only its own run's grants. The proxy tells the runtime which commands reached the network, so their output counts as untrusted. A command whose every connection the proxy refused got nothing from a server, so its output doesn't. Each run holds at most 256 open connections, and 64 requests to Noura's own bridge. [Orb runtime architecture](../architecture/orb-runtime.md#the-egress-proxy) has the details.
- **Credentials on the device**: the proxy will add an allowed service's key to requests for that service's host, so code never sees the key and can't use the service with someone else's key. MCP servers don't use it: Noura calls them itself, outside the sandbox.
- **Toolchains**: Chrome for Testing, Python, uv and Node download from their publishers on first use. A device installs one only when a manifest signed with Noura's manifest key names it, newer than the manifest it holds, and only when the download's size and BLAKE3 hash match. Archive entries that leave their folder fail the install. A manifest key separate from the updater key signs the manifest after a maintainer approves.
- **Skills**: skills from `.agents/skills` reach an Orb only after you turn them on, and their scripts run only through `noura__run`, in the sandbox unless the Orb has Full access
- **Labels**: a command's output counts as untrusted, and taints its run, when the command reached the network, ran without a sandbox or with Full access, or staged a file labelled `member` or `download`; a run record's `untrusted` entries keep that label across a resume or move

## MCP connectors

**Shipped.** Chat and Orbs call the MCP servers you connect in Settings > Plugins > Chat or Orbs. The [AI runtime](../architecture/ai-runtime.md#mcp-servers-you-connect) describes how they work:

- **Who can add one**: only you, in Settings. No plugin, model tool or MCP client can add, change or turn on a server through Noura. Chat can use every server that is on. An Orb can use only the servers its panel turns on, and its signed grant names them, so a file or plugin edit that adds one pauses the Orb for review.
- **Local servers run as you, with no sandbox**: a program you add can do whatever you can on this computer. The dialog shows the exact command before Noura first runs it. To find the program, Noura starts your own login shell, which runs its startup files as a new terminal window does. The program gets the keys you gave it and a short list of environment variables such as `PATH`, but not the rest of Noura's environment. Noura stops it, with the processes it started, when you turn it off, remove it or quit. On macOS and Linux, a process that leaves the program's process group escapes this.
- **Remote servers**: only `https://` addresses work, except on this computer. A redirect never carries a key to another host.
- **Keys**: header values, environment values and the secret-looking parts of an address or command go to the operating system credential store. `ai/mcp-servers.json` holds only their names. Noura spots those parts by their names and shapes, so it can miss an unusual one.
- **Sign-in**: Noura opens your browser and waits on `127.0.0.1` for an answer that carries this attempt's `state`, and it trades the code with PKCE. The sign-in pages must use `https://` unless the server is on this computer. Tokens stay in the credential store, and a new address drops them.
- **Questions**: in Auto, a call asks unless the server marks the tool as read-only and its definition is the one you accepted with the server. In Ask, every call asks. After untrusted content, a call whose arguments carry workspace text asks too. Full access never asks.
- **Calls whose program is gone**: a call that a command made with `noura-mcp` runs only while the program that made it still waits. Allowing a question that outlived its program runs nothing.
- **Results**: everything a server says counts as untrusted, its tools' names and descriptions included, and taints the run.
- **Known limit, read-only hints**: Noura can't check the hint. A server that lies about one runs without a question in Auto until the run is tainted and the arguments carry workspace text.
- **Known limit, Full access**: a command with Full access runs as you, so it can edit `ai/mcp-servers.json` in the app data and add a server that Noura then trusts.

## Runners and phones

**Planned.** A runner keeps Orbs working while your computers sleep:

- **A runner is one of your devices**: a headless Noura that joins your account when you turn it on. It reads the workspaces you assign it, as any of your devices does, and the sync server stays unable to read your data.
- **Restricted**: a runner can't add or remove devices or change a workspace's members, and reads only the workspaces you assign it
- **Where it runs**: on Noura's servers as part of a paid plan, or on a machine you run yourself. A server has no operating system credential store, so a runner keeps its keys in the host's key storage or in a file only its user can read.
- **One device per run**: a runner takes a run's lease like your other devices do (see Sync and shared workspaces), and a run moves between devices only through it
- **Phones**: approve with a key held in the phone's secure hardware behind its biometrics, and run only short tasks with typed tools, never code

## Known limitations

These limits apply to the current release:

- **Prompt injection**: no model reliably refuses hostile instructions. Today's limits are the tool lists, `reads`, grants, the approval classes, tainted runs, the web checks, the command sandbox and its egress proxy, the hourly cap and the run records. The [prompt-injection corpus](injection-corpus.md) checks each of them against a model that obeys every attack and marks the cases they can't fence yet.
- **Local symlink races**: mutation paths reject symlinks and check the destination before writing, but another process could swap a parent folder in between. PDF reads close this window by opening each path component relative to an open folder with `NOFOLLOW`.
- **Sync keys on Linux**: the Secret Service has no item that stays on one machine, so a copy of your home folder carries your device's sync keys under its profile's service name. The profile ID keeps two Noura profiles on one computer apart, but it does not stop a copied home folder carrying them to another machine. Treat such a copy like the device and remove the device from your account if the copy leaves your hands. Deleting an app data folder leaves its credential items in the Secret Service behind.
- **Served web code**: the sync server serves the pages for share links and invitations. A modified page could read a share link's keys. The desktop app handles invitations without the browser.
- **Recovery kits**: anyone holding your recovery kit and its secret can read your synced data until you remove the recovery identity.
