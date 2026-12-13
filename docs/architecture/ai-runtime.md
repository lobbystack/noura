# AI runtime architecture

AI chat and Orbs run in the desktop app's own process. The `Ai` service in `crates/app-core/src/ai.rs` runs each answer, `crates/app-core/src/ai/orbs.rs` runs Orbs and their triggers, and `crates/local-core` sends the provider requests and holds the credentials. The AI plugin in `crates/plugins/ai` draws the chat through the `ai` interface, while Noura's own code draws the settings and the tool prompt.

```text
AI plugin (crates/plugins/ai)       chat page, through the noura:plugin `ai` interface
   │
app-core Ai service                 runs, completions, tool approval, chat records,
   │                                Orbs, their triggers and run records
local-core                          provider stream (genai), keyring, web access
```

## Boundaries

The run loop, the provider requests, the credentials and every durable write stay in Rust on your device:

- **Run loop**: each answer runs on a thread of its own, and each round of tool calls on another
- **Plugin access**: a plugin reaches the service only through the `ai` interface, which the `ai` capability gates, and sees only the runs it started
- **Provider transport**: `local-core` streams through `genai`. A provider endpoint must use HTTPS, or HTTP to a loopback address.
- **Credentials**: the operating system's credential store holds each provider key under the service `org.noura.ai`. `ai/providers.json` in the app data keeps only a reference to it, and `local-core` reads the key only when a request starts.

The AI settings have no section of their own in Settings. They sit on the page in Settings > Plugins of each plugin that declares the `ai` capability: the AI plugin's page, which also holds the Web search switch, and Transcription's. The `ai-providers` and `web-search` sections, which "Open AI settings" and Search settings use, open the AI plugin's page while it's installed, on or off, or else the page of the first installed plugin that uses the providers. External tools stays a section of its own: it sets up Noura's MCP server for apps outside Noura, which needs no provider and works with the AI plugin off.

Noura loads the provider file when the session starts. If it can't read them, AI requests fail with `ai_settings_unreadable` until Noura restarts.

### Retired models

`RETIRED_MODELS` in `crates/local-core/src/ai/providers.rs` lists the models their providers stopped serving, each with its last day and a replacement, from each provider's deprecation page. When Noura loads the provider file after that day, a provider at its default address moves to the replacement, and Noura writes the file and logs the move. A provider at an address you set keeps its model, since that server decides what it serves. An Orb or the default Orb that names a retired model keeps it, and its next answer fails with `provider_model_not_found`, which tells you to pick another model.

`AI_KEY_PROVIDERS` in `crates/app-core/src/ai.rs` holds the model a new connection starts with. A test checks each one against a dated list of the pages that show its provider still serves it, and against `RETIRED_MODELS`.

### Continue with ChatGPT

OpenAI lets open-source apps on your computer use your ChatGPT plan through [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source). Continue with ChatGPT, in the OpenAI row of the AI settings, opens OpenAI's sign-in in your browser. The first sign-in registers Noura with `dynamic_agent_client` and the host ID Noura keeps in `ai/chatgpt.json`, and later sign-ins reuse the client ID OpenAI issued. The browser comes back to a listener on `127.0.0.1`, preferably port 1455, at `/auth/callback`. A callback with another `state` gets an error page and changes nothing.

`crates/local-core/src/ai/chatgpt.rs` exchanges the code with PKCE and no secret, checks the ID token's RS256 signature against the keys the issuer publishes and its issuer, audience, expiry and nonce, and refuses a grant without `chatgpt.tokens.use.direct`. The tokens, the ID token and the account go to the credential store as one record under the ChatGPT provider's reference. `ai/chatgpt.json` keeps only the host ID, the issued client ID, the account's email and whether you saw the one-time notice.

Each request takes the access token from that record. An access token that expires within five minutes is refreshed first, under a lock per record, and the rotated refresh token replaces the old one. A request the API refuses with 401 refreshes once and tries again. A refresh OpenAI refuses fails the answer with `provider_signed_out`. Sign out revokes the refresh token through the issuer's `revocation_endpoint`, then removes the provider and its record; the registration stays.

