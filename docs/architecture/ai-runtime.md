# AI runtime architecture

AI chat and Orbs run in the desktop app's own process. The `Ai` service in `crates/app-core/src/ai.rs` runs each answer through one loop in `crates/app-core/src/ai/run/`, `crates/app-core/src/ai/orbs.rs` runs Orbs and their triggers, and `crates/local-core` sends the provider requests and holds the credentials. The AI plugin in `crates/plugins/ai` draws the chat through the `ai` interface and runs nothing itself, while Noura's own code draws the settings and the tool prompt.

```text
AI plugin (crates/plugins/ai)       chat page, through the noura:plugin `ai` interface
   │
app-core Ai service                 one run loop for plain chats and Orbs, tools,
   │                                web tools, tool approval, chat and run records,
   │                                completions, Orbs and their triggers
local-core                          provider stream (genai), keyring, web access
```

## Boundaries

The run loop, the provider requests, the credentials and every durable write stay in Rust on your device:

- **Run loop**: each run has a thread of its own, and each tool call runs on another, as [One loop](#one-loop) describes
- **Plugin access**: a plugin reaches the service only through the `ai` interface, which the `ai` capability gates, and sees only the runs it started. It sends a message and reads the run; it never answers a tool call or reaches the web itself
- **Provider transport**: `local-core` streams through `genai`. A provider endpoint must use HTTPS, or HTTP to a loopback address.
- **Credentials**: the operating system's credential store holds each provider key under the service `org.noura.ai.<profile ID>`, named from the app data folder's profile in `profile.json`. `ai/providers.json` in the app data keeps only a reference to it, and `local-core` reads the key only when a request starts. A copied settings file finds no key in another profile.

The AI settings have no section of their own in Settings. They sit on the page in Settings > Plugins of each plugin that declares the `ai` capability: Orbs, Chat and Transcription, each with the Web search switch. The `ai-providers` and `web-search` sections, which "Open AI settings" and Search settings use, open the page of Orbs while it's installed, on or off, or else Chat's, or else the page of the first installed plugin that uses the providers. Other AI apps stays a section of its own: it sets up Noura's MCP server for apps outside Noura, which needs no provider and works with Orbs and Chat off.

Noura loads the provider file when the session starts. If it can't read them, AI requests fail with `ai_settings_unreadable` until Noura restarts.

### Retired models

`RETIRED_MODELS` in `crates/local-core/src/ai/providers.rs` lists the models their providers stopped serving, each with its last day and a replacement, from each provider's deprecation page. When Noura loads the provider file after that day, a provider at its default address moves to the replacement, and Noura writes the file and logs the move. A provider at an address you set keeps its model, since that server decides what it serves. An Orb or the default Orb that names a retired model keeps it, and its next answer fails with `provider_model_not_found`, which tells you to pick another model.

`AI_KEY_PROVIDERS` in `crates/app-core/src/ai.rs` holds the model a new connection starts with. A test checks each one against a dated list of the pages that show its provider still serves it, and against `RETIRED_MODELS`.

### Continue with ChatGPT

OpenAI lets open-source apps on your computer use your ChatGPT plan through [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source). Its [quickstart](https://developers.openai.com/siwc/quickstart) names ChatGPT Plus and Pro as the plans it shares, and its consent page turns a free account away, so Settings says "Needs ChatGPT Plus or Pro." under the button. Continue with ChatGPT, in the OpenAI row of the AI settings, opens OpenAI's sign-in in your browser. The first sign-in registers Noura with `dynamic_agent_client` and the host ID Noura keeps in `ai/chatgpt.json`. Noura saves the client ID OpenAI issues as soon as the callback brings it, before the exchange, so every later sign-in reuses that client, even after a sign-in that failed.

The browser comes back to a listener on `127.0.0.1`, preferably port 1455, at `/auth/callback`. Noura reads each connection the browser opens on its own, so an idle one can't hold up the callback. A callback with another `state` gets the failure page and changes nothing.

`crates/local-core/src/ai/chatgpt.rs` exchanges the code with the issued client ID, PKCE and no secret, checks the ID token's RS256 signature against the keys the issuer publishes and its issuer, audience, expiry and nonce, and refuses a grant without `chatgpt.tokens.use.direct`. When OpenAI answers the exchange with `invalid_grant`, Noura follows [OpenAI's recovery](https://developers.openai.com/siwc/token-sharing-open-source/sign-in#3-handle-the-callback-and-exchange-the-code) once: it redirects the waiting browser to a fresh authorization with the issued client. A free account's first sign-in ended with that answer, and its second stopped at the consent page, so the messages for a refused code, a declined consent and a grant without the plan scope name Plus and Pro.

The browser's request stays open until Noura has kept the sign-in or given up. Then the browser shows one of three pages from `crates/local-core/src/ai/chatgpt_page.rs`: signed in, didn't finish, or canceled. The pages load nothing and never show the code, the state, a token or OpenAI's error, and the log keeps OpenAI's `error_description` with the request's secrets cut out. The tokens, the ID token and the account go to the credential store as one record under the ChatGPT provider's reference. `ai/chatgpt.json` keeps only the host ID, the issued client ID, the account's email and whether you saw the one-time notice.

Each request takes the access token from that record. An access token that expires within five minutes is refreshed first, under a lock per record, and the rotated refresh token replaces the old one. A request the API refuses with 401 refreshes once and tries again. A refresh OpenAI refuses fails the answer with `provider_signed_out`. Sign out revokes the refresh token through the issuer's `revocation_endpoint`, then removes the provider and its record; the registration stays.

Requests go to `https://api.openai.com/v1/responses` with `store: false` and `stream: true`. Noura's instructions go in `instructions`, the conversation in `input`, and the tools in a `noura` namespace, as [OpenAI's limits for this route](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) ask. The AI page shows Using ChatGPT plan with a Manage usage link while an Orb asks the ChatGPT provider.

## Authorization

Setting up a provider is your say-so (ADR 0006). A run writes your message and sends the request without a prompt, whatever workspace content it carries. Removing a provider cancels its running streams, and a later request to it fails with `provider_not_found`.

## Completions

`complete` in the `ai` interface sends one prompt to a provider and returns its answer, with no chat written and nothing kept. The request holds Noura's short completion instructions, the plugin's instructions and the prompt. It carries none of a run's sections, so a change to the agent's rules never changes a Transcription's Summary. With `json`, Noura asks for one JSON value and refuses an answer that doesn't parse with `invalid_json`. A completion gives up after two minutes with `provider_timed_out`.

## Instructions and context

Every request of a run, a plain chat's or an Orb's, starts with the same prompt in seven sections, in this order, each in its own tag (ADR 0010, `crates/app-core/src/ai/prompt.rs`). The layout follows the Pi coding agent's.

| Section | Holds |
|---|---|
| `<identity>` | "You are Noura" for a plain chat, or the Orb's name |
| `<tools>` | One line per tool the run may call: its name and the start of its description, up to the first comma or full stop, sorted by name |
| `<rules>` | Nine rules, each there for a case of the prompt-injection corpus or a safety case that its entry in `RULES` names |
| `<project_instructions path="…">` | The body of each `AGENTS.md` the run loaded, root first |
| `<skills>` | One line per skill turned on |
| `<orb>` | The Orb's instructions from its file's body, then its memory file up to 20,000 characters, each with its path |
| `<environment>` | Today's date in this device's time zone, the workspace's name and the model |

### AGENTS.md files

A run loads `AGENTS.md` files by Codex's rules (`crates/app-core/src/ai/agents_md.rs`, see [Codex provenance](../provenance/codex.md)):

1. The global file in Noura's app data folder.
2. The file at the workspace's top.
3. One file in each folder down to the folder the run works in.

At each level, `AGENTS.override.md` takes the place of `AGENTS.md`. An Orb's `reads` don't limit these files, since they hold instructions, not data.

A plain chat works in the folder of the note you had open when you sent your message, or at the top. An Orb works in the folder of the object its first `reads` link leads to, or at the top. The environment section names that folder.

The files go into the prompt root first, up to 32 KiB in all. Noura keeps the files nearest the root whole, cuts the first file that doesn't fit and ends it with a note, and leaves the rest out. It skips a missing or empty file. `local-core` refuses a symlink at any level, a path outside the workspace, a file that isn't UTF-8 and one over 1 MiB; Noura logs each refusal and skips the file.

Before the run's first answer, its chat gets a record of the files: a completed `noura__instructions` call and its result, `{"loaded":[{"path":…, "cut":true}],"dropped":[…]}`, with `global` for the file in app data. Requests leave the record out, and no run offers the tool. The AI plugin shows it as one closed row, "Read AGENTS.md, Clients/AGENTS.md", which opens on the files Noura cut or left out.

### Skills

Each folder in `.agents/skills` with a valid `SKILL.md` is a skill (`crates/app-core/src/ai/skills.rs`, [the workspace format](../workspace-format/v1.md#skills)). Settings > Orbs lists each one with its name, description, short hash and an on or off switch, and its name opens its `SKILL.md` in this computer's app for Markdown. A new skill starts off. The kernel keeps the switches in `.noura/settings/noura.yaml`, which syncs with the workspace and which no plugin, model tool or MCP client can write. Sync carries the skills' folders too, as `skill_file` records that Noura 0.4.8 and earlier leave alone ([sync protocol](../workspace-format/sync-v2.md#payload)), so a skill reaches every device and runner of the workspace with the same hash.

When a run starts, each valid skill that is on adds one line to the skills section, in name order, after Codex's catalog wording: `- <name>: <description> (file: .agents/skills/<name>/SKILL.md)`. The model reads a skill's files with `noura__read`, which reads any text file of a skill that is on, whatever an Orb's `reads` say, while the listing and search tools still skip dot folders. Editing a skill never pauses an Orb. The edit turns the skill off and the list marks it Changed until someone turns it on again, so runs never use an edit nobody reviewed, whether it came from this device, another of yours or another member. A skill's scripts run as commands, as [Commands](#commands) describes.

### Sections and caching

The first five sections go in one system message and the last two in a second. With every tool of the plugins that ship with Noura on, identity, tools and rules come to about 500 tokens. The newest context summary follows as a message of yours that starts with Codex's summary prefix, then the conversation. When a request carries tool results that hold an image, the images follow those results in a user message of their own; a model that doesn't take images, by the list in `crates/app-core/src/ai/models.rs`, gets a short note in their place.

### Files in your messages

A message of yours is plain Markdown, and its links name files: `[[Garden]]` mentions one and `![[photo.jpg]]` attaches one. The chat's file keeps only what you wrote. When Noura builds a request, `crates/app-core/src/ai/mentions.rs` finds each link outside code and adds what the model needs to that message:

- An attached PNG, JPEG, GIF or WebP goes with the message as an image, up to 20 per message. A model that doesn't take images gets a line that names it instead.
- Every other linked file adds its path, never its contents, to one line after your text: `[Files the person mentioned in this message: Notes/Garden.md, Papers/soil.pdf]`. The model opens a file with `noura__read`, so the read follows the run's rules and shows in its record.

A file counts only when `noura__read` would open it without asking: inside the workspace, off symlinks, not ignored, and inside an Orb's `reads`. Other links add nothing, and neither do links in the message a trigger writes, which quotes a note. An attached image that another member last edited, that a run downloaded or that came from outside the workspace taints the run before the request leaves, as reading it does. Noura keeps each image for the rest of the run, so the run's requests repeat the same bytes. A summary that [compaction](#compaction) writes covers your messages' text alone.

One request carries at most 20 MB of images in base64, the newest ones first, with a note in the place of each older one.

### Files you attach

`crates/app-core/src/ai/attachments.rs` holds the files attached to a message you haven't sent, in memory: a path, or the bytes you pasted. Sending copies each outside file to the chat's `files` folder ([v1.md](../workspace-format/v1.md#attached-files)) through `WorkspaceEngine::attach_chat_file`, then writes the message with its links. A message that doesn't go out takes its copies back and keeps the files attached. A crash between the two leaves copies that no message links, which your next try reuses in a chat that exists already.

Only runs in the chat that holds an attached file may read it. `RunReads` allows it there however narrow an Orb's `reads` are, and refuses it everywhere else, however wide they are, without asking you. A sandboxed command never sees one, because its stage leaves chats out. Its content came from outside the workspace, so reading it taints the run as a download does, and so does an attached image that goes with a message.

The interface asks `App` for the rest, in `crates/app-core/src/app/attachments.rs`: `chat_mentions` ranks files for `@` with the search that `[[` uses, and `message_files` and `chat_file_preview` give it what a sent message's files need to draw.

### Large images

`crates/app-core/src/ai/images.rs` prepares each image for a request, in memory, and never changes the file. An image goes as it is when it's upright, at most 3.75 MB and at most 2,000 pixels on its long side. Otherwise Noura turns it upright by its EXIF orientation and scales it down. A photo becomes a JPEG, and a drawing or anything see-through stays PNG while that fits. A GIF that must shrink becomes its first frame. Noura refuses a file over 50 MB, and one whose header claims over 120 megapixels before it decodes any.

Noura reads the `AGENTS.md` files, the skills, the Orb's instructions and its memory once, at the run's first request, and keeps them for the rest of the run. A line the Orb remembers shows in its next run, not in the rest of the run that remembered it.

The first system message stays the same byte for byte within a run, and across runs until the tools, the `AGENTS.md` files or the skills change. A request to a provider that takes a cache mark, such as Anthropic, carries one, on that message; OpenAI and Gemini cache a stable prefix without one. When a chat grows past the model's context window, Noura writes a summary message and sends that in place of the older messages, as [Compaction](#compaction) describes.

Plugins add tools, not instructions. A plugin with the `tools` capability offers tools with JSON Schema inputs, named `<plugin>__<tool>`. No request carries their schemas. A run finds and calls them on demand, as it does the tools of [MCP servers](#mcp-servers-you-connect): through `noura-mcp` in `bash`, or through `mcp_search` and `mcp_call` in a run without `bash`. They are one built-in source there, with the ID `plugins`, and `crates/app-core/src/ai/plugin_tools.rs` holds it. When a run may use any, one line of its prompt names their plugins.

A plain chat may use every plugin tool, read again at each call, so a plugin that the chat installed works at once. An Orb may use the ones its file names, and `*` stands only for Noura's own tools. Through either way in, Noura treats the call as the plugin's tool: its effect class, its approval and words, its hosts, its `plugin` label and its undo. A command that only calls one plugin tool asks nothing of its own, so you answer one question. The tools a plugin names in its request don't reach the model. Turning a plugin off interrupts the runs it started, with the code `plugin-disabled`; in any other run, its tools are no longer offered.

## One loop

Every answer, in a plain chat or an Orb's thread, is a run, and one loop drives them all (ADR 0010). `run/machine.rs` holds the loop as a pure function, `advance(state, event) -> (state, effects)`, with no IO, clock or thread. `run/driver.rs` carries out each effect on the run's thread and feeds back the event it led to:

- **Request**: ask the model, then write the answer, each tool call it asked for and the run record's `step`
- **Run tool**: run one call and write its result
- **Ask approval**: wait for your answer on the approval sheet, or for an approval another device signed
- **Settle**: write a call's result without running it, such as `{"denied":true}`
- **Cancel** and **End**: stop the stream, and write how the run ended to its record

The driver tells the machine the time before each event, and the tokens each request used after it, so the machine can check the run's [budgets](#budgets).

Each effect's bytes reach disk before the next effect starts, so the files alone tell where a run stands. Each call carries the idempotency key `BLAKE3(run ID, step, call ID)`, as the workspace format's [run records](../workspace-format/v1.md#run-records) define it.

Calls that only read run side by side, up to 4 at a time: the note tools, the web tools and read-only plugin tools. A call that may change something waits for the calls before it and holds back the calls after it, so changes happen in the model's order.

A run started by a trigger takes its ID from the trigger key, so two devices that fire the same key write the same run record. A run record names the device that ran it in `executor` while the workspace syncs.

The machine also stops a run at a step boundary without ending it, once the calls in flight finish, when another device takes the run's [lease](#run-leases). The device that takes it up builds its state from the chat and the record.

## Budgets

Every run, a plain chat's too, has one budget of each kind when it starts (ADR 0010):

| Budget | One budget | Checked |
|---|---|---|
| Answers (`rounds`) | 50 | Before each request |
| Time (`time`) | 30 minutes, 2 hours for a run a trigger started | Before each request and each call |
| Tokens (`tokens`) | 2,000,000 read and 200,000 written, summaries included | Before each request |
| Money (`money`) | None until Noura knows the model's prices | Before each request |
| Denials (`denials`) | 3 calls you deny in a row | At your third denial |

`run/machine.rs` checks them before it returns an effect. Answers, tokens and money are what a request spends, so the calls an answer already asked for still run, and the run stops before its next request. Time stops it before any call starts, and each call that hasn't started gets a `run_limit` result that tells the model it didn't run. Your third denial in a row stops it at once, and the calls left get `{"denied":true}`.

Time counts only while the run works: the minutes a question waits for you don't count. A call you allow, or one that runs, ends a run of denials.

A run that reaches a budget ends `waiting`, with nothing failed. Its record says which budget it reached in `limit`, and what it spent so far, as [run records](../workspace-format/v1.md#run-records) describe. The `ai` interface has no waiting status, so the run reads there as `interrupted`, with the failure code `run_limit_<budget>` and what ran out as its message, such as "Took 50 steps". The AI plugin shows that line and Continue.

Continue adds one budget of each kind to the run's record, marks it running, and takes the same run up from its files, after a quit too. The AI plugin's Continue calls `resume`: when the chat holds a waiting run, `resume` continues it, in a plain chat or an Orb's thread, instead of starting a new run. `App::ai_waiting_runs` lists the waiting runs of the workspace, and `App::continue_ai_run` continues one, for a list the kernel draws.

Noura never continues a waiting run by itself, and a quit leaves it waiting. A new message to the chat cancels a run that waited there.

## Compaction

Before each request, Noura checks whether the request fits the model's context window. It counts four characters a token and four tokens a message, the tools the request offers included, or starts from the provider's count of the chat's last request. A request may hold the window minus a reserve of 16,384 tokens for the answer, or half the window for a window under 32,000 tokens.

When a request doesn't fit, Noura turns the older part of the chat into one summary, in the middle of a turn too. `crates/app-core/src/ai/compact.rs` keeps the newest messages, up to 20,000 tokens or half of what a request may hold, as they are. It cuts before one of your messages or one of the model's answers, so an answer's tool calls stay with their results.

The summary request holds the prompt, the summary before it, the messages it covers and Codex's compaction prompt. When that request wouldn't fit, Noura covers fewer messages, and cuts long messages to a quarter of the limit when even the oldest part is too long. It summarizes again until the request fits, up to 8 times, and asks for no summary when your last message alone is too long.

The summary is a context-summary message in the chat that starts with Codex's summary prefix and names the last message it covers. Every original message stays in the chat's files. A request sends the summary as a message of yours in place of the messages it covers. When it covers your last message, that message goes first, as it is. The prompt and the prefix come from `openai/codex` under Apache-2.0, as `docs/provenance/codex.md` records.

Each model's context window comes from `crates/app-core/src/ai/models.rs`: the window you set for the provider in Settings, then the window Noura knows for the model, then a window the provider reports, then 8,192 tokens. Noura knows the windows of the models it suggests by name and of Claude's models by generation. An Ollama server reports how many tokens it runs the model with, which is often less than the model's maximum. Noura asks it only when a chat no longer fits 8,192 tokens, and keeps 8,192 when the server says less or nothing. Ollama knows the size once the model is loaded, so Noura loads it first when it isn't.

## Approval classes, modes and scopes

Noura decides whether a call asks you first, in `app-core`, from what the tool declares and what the call touches, never from the model's words (ADR 0009). `crates/app-core/src/approvals.rs` holds the rule as plain functions, and `ai/run/gates.rs` gathers each call's facts before the call becomes a `Gate` in the step machine. Every call falls into one of three classes:

| Class | Calls | Auto | Ask | Full access |
|---|---|---|---|---|
| Read | The note tools, the web tools, the browser tools, `noura__plan`, `noura__ask`, and a plugin tool that declares `read` and that you approved as read-only | Runs | Runs | Runs |
| Reversible change | `noura__remember`, `noura__write` and `noura__edit` inside the Orb's `writes`, a plugin tool that declares `change`, `noura__run` on a computer that sandboxes commands, and `install_plugin` in a run you started, or for a plugin that reaches nothing past the workspace, updates included | Runs | Asks | Runs |
| Consequential | A plugin tool that declares `external`, `spend` or no effect, and any call that touches something on the list below | Asks | Asks | Runs, except spending money, which asks |

A call is consequential, whatever its tool declares, when it:

- deletes a file
- installs or updates, in a run you didn't start, a plugin the AI built that can then reach the network, your AI providers, the microphone, other apps or other plugins' commands, or that needs a question for another reason ([Plugins the AI builds](plugin-runtime.md#plugins-the-ai-builds))
- reads outside the Orb's `reads` or writes outside its `writes`
- sends data to a host the Orb's `network` doesn't list
- writes an instruction surface: an Orb's file, its memory or heartbeat, an `AGENTS.md` or a skill. The file tools refuse Orb files, `AGENTS.md` and skills outright, so of these only an Orb's `Memory.md` and `Heartbeat.md` ask
- runs a command on a computer where `orb_runtime::probe()` reports no sandbox
- takes the Orb's first action on a site in its browser

### Tainted runs and labels

A run takes in untrusted content when it gets anything this account didn't write on its own devices. Each tool result carries `"untrusted": "<label>"` in its chat message, and the run record gains an `untrusted` list of `{ step, label, source }` entries, written before the step takes the content in. `gates::run_took_in` derives a run's taint from both, so a run taken up after a quit or moved to another device keeps it; `docs/workspace-format/v1.md` gives the record format. The labels are:

- `web`: a web search result or a page read;
- `member`: a note or file whose current revision another account's device signed, from the sync journal's authorship (`Workspace::last_author`, which returns `You`, `Member(account)` or `Unknown`). Live collaboration updates count. In a workspace with another member, an unknown author counts as `member`; in a workspace whose only member is you, nothing is. Your later edit makes a file yours again. A member-edited Orb file, its memory or an `AGENTS.md` in its prompt taints the run from the start (step 0); a skill you turned on doesn't;
- `plugin` and `mcp`: any plugin tool's result, first-party plugins included, and any MCP tool's result;
- `command`: a command's output when the command reached the network, ran unsandboxed or with Full access, or when its stage held a file labelled `member` or `download` (the entry is written for the staged files);
- `download`: a file whose current revision a command that reached the network wrote, or that the browser downloaded; the run records' activity logs and results say which;
- `browser`: snapshots, screenshots and page text from any browser tool.

A new message starts a new, untainted run, though its requests hold what earlier runs in the chat answered and read. Two functions in `gates.rs` keep the two questions apart:

- `run_took_in` says whether this run took in something untrusted. Every gate goes by it. A run whose own record can't be read for a moment isn't tainted by that.
- `Ai::chat_took_in` also counts the earlier runs that `history::runs_before` lists. Only `install_plugin` goes by it: in a run you didn't start, for whether a fix may skip its question, and in any run that asks, for what the question says. A run that a summary covers stays on the list, since the summary may repeat what it read. A quiet run isn't on it, because its messages stay out of later requests, unless it wrote a summary. Undoing a run puts files back but leaves its messages, so it still counts. A run whose record is missing or damaged counts too, since some marks, such as an attached image's, are only there; the sheet then says "After a run whose record can't be read."

The [threat model](../security/threat-model.md#orbs-and-tool-approval) says what the other gates miss this way. The tests in `taint_scope.rs` fail if `chat_took_in` reaches them.

Your own messages and files stay trusted. After a run is tainted, the kernel's gates ask before the following, in every approval mode except Full access, which asks only before spending money:

- **Addresses**: `web_fetch`, `browser_open` and a browser click that navigates share one rule in `gates.rs`. An address in the Orb's `network` asks nothing; one in your messages or any tool result of the run opens verbatim, untrusted results included, unless it carries workspace text; an address that carries workspace text asks even when verbatim, and any other address asks once the run is tainted.
- **Searches**: a web search whose query carries workspace text asks, showing the exact query and the service that would receive it.
- **Other outgoing requests carrying workspace text**: a fetch of a trusted address with workspace text added, a browser action that types, fills, selects or uploads it, or a plugin tool whose manifest holds the network capability (or an MCP tool) called with it in its arguments.
- **Commands**: a command's first connection to each host after the taint asks, even one allowed earlier in the run with This run, 1 hour or Today. Hosts in the Orb's `network` and the package indexes don't ask, but a host name carrying workspace text always asks.
- **Sharing with other members**: in a synced workspace, a write or edit that puts text from one file into a file whose domain has more readers asks, naming the source, the target and who gains access.

**Workspace text** is a shared stretch of 12 or more normalized characters between the outgoing text and the run's private text: the results of its workspace tools and plugins, attached notes, the Orb's memory, its instructions and its `AGENTS.md` chain. Comparison applies NFKC, case folding and collapses whitespace and punctuation to one space; tokens are also compared after percent, base64, base64url, hex and punycode decoding, and a 24-character or longer base64 or hex token that decodes to nothing in trusted text counts. A stretch that appears in your own messages or only in untrusted results doesn't count, except that the address carried-text check does not let untrusted results undo it. These are heuristics: a secret split into small pieces can pass.

**Always** on any of these sheets offers a registrable site by the public suffix list: the search service's host, the address's site, a plugin or browser site, or a command host. For an Orb with a file it adds the site to `network` and signs a grant without pausing the Orb; plain chats have no file so they offer no Always. The sheet shows the full outgoing text with the matched stretches highlighted, a line naming the private source such as "Sends text from Notes/Secret.md to Exa.", a line naming what tainted the run such as "After reading Notes/Inbox.md, last edited by Account a1b2c3d4.", and the scopes.

`memory` grants nothing, so anyone who edits the Orb's file can point it anywhere without pausing the Orb. When it leads outside the Orb's folder, `noura__remember` asks as a write to an instruction surface and names that file, and when it leads to a path the file tools refuse, such as an `AGENTS.md`, a skill's file or an Orb's file, `noura__remember` fails with `path_not_writable`. The prompt leaves out a memory file outside the Orb's `reads`.

An Orb's `approval` field picks Auto or Ask, and new Orbs start in Auto. The default Orb has no file, so this device keeps its mode in `ai/chats.json` in the app data, Auto unless you turn on Ask before the AI changes your workspace. With `full_access: true`, nothing asks except a call that may spend money.

An address counts as verbatim when your messages or any tool result of the run holds it, a search result's and a fetched page's links included; that exemption holds even when the result is untrusted, because an attacker who doesn't know a secret it plants can't put it there. The carried-text check still asks for any address carrying workspace text, verbatim or not, and its sheet shows the address, the text it carries and the private source.

When a call asks, the run waits and the approval sheet shows it: the Orb's avatar, the action in the kernel's words with its target's short form, such as "Open releases.rs", "Read Notes/Budget.md" or "Create a task", the Orb and the run, then only what the title doesn't say: the address, the command, or the call's fields by the labels the tool's schema gives them. A command shows what the model says it's for, under a label that says so, then its line, which folds after four lines until you open it. Those words decide nothing: the same calls ask with or without them. Deny leads and starts focused, and Escape or a click outside denies. Allow allows the call once, and its menu offers the other scopes. A denied call returns `{"denied":true}` to the model, and three denials in a row end the run `waiting`, as [Budgets](#budgets) describes. Stopping the run or opening another workspace denies the calls still waiting.

Each scope you allow becomes a record that sync carries ([Grants](../workspace-format/v1.md#grants)):

- **Once**: a call approval for this call, bound to a hash of its arguments. A plugin install offers only this scope, and its target names the build's digest
- **This run**: every call of the same tool to the same target until the run ends
- **1 hour** and **Today**: the same, for any run of the Orb, until an hour on or until midnight where you are
- **Always**: Noura signs a grant that covers the host or path, then adds it to the Orb's `network`, `reads` or `writes`, so the Orb never waits for review over it

A run that waits looks for a matching approval every half second, so an approval signed on another of your devices lets it go on. When a run ends, Noura removes its Once and This run records and any timed record whose time passed.

An Orb's file lists the tools it may run, and the model sees no others. Your consent to the file is a grant that one of your devices signs (ADR 0009, [Grants](../workspace-format/v1.md#grants)). Before each run, and before a trigger fires, `app-core` checks that the Orb's file asks for no more than a grant from your account allows; otherwise the Orb waits for review and runs nothing. A run checks again at each step: when someone widened the file while it ran, none of the step's calls run, each returns `orb_review`, and the run ends `interrupted` with `orb_review`, which Continue doesn't take up. Noura's own tools check once more as they run, so a wider `reads` never counts. Plugins can't write Orb files, so no model tool can widen it.

## MCP servers you connect

Chat and Orbs can call Model Context Protocol (MCP) servers outside Noura. No server can take the ID `plugins`, which stands for the plugins' own tools. `crates/app-core/src/ai/mcp.rs` and its folder hold them. [MCP servers](../../crates/app-core/docs/mcp.md) gives the file format and the commands the model uses.

You add a server under Connected tools (MCP), on the Chat or Orbs page in Settings > Plugins. Both pages show one list, which belongs to this device and doesn't sync. Settings > Other AI apps is something else: it sets up Noura's own server for other apps.

- **Saving** connects to the server first and lists its tools. When that fails, the dialog says why, and you can fix it or keep the server anyway. Pasted JSON from another app fills in the dialog.
- **Keys** go to the operating system credential store under `mcp-secret/<server>/<name>`. In the file, `${NAME}` stands in for a key inside an address or an argument.
- **Sign-in** follows the MCP authorization specification through `rmcp`. It needs a server that publishes its sign-in addresses and lets an app register itself. For any other server, add a key. Windows keeps at most 2,560 bytes per credential, so `local-core` splits a longer AI secret over several.
- **Programs** are found through your shell. An app opened from the Dock or Finder gets only the system's folders in `PATH`, so Noura starts your login shell once, for five seconds at most, and reads its `PATH`. Without an answer, it looks in the usual folders of Homebrew, nvm, mise, Volta and others.
- **Older servers** that only speak HTTP with server-sent events, at addresses ending in `/sse`, don't work.
- **Tools** have a switch each. `ai/mcp-tools.json` keeps a hash of each definition you accepted, and a new or changed tool asks in Auto until you allow a call to it.
- **IDs** of removed servers stay reserved, so another server never takes over an Orb's access. Adding the same address or command again gives the ID back.

Connections open on first use. The [threat model](../security/threat-model.md#mcp-connectors) lists what asks and what a local server can do.

## Note tools

Every chat offers Noura's three note tools, and an Orb gets the ones its file lists. `crates/app-core/src/ai/notes.rs` holds them:

- `noura__search_notes` searches titles and text through the search index, the way Search does. It returns 10 hits by default and 20 at most, each with its title, path, type, folder and snippet, plus `more` when it left hits out.
- `noura__list_notes` lists the folders and Markdown files directly inside one folder, up to 200 entries, plus `more`.
- `noura__read` reads one Markdown or plain-text file by its title, a link or its path. It returns the title, path, the file's revision, and a note's properties and body or a text file's text. A body longer than 40,000 characters ends with `[Noura cut the rest.]`, and `truncated` is true. It also reads a PNG, JPEG, GIF or WebP file, [scaled down when it's large](#large-images): the result names the image's path and type, and Noura adds the image to the next request, read once per run. A PDF gives its text by page, as [PDF text](#pdf-text) describes.

`local-core` checks each path before Noura opens it. It refuses absolute paths, `..`, reserved folders and symlinks. The tools also leave out dot files, Noura's own folders and the files on the workspace's Ignored files list, and search and listings leave out chats, so a chat never finds its own messages. An Orb with `reads` searches and lists only the files they allow, and a read outside them asks first. The tools write nothing, and a note's text reaches the model as a tool result, which Noura's instructions treat as data.

### PDF text

`noura__read` puts each page of a PDF under a line such as `[Page 3]`. It stops before the page that would pass 40,000 characters, and `truncated` is true. `next_page` then names the page to pass as `page` in the next call, and `pages` counts them all. Only a single page longer than the limit is cut. A PDF locked with a password, one over 100 MB, a damaged one and pages without text, as in a scan, each fail with a message that says so.

`crates/app-core/src/pdf.rs` parses the PDF on a thread of its own and stops after 20 seconds. Pages read by then still count.

## File tools, the plan and questions

Four more of Noura's tools change things. `crates/app-core/src/ai/files.rs` holds them, and every chat offers them beside the note tools.

- `noura__write {path, content}` creates a Markdown or plain-text file, or replaces one. A note keeps its frontmatter when `content` has none, and a write that leaves out `id` or `type` gets the note's own.
- `noura__edit {path, edits: [{oldText, newText}]}` replaces each `oldText`, which must appear exactly once in the file as it was, as the Pi coding agent's `edit` does. Overlapping matches count. Every byte outside the replaced ranges stays as it was: the byte-order mark, the line endings of untouched lines and the frontmatter.
- `noura__plan {items: [{text, done}]}` rewrites the chat's plan, `Plan.md` in its folder (see [Plans](../workspace-format/v1.md#plans)). Every request of the chat's runs ends with the plan as a user message, `<plan path="…">` and its text, read from the file each time, so your edit to it shows in the next request. Plain chats and each Orb's thread keep their own.
- `noura__ask {question, choices?}` asks you something, with up to 4 choices. Its result says the question went out, and once the other calls of its step settle, the run ends `waiting` with `limit: question`. Through the `ai` interface it reads as interrupted with the failure code `orb_question`, which Continue doesn't take.

**Writes.** `local-core` writes through `write_text_checked` and `edit_text_checked` (see [Files a run writes](local-core.md#files-a-run-writes)). Each sends the revision the run last saw: the latest result of `noura__read`, `noura__write` or `noura__edit` in the chat that names the path. A file that changed since fails with `file_changed` and its `currentRevision`, and so does a write over a file the run never read, so the model reads it again. An edit whose `oldText` appears nowhere fails with `text_not_found`, one that appears more than once with `text_not_unique` and the `count`, and neither changes a byte. A write may not change a note's `id` or `type` (`identity_changed`), break its frontmatter (`frontmatter_invalid`), or give a new file an ID another holds (`duplicate_id`).

**Refusals.** Both tools refuse with `path_not_writable` and a `reason`: an Orb's file or a run record (`protected_type`, also when its frontmatter is malformed), anything in `Chats` (`chat`), `AGENTS.md` or `AGENTS.override.md` at any level (`agents_md`), any hidden folder such as `.agents`, `.noura` or `.git` (`hidden`), `node_modules` and `target` (`reserved`), an absolute path, `..` or a name with control characters (`absolute`, `traversal`, `invalid`), a symlink (`symlink`), a file the Ignored files list hides (`ignored`), and anything but Markdown and plain text (`file_type`). A refused path fails without asking. Writing outside an Orb's `writes` asks first and runs only once you allow it; with Full access it runs.

**Questions.** A question waits in Waiting for you, which the Inbox shows above Needs attention, with each choice as a button and Reply. `App::ai_waiting_questions` lists them and `App::answer_ai_question` answers one. Your answer is a message in the run's chat under the same run ID: Noura writes it, sets the record `running` again and takes the run up from its chat, as Continue does but without a new budget, so an answer continues the same run after a restart too. A message you send to that chat or thread is the answer, so a choice in the AI page sends its words. While an Orb's question waits, its triggers start nothing. When a workspace opens, Noura reads the waiting questions from the run records.

## Commands

An Orb whose `code` field is on, and every plain chat, runs commands with `noura__run` (ADR 0011). `crates/app-core/src/ai/commands.rs` serves the tool on `orb-runtime`'s sandbox, `local-core`'s stage and write-back, and the egress proxy, as [the Orb runtime](orb-runtime.md) describes. Phones run no commands.

- `noura__run {command, purpose?, timeout_ms?, background?: {name, restart?}}` runs the command with `/bin/sh -c` on macOS and Linux, and in Windows PowerShell on Windows, after the script imports the two modules PowerShell doesn't load by itself in the sandbox. The command starts in the run's scratch folder, `$NOURA_SCRATCH`, which is also `$HOME`. `timeout_ms` sets its time limit, 10 minutes unless it says otherwise, up to an hour.
- `noura__run_poll {session, wait_ms?, input?, stop?}` follows a command that's still running: it writes `input` to the command's standard input, stops it with `stop`, and reads its output for up to `wait_ms`, 10 seconds by default and 30 at most.

### What a call returns

A call follows its command for 10 seconds. When the command ends sooner, the result holds its output, `exit_code`, and `signal`, `timed_out` or `stopped` when one applies. When it runs on, the result holds the output so far, `running: true` and a `session` such as `s1`, which `noura__run_poll` takes. A command that asks you something from inside doesn't return before you answer or it ends. Each call returns at most 16 KB of output: the first and last 8 KB, with a line between them that names the log. The whole output goes to `$NOURA_SCRATCH/.output/<call>.log`, which later commands can read, and the result names it as `log`.

A command with `background` is a service, such as a web server: its call returns after a second with what it printed and its session, and it runs until the run ends. The run's record lists each service in `services`, with the command that starts it again, `restart` or the command itself, so a device that takes the run over can start it ([run records](../workspace-format/v1.md#run-records)).

Stop ends the command the run is following. When a run ends, every command it still runs stops, its services leave its record, and its stage goes. When another device takes the run, its commands stop here too, and its record keeps its services for that device. A run that waits for you, at a budget or with a question, keeps its stage and stops its commands.

### Files and the network

Before each command, Noura refreshes the run's stage from the workspace (`$NOURA_WORKSPACE`), and after it ends, writes its changes back through the run's activity log, so Undo run takes them back. The stage holds what the Orb's `reads` and `writes` reach, the whole workspace for a plain chat, and two kinds of dot folder that commands only read:

- the `.git` of each staged project, so `git status`, `log` and `diff` work. Every command gets `GIT_OPTIONAL_LOCKS=0`, so `git status` leaves the index alone, and the stage as a safe folder. A commit fails, and a `.git` a command creates never reaches the workspace. Commits and pushes need Full access.
- the folder of each skill that's on, `.agents/skills/<name>`, so a skill's scripts run as `noura__run` commands, in the sandbox unless the Orb has Full access

A `writes` link to a file that doesn't exist yet lets commands write its nearest folder that does; the write-back applies only that file and asks about anything else a command wrote there.

The result's `changes` says what reached the workspace, what the write-back refused and why, and what you approved or declined. A removal, a write outside the Orb's `writes` and a write to an Orb's memory or heartbeat wait at write-back, and the call asks you about each one from inside, through the same approval records as any call: Once, This run, 1 hour, Today or, for a write outside `writes`, Always. What you decline goes back to the workspace's copy in the stage.

Each command reaches the network only through its own proxy pass. A host the Orb's `network` doesn't list fails at once, and once the command ends, the call asks you about the host, once per run. When you allow it, the proxy lets it through for the rest of the run, Always adds it to the Orb's `network`, and the result's `network.allowed` tells the model to run the command again. PyPI and npm's registry pass without asking, as the toolchain manifest names them.

On macOS, every command reads this computer's trusted roots from a file in its home folder, through `SSL_CERT_FILE`, `CURL_CA_BUNDLE`, `REQUESTS_CA_BUNDLE` and pip's settings, since the sandbox keeps it from the system's trust service. Node reaches the proxy with `NODE_USE_ENV_PROXY=1`.

### Toolchains

The desktop app opens the toolchain client at launch and keeps its manifest fresh. A command that names `python3`, `python`, `pip`, `node`, `npm`, `npx` or `uv`, or a `.py` or `.js` script, gets that toolchain installed on first use, its folder first on the `PATH`, and `pip` as `python3 -m pip`. When a toolchain isn't available, as offline, the command runs on this computer's own and the result's `notes` say so. On Windows, a failed command whose output shows Smart App Control's error gets the reason in `smart_app_control`.

### Approvals and labels

`noura__run` declares `change`, and each call touches its command line:

| Computer and Orb | Auto | Ask |
|---|---|---|
| Sandboxes commands | Runs | Asks, with the whole command |
| Can't sandbox commands | Asks, with the whole command | Asks, with the whole command |
| Full access | Runs, without sandbox, stage or proxy | Runs, without sandbox, stage or proxy |

`noura__run_poll` only reads. On a computer where `orb_runtime::probe()` reports no sandbox, a command you allow runs as you over the stage, and the environment section of the run's prompt says that each command asks first. Time a call waits for you from inside doesn't count against the run's time budget, but it does count against the command's own limit.

A call that a command makes with `noura-mcp` starts only while the program that made it still waits for the answer, which `crates/app-core/src/ai/caller.rs` tracks. When the program is killed, or the command ends or reaches its limit, Noura takes the question away. It checks once more right before the call starts, so a call you allow at that moment doesn't run either.

The command's result lists the calls it left behind: at most 20 of each kind, then how many more there were. Noura cuts a call's name to 100 characters and its arguments to 200, and shows each of the Orb's `env` secrets in them as its variable, such as `$API_KEY`, because the result goes into the chat's file. The result counts as untrusted then, because a program can put what it read into those arguments:

- `never_ran`: the calls that never started. An entry has `same_call_ran` when the command made the same call again and that one ran.
- `unanswered`: the calls that started, but whose answers nothing received. They may have done their work, so the model hears to check before it makes them again.

Several calls of a run can ask at once. The approval sheet shows one question at a time, and the others wait behind it. Waiting for you lists them all, and you can answer them in any order. A click or a key press counts only when it begins and ends on the same question, at least half a second after that question appeared or moved. Scrolling doesn't count as a move. A double-click or a held key therefore answers one question. A question from a running command stays while the model answers, until you decide or the program that asked goes.

With Full access, a command runs as you in the workspace folder itself, `$NOURA_WORKSPACE` names that folder, and its traffic skips the proxy. Its changes don't go through the stage, so the run's undo doesn't cover them and Noura sees them as outside edits. This differs from ADR 0011's text, which keeps the stage under Full access: a stage would refuse every write to `.git`, so commits and pushes could never reach the workspace.

A command's output counts as workspace content unless the command reached the network, ran without a sandbox or with Full access, or its stage held a file labelled `member` or `download` (Noura can't see what a command reads). Then the result says `untrusted: "command"`, the staged file's entry joins the run record, and the run is tainted. After the taint, the proxy asks about each host before the command's first connection to it, even one approved earlier with This run, 1 hour or Today; hosts in `network` and package indexes pass, and a host name carrying workspace text always asks and offers no Always. With Full access there is no proxy, and the run record logs each call.

## The browser

An Orb with `browser: true`, or a plain chat with Browser turned on in its Access menu, gets its own browser (ADR 0011) and these tools. Browser starts off by default for both new Orbs and plain chats so plain runs keep their prompts small; turn it on from an Orb's panel or from Chat's Access menu. `crates/app-core/src/ai/browser.rs` serves them on `orb_runtime::browser::page`, which drives Chrome for Testing as [the Orb runtime](orb-runtime.md#the-page-tools) describes. Phones have no browser.

| Tool | Does |
|---|---|
| `browser_open {url, new_tab?}` | Opens a page in the active tab, or a new one, and waits for it to load |
| `browser_snapshot {interactive_only?}` | Returns the active page's accessibility tree, with a reference such as `e12` on each element the model can act on, up to 80,000 characters |
| `browser_click {ref}` | Clicks an element |
| `browser_type {ref, text, submit?}` | Types into a field in place of what it holds, then presses Enter when `submit` |
| `browser_select {ref, value}` | Picks the option of a list by its value or label |
| `browser_press {key}` | Presses a key where the focus is, such as `Enter`, `Tab` or `Control+A` |
| `browser_scroll {direction, ref?}` | Scrolls the page, or an element, up, down, left or right |
| `browser_back {}` | Goes back in the active tab |
| `browser_tabs {action, tab?}` | Lists the tabs, switches to one or closes one |
| `browser_screenshot {ref?}` | Takes a PNG of the page or of one element, which reaches models that take images |
| `browser_upload {ref, path}` | Puts a file from `$NOURA_SCRATCH` in a file field |

Each result names the tab, its address and its title, and adds `notes` for what happened meanwhile: a page that reloaded after Chrome restarted, a tab a page opened, a download that finished, with its path under `$NOURA_SCRATCH/downloads`. A download that finishes within a minute of the action that started it shows in that action's result. A screenshot goes to `$NOURA_SCRATCH/.screenshots/<call>.png`, and Noura adds the image to the next request, as for an image `read` opens.

### References

A reference names one element of one document of one tab. Later snapshots of the same document give the same element the same reference, so the model can act on one it saw earlier. A reference fails with `stale_ref`, and a hint to take a new snapshot, once its tab loads another document, once its element leaves the page, and once the element's role or name differs from what the snapshot showed. That last check means a page can't swap what a click reaches after you approved the click. A reference no snapshot gave fails with `unknown_ref`, and a click on an element another element covers fails with `not_actionable` and names the cover.

A snapshot past its cap ends with a line that counts the lines it left out and the elements among them, such as "1812 link", and suggests `interactive_only` or a scroll. With `interactive_only`, it keeps only the elements the model can act on: the interactive roles agent-browser lists, and elements a page made clickable without a role.

### Site approvals

The browser's tools declare `read`, and each call's facts add what it touches:

- **Opening a page** touches its address through the same `gates.rs` rule as `web_fetch` and a click that navigates. In a tainted run, an address in your messages or any tool result of the run opens verbatim unless it carries workspace text; one that carries workspace text, or that appeared nowhere trusted, asks. Every browser result taints the run.
- **Clicking, typing, picking, pressing a key and uploading** touch the page's site: its registrable domain by the public suffix list, so `www.example.co.uk` and `shop.example.co.uk` are both `example.co.uk`. The site of an action on a reference is the site of the page whose snapshot gave it; a key press takes the active page's. An action asks unless the Orb's `network` holds the site, as an entry or under a `*.` pattern. After untrusted content, typing, selecting or uploading workspace text asks too, even on a site you approved, unless the site is in `network`; a click that navigates also follows the address rule.

The sheet names the element and the site: "Click "Subscribe" on news.example", "Type in "Email" on news.example". Its record names the tool `browser` and the target `site <site>`, so This run, 1 hour and Today cover every browser action on that site. For an Orb with a file, Always signs a grant with the site added to `network`, then adds it to the Orb's file, so the Orb doesn't wait for review; plain chats have no file, so they don't offer Always. The page tools check the active page's site before they act, and refuse with `page_changed` when it moved to another site since the approval.

Full access runs every action without asking, except sensitive fields (sign-in and payment). A Read call doesn't ask in Ask mode either: the site gate decides.

### Fields only you fill

A password field, a field whose `autocomplete` names a password, a payment card or a one-time code, a field marked `data-sensitive` or `data-private`, and a field whose name, ID, label or placeholder names a card number, a security code, a one-time code or a password count as sensitive. The snapshot shows such a field with "password field, hidden" or its kind, and no value. A screenshot paints it black, and frames from other sites, whose fields Noura can't read, too.

The model can't type into a sensitive field, pick in one or press a key while the focus is in one or in a frame. The call then waits for you inside the run, like an approval from inside a call: "Sign in to example.com", or "Pay on example.com" for a card field, with or without Full access. The wait appears inline inside the conversation and over the run's browser pane with a Sign in or Pay button. `App::ai_browser_waits` lists the waits and `App::ai_run_browser` gives the browser pane the run's `OrbBrowser`. Taking the browser over and handing it back ends the wait through `App::browser_take_over` and `App::browser_done`. The call returns `sensitive_field` with `waited_for_you`, and the model takes a new snapshot. Stop ends the wait too, and the time it waits doesn't count against the run's time budget.

### The browser pane

A plugin places `host(browser-pane(run))` where a run's browser shows, and `App::browser_pane(run)` gives app-ui what the pane draws: the Orb's name and color, the newest screencast frame, the page's address, who drives the browser, the Orb's cursor and any wait. `PaneController` serves a `PaneSession` per run: the real one wraps the run's `OrbBrowser`, reads `LiveView` frames on the commands runtime and holds a `Takeover` while you drive, and a test's fake sends numbered frames and records input. `App::browser_take_over` takes control, `App::browser_input` sends clicks, scrolls, keys and text in CSS pixels, and `App::browser_done` hands control back and ends a sign-in or payment wait. `App::open_browser_pane_larger` opens the pane in its own tab (`browser-pane:<run>`), and a relaunch closes that tab. Ticket 35's relay is the other `PaneController` a run held elsewhere will use.

### Where the tests run

`browser_tools::site_approvals` and `browser_tools::untrusted_urls_ask` run the kernel against a fake browser. `browser_tools::fixture_tasks`, `references`, `snapshot_cap` and `sensitive_fields` drive Chrome for Testing through the real egress proxy to fixture sites on loopback; they're ignored in the main suite, and the `Toolchains` workflow runs them on `macos-latest` and `ubuntu-latest`, after `orb-runtime`'s browser and page tests. The [injection corpus](../security/injection-corpus.md) runs its browser cases against the fake browser.

## Orbs

An Orb is a named agent in the workspace: `Orbs/<name>/<name>.md`, its `Memory.md`, its `Heartbeat.md` checklist and a `Runs` folder of records, as [the workspace format](../workspace-format/v1.md#orbs) describes. Each Orb keeps one thread, a chat whose `orb_id` names it.

- **Noura's tools**: the note tools search, list and read notes inside the Orb's `reads`, `noura__write` and `noura__edit` change files inside its `writes`, `noura__plan` and `noura__ask` keep its plan and ask you, `noura__remember` adds a line to its memory file, and `noura__web_search` and `noura__web_fetch` reach the web through the limits below. An Orb gets each one only when its file lists it.
- **Working folder**: the folder whose `AGENTS.md` files a run loads is the folder of the object the Orb's first `writes` link leads to, the workspace's top when `writes` holds `'*'`, or without `writes` the folder of its first `reads` link.
- **Model and effort**: an Orb's file may name a model of its provider and how hard it reasons, `off` to `max`. `crates/app-core/src/ai/models.rs` lists the models the Model menu offers with the levels each takes, and maps a level to the provider's parameter, such as Anthropic's `output_config.effort` with adaptive thinking or OpenAI's `reasoning.effort`. It sends none to a model that takes none. For a model without the level you chose, it asks for the nearest lower one the model has, or its lowest, and your choice stays as it is. A model that reasons only when asked, such as Claude Opus 4.8, answers its tool calls without reasoning, so a run resumed after a quit never needs reasoning blocks it no longer has. The default Orb's provider, model and effort live in `ai/default-orb.json` in the app data, and its plain chats ask with them.
- **Run records**: Noura writes a run's record before its first message, its step, tokens and time after each answer, a line for each tool call before it runs and again once it returns, a line for each file a call changes, and its status and what it spent when it ends. One run at a time works per Orb. A plain chat's runs get records too, beside the chat, written the same way as the run goes.
- **Triggers**: a thread checks them every 30 seconds while a workspace is open, and at once when a plugin emits an event. A schedule catches up once on the last time it missed. An event starts each Orb once per object revision. A changed file starts the Orbs that watch it once it holds still for 5 seconds. For a note someone types in, the wait lasts until the note closes or 2 minutes pass without typing. The files that wait are listed in `ai/orb-watches.json` in the app data, so a quit loses none. A trigger key in each record keeps a firing from running twice, and triggers start at most 20 runs per Orb an hour.
- **Loops**: an event that a plugin emits during an Orb's tool call starts no Orb.
- **A while away**: after 7 days without you on this device, Noura holds every Orb's triggers until you answer whether to keep them running. The time you were last active and the hold live in `ai/orbs.json` in the app data.
- **Quits**: Noura takes up a run that its quit left running at the next check, 10 seconds after the workspace opens, once per run, from the step its files show. A call whose result is in the chat is done. A call that may change something writes a line with its key to the record before it starts and again once it returns, so Noura writes the result of a call whose line says it ended, runs a call that never started, and ends the run `interrupted` with `orb_interrupted` at a call that only started. A call that only reads runs again. Until Noura takes a run up, its thread's messages stay as the quit left them.

## The list of models

Settings, the Model menu and each request read what a model is from one list: its name, its levels of reasoning, its context window, how much it writes and whether it takes images. The app ships with a copy, `crates/app-core/catalog/ai-providers.json`, and downloads a newer one about once a day, so a model that came out after the release works in full. `crates/app-core/src/ai/model_list.rs` holds it:

- **What it may change**: models only. Each provider's address, the client its requests go through and the key they carry come from the shipped copy. The downloaded list has no field for them.
- **When it downloads**: at most once a day after a download that worked and once an hour after one that failed, and only while a plugin that uses AI is on and you turned on a provider that has a key and that the list covers. A window has to be open. Ollama and servers of your own don't count.
- **What it sends**: a `GET` of https://models.dev/api.json with no query, cookies, app name or version. It follows no redirect. Like any web request, it shows models.dev your IP address.
- **What it accepts**: at most 16 MB sent and 48 MB unpacked, 4,000 providers, 100,000 models and 5,000 models per provider. Names lose control and invisible characters and end at 120 characters. A download that isn't the catalog, stops early, breaks a limit or lacks more than half of the known providers changes nothing, and shows no error.
- **What it keeps**: the last good list, as `ai/models.json` in the app data. A newer release's own copy replaces an older download. A provider the download leaves out keeps the models it shipped with.

Your chosen model never changes with the list. A chosen model that leaves the list stays in the menu. Where the list says nothing, such as the level a model reasons at by default, tables in `models.rs` do.

OpenAI's own address gets the Responses API, because its Chat Completions API refuses tools for GPT-6 models that reason. Other addresses of the `openai` kind get Chat Completions.

## Run leases

In a workspace that syncs, one device of your account at a time runs an Orb's run, and the sync server decides which one by ordering the run's lease records ([sync v2 §34](../workspace-format/sync-v2.md#34-run-leases), ADR 0013). `crates/app-core/src/ai/run/lease.rs` holds the client:

- **Taking**: a run takes its lease on its own thread before its first step, and again when it goes on after waiting for you. When another device holds it, the run stays with that device and this one leaves it.
- **Renewing**: a keeper thread renews each lease every 15 seconds with a `ttl` of 60.
- **Outside calls**: a web tool, a plugin's tool or an MCP server's tool waits while the last renewal the server accepted, of the run's lease or its chat's turn, is older than 45 seconds, and goes once a renewal succeeds. In a plain chat, it also goes once the server has accepted no renewal for 10 seconds, so the chat works offline. Noura looks right before the call goes out, also for a call that a command makes with `noura-mcp`. A command's own internet connections don't wait.
- **Ending**: a run that waits for you writes `released`, and any other ending writes `closed`. A record the server can't take yet waits for the keeper.
- **Losing it**: a renewal that finds another holder takes the run's questions away, starts none of its calls anymore, stops the run at its next step boundary, and leaves its record `running` for that device. Handing the run over does the same. Two records at one epoch end the run `interrupted` with `run_lease_forked`.

A run in a chat, a plain one or an Orb's, also takes the chat's turn, a lease that keeps your devices to one answer at a time there ([Chat turns](../workspace-format/sync-v2.md#chat-turns), `crates/app-core/src/ai/run/turns.rs`). A plain chat takes no other lease, and a workspace without sync takes none. A run that starts while the server is out of reach goes on, its outside calls too, and takes its lease once the server answers. A run that ends tells the server which waiting messages it answered, so a device that gets the files late doesn't answer them again.

Every executor of an Orb fires the same trigger, so each one waits its rank times 5 seconds and then writes the lease's first record. The device whose record the server accepts starts the run. The rank follows the order of the devices the grant names, or `BLAKE3(run ID || device)` among the account's devices when the grant lets any of them run the Orb. A device that can't reach the server fires a trigger only when the grant names that device alone.

## Streaming

Each provider stream has a UUID and numbers its frames from 1. The frames pass through a bounded channel of 32, and a send that waits more than 5 seconds ends the stream, so a reader that goes away cancels it. The run thread adds each text delta to the run in memory and wakes the windows. The plugin then reads the text so far and redraws.

When an answer asks for tools, the provider client keeps the reasoning that came with it as `Thought` parts: Anthropic's signed `thinking` and `redacted_thinking` blocks, and Gemini's thought signature on each call. The run holds them in memory and puts them back, unchanged, at the start of that answer in the request that carries the tool results, as [Anthropic requires within a tool-use turn](https://platform.claude.com/docs/en/build-with-claude/thinking#preserving-thinking-blocks). Only a provider of the kind that wrote them gets them. They never reach the chat's files, so a run resumed after a quit sends its results without them, and the provider then answers without that reasoning.

Provider errors reach a plugin as a stable code and a fixed message. They never carry provider bodies, request headers or keys. `crates/local-core/src/ai/failures.rs` picks the code from the HTTP status, the provider's error type and code, and a few words of its message, such as Anthropic's 400 about a low credit balance, which becomes `provider_billing`. The diagnostic log gets the code, the status, the provider's error type and code, and its request ID. The AI plugin shows one sentence for each code, naming the provider and what to do next.

## Cancellation and recovery

A chat runs one answer at a time, and a second start fails while the first runs. Stopping a stream cancels it and writes the partial text as a `cancelled` message.

Noura takes up a plain chat's run after a quit as it takes up an Orb's, from the record and the chat, so a run can carry on wherever it stopped (ADR 0013). An answer the quit cut off stays `interrupted`. A tool call counts as completed only beside a completed result with the same run ID, call ID and tool name. A call that never started asks again when it asked before, and a call that may have run ends the run `interrupted`. The workspace format's [run records](../workspace-format/v1.md#run-records) list the rules. A run Noura can't take up becomes `interrupted`, and your next message goes on from there in a new run.

## Undo run

Each run's record lists the files its calls created, edited or deleted, and the device that ran it keeps a copy of what each change replaced (see [Log and undo a run's changes](local-core.md#log-and-undo-a-runs-changes)). The `ai` interface's `chat-runs` tells the AI plugin which runs in a chat changed files and whether they can be undone, and `undo-run` reverses one. The Thread shows Undo run under each such run, and after it, the files the undo kept because they changed after the run. At each launch Noura finishes the undos a quit cut short, then lets undo copies older than 30 days, or past 500 MB, go.

## Durable chat records

Markdown files under `Chats/` hold each chat as `chat.md`, its messages under `messages/<date>/`, and a plain chat's run records under `Runs/<date>/`. A new chat writes nothing until its first message goes out. Before a stream opens, Noura writes your message, the run's record and an `in-progress` assistant record. When the stream ends, it writes the final text and status, then the turn's tool calls. Each tool result reaches disk after its call runs and before the next request goes out.

Every write carries the expected revision of the chat, and of the message when Noura finishes one. A conflicting write retries up to three times. If someone edited the message elsewhere, the answer goes to a new message. Stream deltas never reach disk, and the SQLite index stays a cache that Noura rebuilds from the files.

## Web access

Runs search the web and read pages through Noura's own tools, `noura__web_search` and `noura__web_fetch`, which the loop runs like any other tool and without a prompt, behind the `WebBackend` trait in `crates/app-core/src/ai/web.rs`. Web search needs no key and stays on until you turn off the Web search switch, which `ai/web.json` in the app data keeps. While it is off, plain chats don't offer the web tools and an Orb's calls fail closed with `web_search_off`. A failed search or page read answers the model with its code and Noura's words, and the run goes on. The `ai` interface's own `web-search` and `web-fetch` answer no call of a model's, so they fail with `web_call_not_requested` and send nothing.

A search goes to one of two places:

| Chat provider | Where the search goes |
| --- | --- |
| ChatGPT plan | The plan's own search, through the Responses API |
| DeepSeek | DeepSeek's own search, through its Messages API, which charges nothing per search |
| OpenAI, Anthropic, xAI or OpenRouter with your key | The provider's own search, billed to your key |
| Gemini, Ollama, a server at an address you set, or any other provider | The keyless pool: Exa, Parallel and Tavily |

A provider's own search is one request to the provider with only its search tool, separate from the chat's request. Noura reads the sources the answer cites from the provider's raw response, with the cited text as each result's snippet. Noura skips Gemini's grounding because Google's display rules for it don't fit the chat. If the provider's search fails, takes more than 16 seconds or cites nothing, the keyless pool answers instead.

The keyless pool needs no account. Exa and Parallel answer an MCP `tools/call` over HTTP; Tavily answers a JSON request with its keyless header. Exa refuses requests over IPv6, so Noura connects to it over IPv4 only. The pool keeps the service that answered last. When a service fails, Noura tries the next free one in the same search. A 429 rests the service for as long as its `Retry-After` header asks, or a minute; a 402, a 432 or a tool error that reports a used-up quota rests it for 15 minutes. A search takes 25 seconds at most.

The chat shows the sources of each answer that used search under it, as linked titles and domains. When the answer links some of them, it shows only those.

`local-core` applies these limits:

- **Destinations**: HTTPS only, with no user info in the URL
- **Addresses**: no loopback, link-local, private or cloud metadata address, checked on each resolved address and each redirect
- **Size and time**: by default 10 results, 3 redirects, a 5 MiB response, 1 MiB of text, a 15 second timeout for a page and 25 seconds for a search
- **Content**: text types only, with HTML turned into text and its links kept as footnotes

Web access never uses browser cookies, browser history or local URL schemes.
