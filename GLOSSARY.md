# Noura

Noura is a local-first workspace for humans and AI. Your work lives in ordinary files, and plugins add the features each workspace needs.

## Language

**Kernel**: The always-on part of Noura that plugins build on: files, the file tree and file viewers, the editor, search, the Inbox, settings, sync, speech, the AI service that runs chats and Orbs, MCP and the plugin system. _Avoid_: core, platform

**Plugin**: A package that adds object types, views, commands or AI tools to a workspace through the public plugin API. Some plugins ship with Noura and others are added later, but every plugin runs in a sandbox and gets only the capabilities it declares. _Avoid_: module, extension, add-on, built-in plugin

**Capability**: A permission a plugin declares, such as reading the workspace or calling a network host, that you approve when you install the plugin. For a plugin the AI built, the run's access level can grant it instead. _Avoid_: permission scope

**Plugin settings**: The choices a plugin keeps through Noura, such as the calendars you hid. The workspace's sync with it, and this device's serve every workspace you open on the device. _Avoid_: preferences, plugin data

**Title**: The name of a note, task or project, which is its file name without the extension. A heading inside the file is ordinary text. _Avoid_: heading

**Link**: A reference from one file to another by its title, written `[[Title]]` in a body or a property. Noura keeps it pointing at the same file when that file moves or gets a new title. _Avoid_: wikilink, reference ID

**Backlink**: A link to a file from another file, as the file it leads to sees it. _Avoid_: inbound link, linked mention, reference

**Alias**: Another name for a file, listed in its `aliases` property. Typing `[[` offers aliases, and unlinked mentions match them. A link still names the file by its title, with the alias as its label. _Avoid_: nickname, synonym

**Unlinked mention**: Text in another file that names a file by its title or an alias without linking to it. _Avoid_: mention, suggestion

**Series**: A task or event that repeats. One file holds all of its dates. _Avoid_: recurring item, recurrence, template

**Original date**: The date a series' rule gives, which names one of its dates even after you move or delete that one. _Avoid_: occurrence ID, instance

**Graph**: The plugin that shows the workspace's files as dots and the links between them as lines. _Avoid_: map, network, mind map

### Chat and Orbs

**Chat**: The plugin for interactive conversations you start and drive directly with an AI provider. On desktop it can also use workspace tools, web search, sandboxed commands, and a browser. _Avoid_: assistant, AI tab

**Orb**: A named AI agent that lives in the workspace as a file, with your instructions, what it may do, its memory and its triggers. _Avoid_: agent, bot, assistant

**Grant**: Your consent to what an Orb may do, signed by one of your devices and kept in the workspace. An Orb runs only while its file asks for no more than a grant from your account allows. _Avoid_: permission, approval, authorization

**Review**: The state of an Orb whose file asks for more than any grant of yours allows. It runs nothing until you approve it again. _Avoid_: paused for approval, quarantine

**Thread**: An Orb's one ongoing conversation, a chat that every run of the Orb adds to. _Avoid_: session, conversation

**Run**: One answer of a chat or an Orb, from the message that starts it to its last tool call, with a record in the Orb's folder or beside the chat. One loop in the kernel drives every run. _Avoid_: job, task, execution

**Trigger**: What starts an Orb's run without you: a schedule, or an event a plugin tells Noura about. _Avoid_: routine, automation, hook

**Memory**: The note beside an Orb that holds what it keeps from one run to the next. _Avoid_: knowledge, context

**Default Orb**: The internal handle without a file that plain chats belong to. It isn't shown as an Orb in the Orbs list, and it asks before each tool call that may change the workspace unless you turn asking off. _Avoid_: main chat, Noura agent

**Skill**: A folder in `.agents/skills` whose `SKILL.md` names and describes instructions an Orb follows when a task matches, the format other AI tools share. It reaches a run only after you turn it on under Settings > Plugins > Orbs. _Avoid_: plugin, recipe, prompt

**Effort**: How hard a chat's or an Orb's model reasons before it answers: Off, Low, Medium or High. Noura sends it in each provider's own terms. _Avoid_: thinking budget, reasoning level

### Speech

**Speech**: The part of the kernel that records your microphone and system audio and turns speech into text with models stored on your device. _Avoid_: STT, voice engine

**Dictation**: The plugin that turns what you say into text and pastes it into the app you're typing in, anywhere on your computer. _Avoid_: voice typing, push-to-talk

**Transcription**: The plugin that records a meeting, a call or a lecture, and the object it saves for each recording, holding your notes and its Summary. _Avoid_: meeting, conversation, recording, session

**Transcript**: The word-for-word text of a Transcription, with who spoke and when. _Avoid_: transcription text, captions

**Summary**: The AI-written account of a Transcription that Noura adds below your notes, ending with its next steps. _Avoid_: résumé, enhanced notes, minutes