Requests go to `https://api.openai.com/v1/responses` with `store: false` and `stream: true`. Noura's instructions go in `instructions`, the conversation in `input`, and the tools in a `noura` namespace, as [OpenAI's limits for this route](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) ask. The AI page shows Using ChatGPT plan with a Manage usage link while an Orb asks the ChatGPT provider.

## Authorization

Setting up a provider is your say-so (ADR 0006). A run writes your message and sends the request without a prompt, whatever workspace content it carries. Removing a provider cancels its running streams, and a later request to it fails with `provider_not_found`.

## Completions

`complete` in the `ai` interface sends one prompt to a provider and returns its answer, with no chat written and nothing kept. The request holds Noura's base instructions, the plugin's instructions and the prompt. With `json`, Noura asks for one JSON value and refuses an answer that doesn't parse with `invalid_json`. A completion gives up after two minutes with `provider_timed_out`.

## Instructions and context

Each request of a plain chat starts with Noura's base instructions. Then come the body of the workspace's root `AGENTS.md`, unless the file is missing, empty or unreadable, and the newest context summary, if any. The conversation follows. When a chat grows past the provider's context window, Noura writes a summary message and sends that in place of the older messages.

A request of an Orb's run starts with Noura's Orb instructions, which name the Orb, then the root `AGENTS.md`, the Orb's own instructions from its file's body, and its memory file, up to 20,000 characters. Noura reads them again for each request, so a line the Orb remembered shows in its next one.

Plugins add tools, not instructions. A plugin with the `tools` capability offers tools with JSON Schema inputs, and the model sees each one as `<plugin>__<tool>`. Turning a plugin off interrupts the runs it started or that offer its tools, with the code `plugin-disabled`, and later requests offer only the tools of plugins still on.

## Tool approval

A plain chat belongs to the default Orb. A call to a read-only tool runs without asking: Noura's note tools, or a plugin tool its manifest lists under `read-only` that you approved as one with the plugin, as [Capabilities](plugin-runtime.md#capabilities) describes. You approve each other call once, as it comes, unless you turned off Ask before the AI changes your workspace. The prompt shows the tool, its plugin and its input, and it starts on Deny. Closing it, stopping the run or opening another workspace denies the calls still waiting, and a denied call returns `{"denied":true}` to the model.

An Orb runs its tools without asking (ADR 0007). Its file lists the tools it may run, and the model sees no others. When the model asks for calls, the service runs each one, writes its result to the Orb's thread and asks the model again, up to 16 rounds, whether you wrote to the Orb or a trigger started the run. Creating the Orb and writing its tools and triggers is your authorization. Plugins can't write Orb files, so no model tool can widen it.

## Note tools

Every chat offers Noura's three note tools beside the plugins' tools, and an Orb gets the ones its file lists. `crates/app-core/src/ai/notes.rs` holds them:

- `noura__search_notes` searches titles and text through the search index, the way Search does. It returns 10 hits by default and 20 at most, each with its title, path, type, folder and snippet, plus `more` when it left hits out.
- `noura__list_notes` lists the folders and Markdown files directly inside one folder, up to 200 entries, plus `more`.
- `noura__read` reads one Markdown file by its title, a link or its path. It returns the title, path, properties and body. A body longer than 40,000 characters ends with `[Noura cut the rest.]`, and `truncated` is true.

`local-core` checks each path before Noura opens it. It refuses absolute paths, `..`, reserved folders and symlinks. The tools also leave out dot files, Noura's own folders and the files on the workspace's Ignored files list, and search and listings leave out chats, so a chat never finds its own messages. An Orb with `reads` sees only the files they allow. The tools write nothing, and a note's text reaches the model as a tool result, which Noura's instructions treat as data.

## Orbs

