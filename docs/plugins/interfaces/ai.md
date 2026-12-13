# Chat with AI providers

The `ai` interface sends your messages to the AI providers you set up in Noura, keeps each chat in the workspace, and completes one-off prompts. Import it from `noura:plugin/ai@0.1.0`. Each call needs the `ai` capability; without it, the call throws `capability-not-declared` with `ai`.

Noura keeps the providers and their keys on this device, and no call returns a key. Setting up a provider is your say-so: Noura sends a request to it, with whatever workspace content the request carries, without asking first.

## Functions

- `providers()`: the providers you set up and turned on in the AI settings, on the AI plugin's page in Settings > Plugins. Each has an `id`, a `name`, a `kind`, such as `openai` or `ollama`, and the `model` it answers with.
- `chats()`: the workspace's chats, the one changed last first. Each has a `title`, the `revision` of its `chat.md` and a `retention`: `permanent` until you delete it, or `ephemeral`, which Noura moves to the trash 30 days after the chat started.
- `readChat(id)`: a chat and its messages, oldest first. A message has a `kind`, a `status` and its `content`: Markdown, or JSON text for a tool call or a tool result. `readChat` also reopens as `interrupted` any message that a crash or a quit left in progress, unless one of this session's runs still works in the chat.
- `createChat()`: a new chat titled `New chat`. Noura writes its files when its first message goes out, and `chats` lists it from then on. A chat whose first message never goes out leaves no file.
- `send(request)`: send a message in a chat to a provider, with the tools the model may ask to call, and get back a run. Noura writes your message and an empty answer to the chat before the request leaves this device. The answer then streams into the run. A chat answers one message at a time, so a second `send` to it fails while the first runs.
- `renameChat(id, title, expectedRevision)` and `setRetention(id, retention, expectedRevision)`: change a chat's title or how long Noura keeps it. Pass the `revision` you read. If someone changed `chat.md` since, the call throws `revision-conflict` and leaves the file as it is. A chat whose first message hasn't gone out can't change yet.
- `workspaceTools()`: the tools of the plugins on in the workspace, named `<plugin>__<tool>`, such as `tasks__create`, then Noura's note tools, to offer the model in `send` and `resume`. `noura__search_notes` searches the workspace's notes, `noura__list_notes` lists a folder and `noura__read` reads a note's Markdown. They only read, so `runTools` runs their calls without a prompt.
- `runTools(run)`: hand the tool calls of a completed run to Noura. Noura runs each call to a read-only tool you approved at once, asks you about each other call in its own prompt, runs the ones you allow and writes each result to the chat. The model then answers again in the same run. While Noura waits for you, the run shows as `waiting-for-approval`.
- `resume(chat, provider, tools)`: answer your last message in the chat again, as after a crash or a quit cut its answer off. Noura writes no new message of yours.
- `readRun(id)`: the run as it stands now, with the answer so far in `text`.
- `answerTools(run, results, tools)`: answer the tool calls of a completed run, one result per call, and stream the model's next answer into the same run.
- `stop(id)`: stop a run. The answer so far stays in the chat as a cancelled message.
- `webReady()`: whether the model may search the web and read pages. It returns `true` while Web search is on in Settings, as it is until you turn it off.
- `webSearch(query, maxResults)`: search the web and get each result's `title`, `url` and `snippet`. The `snippet` may be empty. Pass from 1 to 10 for `maxResults`, or `undefined` for 10. The query must be one the model asked for in a `web_search` call.
- `complete(request)`: send one prompt to a provider and get its answer, without a chat. Pass the provider's `id`, or `undefined` for your first provider, `instructions` for the model, the `prompt`, and `json: true` when the answer must be one JSON value, which Noura checks. The answer's `text` holds Markdown or the JSON text. Noura waits up to two minutes, and the wait doesn't count toward the call's deadline. A failure throws a `completion-error`: `refused` with an error, or `failed` with a `failure` whose `code` is, for example, `no_provider`, `provider_request_failed` or `invalid_json`.
- `webFetch(url)`: read the page at an `https` address and get its `text`, the `url` that answered after redirects, its `contentType` and whether Noura cut the text at its size limit (`truncated`). The address must be one the model asked for in a `web_fetch` call.

`readRun`, `answerTools`, `runTools` and `stop` reach only the plugin's own runs and every Orb's run. Another plugin's chat run is `not-found`.

## Reach the workspace's Orbs

An Orb is a named agent that lives in the workspace: `Orbs/<name>/<name>.md`, whose body holds its instructions and whose properties list its tools and triggers, beside its `Memory.md`, its `Heartbeat.md` checklist and a record of each run. Each Orb keeps one thread, a chat whose `orb` names it. An Orb runs the tools its file lists without asking, whether you wrote to it or a trigger started it, and Noura records each call in its thread and in the run's record. The [workspace format](../../workspace-format/v1.md#orbs) describes the files.

