# Chat with AI providers

The `ai` interface sends your messages to the AI providers you set up in Noura, keeps each chat in the workspace, and completes one-off prompts. Import it from `noura:plugin/ai@0.1.0`, or from `noura:plugin/ai@0.1.1` for `orbLevel`, `setOrbLevel`, `chatFlow`, `attachTo`, `attachments`, `sendAlong` and `pendingMessages`. Each call needs the `ai` capability; without it, the call throws `capability-not-declared` with `ai`.

Noura keeps the providers and their keys on this device, and no call returns a key. Setting up a provider is your say-so: Noura sends a request to it, with whatever workspace content the request carries, without asking first.

## Functions

- `providers()`: the providers you set up and turned on in the AI settings, on the page of Orbs or Chat in Settings > Plugins. Each has an `id`, a `name`, a `kind`, such as `openai` or `ollama`, and the `model` it answers with.
- `chats()`: the workspace's chats, the one changed last first. Each has a `title`, the `revision` of its `chat.md` and a `retention`: `permanent` until you delete it, or `ephemeral`, which Noura moves to the trash 30 days after the chat started.
- `readChat(id)`: a chat and its messages, oldest first. A message has a `kind`, a `status` and its `content`: Markdown, or JSON text for a tool call or a tool result. `readChat` also reopens as `interrupted` any message that a crash or a quit left in progress, unless one of this session's runs still works in the chat.
- `chatFlow(chat, locale)`: the chat as Noura shows it, oldest first. An item is a `message`, the ID of one `readChat` returns; an `answer`, the last message with text of a turn no run works on anymore; or `steps`, one line for the thoughts and tool calls between two messages, in Noura's words for `locale`, such as `Ran 2 commands · Read 3 files`. An Orb's chat leaves out what started a run that nobody typed, such as a schedule's message, which `readChat` still returns. An `answer` has the `message` ID and its `details`: the model, how long the run worked and when it finished, such as `Claude Opus 5.6 · 42 s · 14:05`. Noura leaves out what it doesn't know, so `details` can be empty. Draw them as the message's last child, a `text` node, and Noura shows Copy under the answer. The line's `steps` hold what it opens on. Each has its own words and `state`, the ID of the message with the call's `result`, or the model's `thought` in Markdown. While a run works in the chat, the last item says what it does now, such as `Thinking`, and its `state` is `running`, or `waiting` when it waits for you. Noura keeps thoughts in memory only, so a chat you read after a restart has none.
- `createChat()`: a new chat titled `New chat`. Noura writes its files when its first message goes out, and `chats` lists it from then on. A chat whose first message never goes out leaves no file.
- `send(request)`: send a message in a chat to a provider and get back a run. Noura writes your message and an empty answer to the chat before the request leaves this device. The answer then streams into the run, and Noura runs each tool call the model asks for and asks the model again, until it answers without a call. Noura picks the tools, as [Let the model use the workspace's tools](#let-the-model-use-the-workspaces-tools) describes; the request's `tools` must be well formed and are otherwise ignored. A chat answers one message at a time, so a second `send` to it fails while the first runs.
- `sendAlong(request)` and `pendingMessages(chat)`: send a message while a run works in the chat, and list the ones the model hasn't read yet, as [Send while a run works](#send-while-a-run-works) describes.
- `attachTo(composer, to)` and `attachments(to)`: let files be attached in a composer, and list them, as [Attach files](#attach-files) describes.
- `renameChat(id, title, expectedRevision)` and `setRetention(id, retention, expectedRevision)`: change a chat's title or how long Noura keeps it. Pass the `revision` you read. If someone changed `chat.md` since, the call throws `revision-conflict` and leaves the file as it is. A chat whose first message hasn't gone out can't change yet.
- `workspaceTools()`: Noura's note tools. The tools of plugins aren't in the list, since a run looks them up when it needs them. `noura__search_notes` searches the workspace's notes, `noura__list_notes` lists a folder and `noura__read` reads a note's Markdown.
- `runTools(run)`: throws `failed`, since Noura runs every run's tool calls itself.
- `resume(chat, provider, tools)`: answer your last message in the chat again, as after a crash or a quit cut its answer off. Noura writes no new message of yours.
- `readRun(id)`: the run as it stands now, with the answer so far in `text`.
- `answerTools(run, results, tools)`: throws `failed`, as `runTools` does.
- `stop(id)`: stop a run. The answer so far stays in the chat as a cancelled message.
- `webReady()`: whether the model may search the web and read pages. It returns `true` while Web search is on in Settings, as it is until you turn it off.
- `webSearch(query, maxResults)` and `webFetch(url)`: throw a `web-error`, as [Search the web](#search-the-web) describes.
- `complete(request)`: send one prompt to a provider and get its answer, without a chat. Pass the provider's `id`, or `undefined` for your first provider, `instructions` for the model, the `prompt`, and `json: true` when the answer must be one JSON value, which Noura checks. The answer's `text` holds Markdown or the JSON text. Noura waits up to two minutes, and the wait doesn't count toward the call's deadline. A failure throws a `completion-error`: `refused` with an error, or `failed` with a `failure` whose `code` is, for example, `no_provider`, `provider_request_failed` or `invalid_json`.
`readRun` and `stop` reach only the plugin's own runs and every Orb's run. Another plugin's chat run is `not-found`.

## Attach files

A plugin never picks, reads or copies a file for a message. It names the composer that takes files, and Noura does the rest: it draws the button that attaches files and what's attached, and takes the files you drop or paste.

- `attachTo(composer, to)`: the composer with this node ID attaches files to the next message to `to`. Call it each time you draw the composer. Pass a chat's or an Orb's ID. For a chat you haven't created yet, and for `startRun` with the default Orb, pass `orb_00000000000000000000000000`. What's attached there stays when `createChat` gives the chat its ID.
- `attachments(to)`: the files attached to the next message to `to`, in the order they were added. Each has a `name`, a `kind`, which is `image`, `pdf`, `markdown` or `other`, and a `size` in bytes. Noura draws the plugin's views again when they change. Another plugin's composers have their own.

`send`, `sendAlong`, `sendToOrb` and `startRun` add the attached files to the message as links and accept an empty message while there are any. Noura copies a file from outside the workspace into the chat's folder at that moment, and links a file that's already in the workspace where it is. When a file is gone or can't be copied, the call throws `failed` with a sentence that names it, nothing is written, and the files stay attached. They also stay when the run says `messageWritten` is `false`.

A sent message holds its files as `![[…]]` links in its Markdown. Draw it as a `message` node, and Noura draws the files.

## Send while a run works

`sendAlong(request)` does what `send` does when no run works in the chat. When one does, Noura adds the message to that run instead of refusing it, and returns the run. The chat's files hold the message at once. The model reads it before the run's next answer, after the results of the calls the run is making, and several messages go together in the order you sent them. When the run ends first, whether it finished, failed or was stopped, Noura starts a new run to answer them.

A message sent while the run waits for an approval doesn't answer the approval. One sent after a run asked a question answers the question.

- `pendingMessages(chat)`: the IDs of the messages the model hasn't read yet, oldest first. `readChat` lists them last.

A composer you named with `attachTo` sends while its `stop` is set: it shows the stop button alone while it's empty, and beside the send button while it holds text or files. Any other composer sends nothing until you clear `stop`. Escape presses the stop button in both. Set `detail` on a `message` node of yours to dim it and show a word beside it, such as Pending for a message `pendingMessages` lists.

## Reach the workspace's Orbs

An Orb is a named agent that lives in the workspace: `Orbs/<name>/<name>.md`, whose body holds its instructions and whose properties list its tools and triggers, beside its `Memory.md`, its `Heartbeat.md` checklist and a record of each run. Each Orb keeps one thread, a chat whose `orb` names it. An Orb runs the tools its file lists without asking, whether you wrote to it or a trigger started it, and Noura records each call in its thread and in the run's record. It runs only while a [grant](../../workspace-format/v1.md#grants) that one of your devices signed allows what its file asks for. The [workspace format](../../workspace-format/v1.md#orbs) describes the files.

- `orbs()`: the default Orb, `orb_00000000000000000000000000`, which plain chats belong to, then the workspace's Orbs by title. Each has its `title`, the `revision` of its file, an `avatar` and a `color`, its `tools` and `triggers` as the file writes them, its `thread` once it has one, and a `state`: `idle`, `working`, `paused`, `held` while Noura holds the triggers after a while away, `problem`, with `problem` naming the property that breaks the format, or `review`, with `problem` saying in one sentence why no grant allows it.
- `orbLevel(id)`: how hard the Orb's model reasons, as you chose it: `off`, `low`, `medium`, `high`, `extra-high`, `max`, or none for the model's own default.
- `setOrbLevel(id, level, expectedRevision)`: change that level, or clear it. The `effort` of an Orb and of `updateOrb` comes from the first version of this interface and ends at `high`, so an Orb set higher reads as `high` there, and sending `high` back leaves it as it is.
- `createOrb(title)`: create an Orb in `Orbs/<title>/` with no instructions or triggers, Noura's tools, code and a browser across the whole workspace, and an empty `Memory.md`. This device signs its grant. A taken name throws `already-exists`.
- `readOrb(id)`: the Orb, its thread and the thread's messages, as `readChat` returns them.
- `orbRuns(id, limit)`: the Orb's runs, the newest first. Each has its `thread`, a `title` from the first line of the message that started it (or none for a trigger's run), what started it (`you`, `schedule` or `event`), its `trigger`, its `status` (`running`, `succeeded`, `failed`, `interrupted` or `cancelled`; a record that says `waiting` reads as `interrupted`), Noura's `statusLabel` such as `Running`, `Waiting for you`, `Done`, `Nothing new`, `Stopped` or `Failed`, its `place` where it runs or ran, when it `started` and `finished`, its `duration` such as `14 min`, how many `changedFiles` and `sources` it has, how many `toolCalls` it made, its `errorCode` and whether it was `quiet`: its answer was `HEARTBEAT_OK`.
- `sendToOrb(id, message)`: send your message to the Orb in its thread and get back a run, which `readRun` follows as it streams, runs its tool calls and answers again. An Orb answers one message at a time.
- `runOrb(id)`: run the Orb now with the checklist in its `Heartbeat.md`, as its schedule would.
- `updateOrb(id, changes, expectedRevision)`: change the Orb's name, instructions, avatar, color, provider, model, tools or triggers. An empty string clears a field. A change that breaks the format throws `invalid-property` and writes nothing. A change that asks for more than the Orb's grant allows, such as a new tool or trigger, is written, and the Orb waits in `review` until you approve it on Noura's sheet: call `reviewOrb` to open it. Only the switches Noura draws widen an Orb without that sheet. A new provider from the ones you set up signs without asking, as the Orb panel's model menu needs, unless an Orb's run made the call. Narrowing, and changes to the name, instructions, avatar, color, model and effort, need no approval.
- `reviewOrb(id)`: open Noura's sheet that shows why an Orb in `review` is paused and what changed, with Keep paused and Approve. Only that sheet approves an Orb.
- `setOrbPaused(id, paused, expectedRevision)`: pause the Orb's triggers, or let them fire again.
- `deleteOrb(id, expectedRevision)`: move the Orb's folder to the trash. Its thread stays a chat.
- `orbsHeld()` and `keepOrbsRunning(keep)`: whether Noura holds every Orb's triggers because you haven't used Noura in a week, and your answer: keep them running, so the schedules catch up, or pause every Orb that has triggers.
- `home()`: what Orbs Home shows. Place Waiting for you on the page with a `host` node of kind `waiting` (see [`ui`](ui.md#parts-noura-draws)): Noura draws what waits and answers its buttons itself. `firstRun` is true until the workspace's first run starts, and `needsProvider` while no provider is set up. `waiting` counts what waits for you: tool calls Noura asks you about, Orbs in `review` and runs that reached a limit. `places` lists where a run can start, this device first, with the `id` `this-device` and a `name` such as `This Mac`, and `composerPlace` is the place the composer's chip points at now. `running` lists the runs under way and `done` the runs that ended in the last seven days, the newest first. Each row has its run's `id`, `orb` and `thread`, a `title` from the first line of the message that started it, a `status`, Noura's `statusLabel` for it, such as `Running`, `Done` or `Nothing new`, the `step` it takes now, such as `Reading twilio.com/pricing`, its `place`, `started`, `finished`, `duration`, `changedFiles` and `sources`. `scheduled` lists every Orb's schedule triggers by their next time: its `orb`, its `words` in plain words, its `next` in RFC 3339, the `nextDay` in words such as `Tomorrow`, whether it is `paused`, and its `trigger` as the Orb's file writes it. `suggested` lists up to three visible suggestions from `Orbs/Suggested.md`, `suggestedMore` says more exist, and `suggestionProblem` says why the file can't be read when it can't.
- `startRun(orb, message, place)`: start a run of the Orb at one of `home`'s places. For the default Orb, the message starts a new plain chat; for any other Orb, it goes to the Orb's thread, as `sendToOrb` sends it. The run's record names this device as its executor, and the first run you start asks for permission to notify you, on macOS. A place `home` doesn't list throws `not-found`.
- `signInWithChatgpt()`: open the browser on ChatGPT's sign-in, as Continue with ChatGPT does in Settings.
- `readRunView(run)`: what a run's view shows now: its `row`, its `thread` with your messages, the Orb's messages and one `step` per tool call in Noura's words, the `line`s a move or takeover added, its `plan` items as `done`, `now` or `todo` with the plan's path, whether it `hasBrowser`, the `files` it created, edited or deleted with a `kind` of `new`, `edited` or `deleted`, the `sources` it searched or read with title, URL and host, whether `canStop` and `canContinue`, whether `canUndo` on this device, whether it was `undone`, and the files an undo `kept`. A step's `input` and `output` are JSON text; the text typed into a browser field is hidden.
- `suggestions()`: all visible suggestions from `Orbs/Suggested.md`, the hidden ones left out, for Show all.
- `startSuggestion(id)`: start the default Orb with the suggestion's title and reason as the message, and remove its item from `Orbs/Suggested.md`. Throws `not-found` for a hidden or missing title and `failed` without a model.
- `hideSuggestion(id)`: move the suggestion's title to `hidden` in `Orbs/Suggested.md` and remove its item.
- `createOrbFromRequest(request, schedule)`: make an Orb named after `request`, with `request` as its instructions and `schedule` as its trigger, as Repeat does. `schedule` takes the words Add trigger takes, such as `every weekday at 8` or `every day at 9:00`; Noura writes it as `schedule <cron pattern>`. The grant is signed silently, no run starts now and a name that exists throws `already-exists`.
- `suggestionsDue()`: note that Orbs Home drew, so once a day with Suggestions on and a model chosen Noura asks the default provider for up to five suggestions and writes them to `Orbs/Suggested.md` through the write tool. A malformed file isn't rewritten.
- `toolAsk(name, arguments)`: what a call asks to do while it waits for approval or once you denied it: a plugin manifest's `ask` words with the call's JSON `arguments` filled in, or `Use Plugin: tool` without them, and Noura's own words for its tools.
- `toolStep(name, arguments, output, done)`: the words a run step shows for the tool `name` with the call's JSON `arguments` and its `output` when done: Noura's own words for `noura__` tools, a plugin manifest's `ask`, `doing` and `done` words (see [`tools`](tools.md#words-noura-shows)), or `Using Plugin: tool` / `Used Plugin: tool` without them.

A `send` to an Orb's thread goes to the Orb, as `sendToOrb` sends it. `resume` refuses an Orb's thread, whose runs Noura takes up by itself after a quit. Noura takes up a plain chat's run after a quit too, and `resume` answers your last message again only once Noura couldn't.

## Undo a run

Each run's record lists the files its tool calls created, edited or deleted, and the device that ran it keeps what each change replaced.

- `chatRuns(chat)`: the runs in a chat or an Orb's thread, the oldest first. Each has its `status`, its `lastMessage` in the chat, under which the page shows it, how many `changes` it made, whether it `canUndo` on this device now, whether it was `undone`, and the files the undo `kept`.
- `undoRun(run)`: reverse the run's changes, the newest first, and return the run as `chatRuns` lists it. A file that changed after the run stays as it is and shows in `kept`. Undoing a run again changes nothing. It throws `failed` while the run runs, when a line of its record breaks the format, and once this device no longer keeps the run's undo copies, which it drops 30 days after the run's last change.

Each change takes the `revision` you read and throws `revision-conflict` when the file changed since. Plugins can't write Orbs or their run records through [`objects`](objects.md): Noura refuses, so no model tool can give an Orb more tools or triggers.

## Check why a run failed

A failure holds a `code` and a `message`. Compare the `code`, such as `provider_request_failed`, which stays the same in every language. Show the `message` as it is, and never compare it: Noura words it in the display language.

## Let the model use the workspace's tools

A plain chat lets the model use every tool of the plugins on in the workspace, which it [looks up when it needs them](tools.md#notes). It also offers Noura's note tools and, while `webReady()` returns `true`, Noura's web tools. Noura runs each call itself, one answer's read-only calls side by side and the others in the model's order, writes each call and its result to the chat, and asks the model again. A call whose class asks, as [the tools interface](tools.md#say-what-each-tool-does) describes, runs only after you allow it on the approval sheet; meanwhile the run shows as `waiting-for-approval`. A plain chat starts in Auto mode, where a change you can undo runs at once, and asks before such changes too while you turned on Ask before the AI changes your workspace. A read-only call runs at once. A result holds the tool's answer, `{"denied":true}` when you deny the call, close the sheet, stop the run or open another workspace, or `{"error":{"code","message"}}` with `tool-failed`, `tool-not-found` or `plugin-disabled`. If you turn off a plugin, the runs it sent end as `interrupted` with `plugin-disabled`, and other runs lose its tools. A run that reaches one of its budgets, such as 50 answers or 3 calls you deny in a row, ends as `interrupted` with a failure code that starts with `run_limit_` and a message that says what ran out, and its record says `waiting`. `resume` on its chat lets it continue with another budget. An Orb's run whose file came to ask for more than its grant while it ran ends as `interrupted` with `orb_review`, and each call of that step returns `{"error":{"code":"orb_review",…}}` without running.

Each request starts with Noura's instructions for the model, then the body of the workspace's root `AGENTS.md` when it has one. When the chat outgrows the provider's context window, Noura asks the provider to summarize the earlier messages, writes the summary to the chat as a `context-summary` message and sends it in their place.

## Search the web

Noura's web tools, `noura__web_search` and `noura__web_fetch`, search the web and read pages for any run while web search is on, without a prompt. Web search needs no key. A search goes to the run's provider when that provider searches the web itself, such as OpenAI, Anthropic or DeepSeek, with its key or your ChatGPT plan, and otherwise to a keyless search service: Exa, Parallel or Tavily. A failed search or page read answers the model with its code, such as `web_search_rate_limited` or `web_url_unsafe_host`, and Noura's own words, so the chat goes on without the web. A failure never holds a key or what a search service or the site answered.

A plugin's own `webSearch` and `webFetch` answer no call of a model's, since Noura runs every run's web calls, so nothing leaves the device and they throw a `web-error`:

- `refused`: Noura refused the call as it refuses the interface's other calls, such as `capability-not-declared` with `ai`.
- `failed`: the call failed with a `failure`, whose `code` is `web_search_off` while web search is off, and `web_call_not_requested` otherwise.

Each page read takes only HTML and plain text, up to 5 MiB. It follows up to three redirects and checks every address each host resolves to. It refuses local and private addresses before it connects, and it cuts the text at 1 MiB. Noura gives up on a page after 15 seconds.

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
import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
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
- In the mock host, your plugin is the only one on, and `workspaceTools` returns its tools, then Noura's note tools. No run there completes, so `resume` has nothing to do.
- The mock host has web search on, as Noura does. Its `webReady` returns `true`, and `webSearch` and `webFetch` fail with `web_call_not_requested`, as Noura's do.