An Orb is a named agent in the workspace: `Orbs/<name>/<name>.md`, its `Memory.md`, its `Heartbeat.md` checklist and a `Runs` folder of records, as [the workspace format](../workspace-format/v1.md#orbs) describes. Each Orb keeps one thread, a chat whose `orb_id` names it.

- **Noura's tools**: the note tools search, list and read notes inside the Orb's `reads`, `noura__remember` adds a line to its memory file, and `noura__web_search` and `noura__web_fetch` reach the web through the limits below. An Orb gets each one only when its file lists it.
- **Model and effort**: an Orb's file may name a model of its provider and how hard it reasons, `off` to `high`. `crates/app-core/src/ai/models.rs` lists the models the Model menu offers and maps each effort to the provider's parameter, such as Anthropic's `output_config.effort` with adaptive thinking or OpenAI's `reasoning_effort`, and sends none to a model that takes none. A model that reasons only when asked, such as Claude Opus 4.8, answers its tool calls without reasoning, so a run resumed after a quit never needs reasoning blocks it no longer has. The default Orb's provider, model and effort live in `ai/default-orb.json` in the app data, and its plain chats ask with them.
- **Run records**: Noura writes a run's record before its first message and again when it ends, with its status, how many tool calls it made and a line for each. One run at a time works per Orb.
- **Triggers**: a thread checks them every 30 seconds while a workspace is open, and at once when a plugin emits an event. A schedule catches up once on the last time it missed. An event starts each Orb once per object revision. A trigger key in each record keeps a firing from running twice, and triggers start at most 20 runs per Orb an hour.
- **Loops**: an event that a plugin emits during an Orb's tool call starts no Orb.
- **A while away**: after 7 days without you on this device, Noura holds every Orb's triggers until you answer whether to keep them running. The time you were last active and the hold live in `ai/orbs.json` in the app data.
- **Quits**: a run that Noura's quit left running answers again once at the next check, 10 seconds after the workspace opens. A run that quit during a tool call ends `interrupted` with `orb_interrupted`, and Noura never runs the call again.

## Streaming

Each provider stream has a UUID and numbers its frames from 1. The frames pass through a bounded channel of 32, and a send that waits more than 5 seconds ends the stream, so a reader that goes away cancels it. The run thread adds each text delta to the run in memory and wakes the windows. The plugin then reads the text so far and redraws.

When an answer asks for tools, the provider client keeps the reasoning that came with it as `Thought` parts: Anthropic's signed `thinking` and `redacted_thinking` blocks, and Gemini's thought signature on each call. The run holds them in memory and puts them back, unchanged, at the start of that answer in the request that carries the tool results, as [Anthropic requires within a tool-use turn](https://platform.claude.com/docs/en/build-with-claude/thinking#preserving-thinking-blocks). Only a provider of the kind that wrote them gets them. They never reach the chat's files, so a run resumed after a quit sends its results without them, and the provider then answers without that reasoning.

Provider errors reach a plugin as a stable code and a fixed message. They never carry provider bodies, request headers or keys. `crates/local-core/src/ai/failures.rs` picks the code from the HTTP status, the provider's error type and code, and a few words of its message, such as Anthropic's 400 about a low credit balance, which becomes `provider_billing`. The diagnostic log gets the code, the status, the provider's error type and code, and its request ID. The AI plugin shows one sentence for each code, naming the provider and what to do next.

## Cancellation and recovery

A chat runs one answer at a time, and a second start fails while the first runs. Stopping a stream cancels it and writes the partial text as a `cancelled` message.

Noura recovers an interrupted chat when the plugin next reads it. A message left `in-progress` becomes `interrupted`. A tool call counts as completed only when a completed result with the same run ID, call ID and tool name exists. Noura never runs a call again on its own, and you can resume the chat.

## Durable chat records

Markdown files under `Chats/` hold each chat as `chat.md` and its messages under `messages/<date>/`. A new chat writes nothing until its first message goes out. Before a stream opens, Noura writes your message and an `in-progress` assistant record. When the stream ends, it writes the final text and status, then the turn's tool calls. Each tool result reaches disk after its call runs and before the next request goes out.

Every write carries the expected revision of the chat, and of the message when Noura finishes one. A conflicting write retries up to three times. If someone edited the message elsewhere, the answer goes to a new message. Stream deltas never reach disk, and the SQLite index stays a cache that Noura rebuilds from the files.

## Web access

The AI plugin and Orbs can search the web and read pages. Web search needs no key and stays on until you turn off the Web search switch, which `ai/web.json` in the app data keeps. While it is off, web calls fail closed with `web_search_off`. Noura also sends a call only when a finished run asked for that exact query or URL. An Orb's web calls go out without a prompt, as its other tools do.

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