- `orbs()`: the default Orb, `orb_00000000000000000000000000`, which plain chats belong to, then the workspace's Orbs by title. Each has its `title`, the `revision` of its file, an `avatar` and a `color`, its `tools` and `triggers` as the file writes them, its `thread` once it has one, and a `state`: `idle`, `working`, `paused`, `held` while Noura holds the triggers after a while away, or `problem`, with `problem` naming the property that breaks the format.
- `createOrb(title)`: create an Orb in `Orbs/<title>/` with no instructions, tools or triggers, and an empty `Memory.md`. A taken name throws `already-exists`.
- `readOrb(id)`: the Orb, its thread and the thread's messages, as `readChat` returns them.
- `orbRuns(id, limit)`: the Orb's runs, the newest first. Each has what started it (`you`, `schedule` or `event`), its `trigger`, its `status` (`running`, `succeeded`, `failed`, `interrupted` or `cancelled`), when it `started` and `finished`, how many `toolCalls` it made, its `errorCode` and whether it was `quiet`: its answer was `HEARTBEAT_OK`.
- `sendToOrb(id, message)`: send your message to the Orb in its thread and get back a run, which `readRun` follows as it streams, runs its tool calls and answers again. An Orb answers one message at a time.
- `runOrb(id)`: run the Orb now with the checklist in its `Heartbeat.md`, as its schedule would.
- `updateOrb(id, changes, expectedRevision)`: change the Orb's name, instructions, avatar, color, provider, model, tools or triggers. An empty string clears a field. A change that breaks the format throws `invalid-property` and writes nothing.
- `setOrbPaused(id, paused, expectedRevision)`: pause the Orb's triggers, or let them fire again.
- `deleteOrb(id, expectedRevision)`: move the Orb's folder to the trash. Its thread stays a chat.
- `orbsHeld()` and `keepOrbsRunning(keep)`: whether Noura holds every Orb's triggers because you haven't used Noura in a week, and your answer: keep them running, so the schedules catch up, or pause every Orb that has triggers.

A `send` to an Orb's thread goes to the Orb, as `sendToOrb` sends it. `answerTools` and `runTools` refuse an Orb's run, since Noura runs its calls, and `resume` refuses an Orb's thread, whose runs Noura takes up by itself after a quit.

Each change takes the `revision` you read and throws `revision-conflict` when the file changed since. Plugins can't write Orbs or their run records through [`objects`](objects.md): Noura refuses, so no model tool can give an Orb more tools or triggers.

## Let the model use the workspace's tools

Pass `workspaceTools()` in `send`. When a run completes with tool calls, call `runTools`. You can't run another plugin's tool yourself. Noura runs a call to a tool that may change the workspace only after you choose Allow once in its prompt, unless you turned off Ask before the AI changes your workspace. A call to a read-only tool you approved runs at once. A result holds the tool's answer, `{"denied":true}` when you deny the call, close the prompt, stop the run or open another workspace, or `{"error":{"code","message"}}` with `tool-failed`, `tool-not-found` or `plugin-disabled`. If you turn off a plugin while a run uses its tools, the run ends as `interrupted` with `plugin-disabled`.

`runTools` runs only the workspace's tools, so it answers a `web_search` or `web_fetch` call with `tool-not-found`. Answer a turn of web calls yourself with `answerTools`, as the next section shows.

Each request starts with Noura's instructions for the model, then the body of the workspace's root `AGENTS.md` when it has one. When the chat outgrows the provider's context window, Noura asks the provider to summarize the earlier messages, writes the summary to the chat as a `context-summary` message and sends it in their place.

## Search the web for the model

Offer the model web tools in `send` and `answerTools` only while `webReady()` returns `true`. Name them `web_search`, with a `query` string argument, and `web_fetch`, with a `url` string argument. When a completed run lists a call to one of them, call `webSearch` or `webFetch`, then pass the answer back as that call's result with `answerTools`. Noura writes each call and its result to the chat.

Noura sends a search or a page read only to answer your model. One of your runs must have completed with a `web_search` call whose `query` matches, or a `web_fetch` call whose `url` matches, and still wait for `answerTools`. Any other call fails with `web_call_not_requested`, and nothing leaves the device.

Noura sends each web request for the plugin through its own boundary, so the plugin needs no `network` capability and opens no connection. Web search needs no key, and Noura asks nothing before each call. A search goes to the provider of the run that asked when that provider searches the web itself, such as OpenAI, Anthropic or DeepSeek, with the provider's key or your ChatGPT plan. Otherwise it goes to a keyless search service: Exa, Parallel or Tavily.

A web call that fails throws a `web-error`:

- `refused`: Noura refused the call as it refuses the interface's other calls, such as `capability-not-declared` with `ai`.
- `failed`: the call failed with a `failure`, whose `code` says why, such as `web_search_off`, `web_call_not_requested`, `web_search_rate_limited`, `web_url_not_https` or `web_url_unsafe_host`. Noura no longer returns `web_search_key_missing` or `web_search_key_rejected`. Its `message` holds Noura's own words for the model or for you.

Pass a failure back to the model as the call's result, so the chat goes on without the web. A failure never holds a key or what a search service or the site answered.

`webFetch` reads only HTML and plain text, up to 5 MiB. It follows up to three redirects and checks every address each host resolves to. It refuses local and private addresses before it connects, and it cuts the text at 1 MiB. Noura gives up on a page after 15 seconds, turning it into text included, and refuses a page whose elements nest more than 1,024 deep with `web_page_unreadable`.

## Example

This plugin adds a page where you ask a question of the first provider you set up. Its manifest declares `ai` for the questions and `views` for the page:

```toml
id = "example-ai"
name = "Ask"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "ai"

[[capabilities]]
name = "views"
```

`handleEvent` starts a chat for each question and sends it. `render` reads the run each time Noura draws the page, and Noura draws it again as text arrives:

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import {
	type Run,
	createChat,
	providers,
	readRun,
	send,
	stop,
} from 'noura:plugin/ai@0.1.0';
import type { Event, Node, NodeKind } from 'noura:plugin/ui@0.1.0';

/** The run of the last question you sent. */
let run: string | undefined;

function node(id: string, kind: NodeKind, children: number[] = []): Node {
	return { id, kind, children: new Uint32Array(children) };
}

function text(val: string): NodeKind {
	return { tag: 'text', val };
}

/** The answer so far, with a button to stop it while it runs. */
function answer(current: Run): Node[] {
	const stopButton = node('stop', { tag: 'button', val: 'Stop' });
	switch (current.status) {
		case 'failed':
			return [
				node('answer', text(current.failure?.message ?? 'The answer failed.')),
			];
		case 'streaming':
			return [
				node('answer', { tag: 'markdown', val: current.text }),
				stopButton,
			];
		default:
			return [node('answer', { tag: 'markdown', val: current.text })];
	}
}

export const view: ViewExports = {
	pages: () => [{ id: 'ask', title: 'Ask' }],

	render(): Node[] {
		const [provider] = providers();
		if (!provider) {
			return [
				node('root', { tag: 'panel', val: 'Ask' }, [1]),
				node(
					'none',
					text('Set up a provider in Settings > Plugins > AI, then ask here.'),
				),
			];
		}
		const shown = run === undefined ? [] : answer(readRun(run));
		return [
			node('root', { tag: 'panel', val: `Ask ${provider.name}` }, [
				1,
				...shown.map((_, index) => index + 3),
			]),
			node(
				'ask',
				{
					tag: 'form',
					val: { label: 'Ask', submit: 'Send', required: ['question'] },
				},
				[2],
			),
			node('question', {
				tag: 'input',
				val: {
					label: 'Question',
					value: { tag: 'text', val: '' },
					choices: [],
				},
			}),
			...shown,
		];
	},

	handleEvent(_page: string, event: Event) {
		if (event.tag === 'pressed' && event.val === 'stop' && run !== undefined) {
			stop(run);
		} else if (event.tag === 'submitted') {
			const question = event.val.fields.find(
				(field) => field.node === 'question',
			)?.value;
			const [provider] = providers();
			if (provider && question?.tag === 'text' && question.val.trim() !== '') {
				run = send({
					chat: createChat().id,
					provider: provider.id,
					message: question.val,
					tools: [],
				}).id;
			}
		}
	},
};
```

## Notes

- A run that fails before Noura writes your message has `messageWritten` set to `false`, so the plugin can give the message back to you.
- Noura writes the answer and its status to disk before the run shows as `completed`, `cancelled` or `failed`.
- A failed run's `failure` holds a stable `code`, such as `provider_request_failed`, and a message. It never holds the provider's own answer, its headers or a key.
- A chat is a folder of Markdown files in the workspace: `chat.md` and one file per message. A plugin with `workspace-read` reads them like other files, but only `ai` changes them.
- The mock host asks no provider. Pass `providers` to `createMockHost` to list some. A run there streams until the plugin stops it, and `complete` fails with `no_provider`.
- In the mock host, your plugin is the only one on, so `workspaceTools` returns your plugin's own tools, then Noura's note tools. No run there completes, so `runTools` and `resume` have nothing to do.
- The mock host has web search on, as Noura does, but no model there asks for a search. Its `webReady` returns `true`, and `webSearch` and `webFetch` fail with `web_call_not_requested`, as Noura's do for a query or address no model asked for.
