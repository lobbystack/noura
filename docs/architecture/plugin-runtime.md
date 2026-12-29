# Plugin runtime architecture

Noura's tasks, projects, calendar and AI features are first-party plugins. They build to WebAssembly components against the same `noura:plugin` interface as third-party plugins, and they run under the same capability checks. This page describes how the desktop app loads and checks them. To write a plugin, read the [TypeScript author guide](../plugins/README.md) or the [Rust author guide](../plugins/rust.md).

```text
crates/app-ui        draws plugin views with the widget kit
   │
crates/app-core      plugin service: installs, approvals, enabled list, one thread per plugin
   │
crates/plugin-host   Wasmtime: compiles, starts and checks each call
   │
plugin component     built against crates/plugin-sdk/wit/plugin.wit
```

## Load and run a plugin

A plugin is a folder that holds `plugin.toml` and a WebAssembly component. You install one from a folder, which is the dev mode that reloads each new build, or from a release on GitHub, or Noura's AI [builds and installs one](#plugins-the-ai-builds). `crates/plugin-host` compiles the component on your device and starts it with the capabilities it was granted.

Each call runs under these limits:

- **Memory**: 256 MiB per plugin
- **Time**: 1 second of the plugin's own work, and 120 seconds in all
- **Imports**: only `noura:plugin` interfaces. WASI imports trap, so a plugin gets no filesystem or sockets of its own.
- **Failures**: a failed call restarts the plugin's store, and three failures in a short window stop the plugin until Noura restarts

`crates/app-core` runs each plugin's calls on a thread of its own, so a plugin that loops or crashes never holds up a window. Noura makes eight plugins, which live in `crates/plugins/`. `calendar` and `tasks` ship inside the app. `chat`, `dictation`, `graph`, `orbs`, `projects` and `transcription` [download when you add them](#plugins-that-download). All eight are vouched for by the same signed app as the kernel, so Noura approves every capability they declare and shows no screen. Each new build of Noura updates them and approves what they add, while a capability you revoked stays revoked. Noura reads the two inside the app once, at launch, because `apt` and `dnf` replace those files while it runs. A debug build also watches them, so it reloads each one you build. A plugin you install from a folder or from GitHub asks for your approval first, and asks again when a new build adds a capability or a read-only tool.

## Compile away from the windows

Noura never compiles, loads or starts a plugin on a window's thread, or while it holds the plugin service's lock, which windows wait for. Debug builds panic when code breaks this rule. Every compile uses half the cores, so windows keep the rest.

Turning a plugin on loads its compiled code on a thread of its own, or compiles it again when that code is missing. An install or an update compiles the new build and writes it whole to a work folder in the library. The next poll renames the folder into place and swaps the running plugin. The plugin's row shows a progress bar while its build installs, or once a load takes longer than 150 ms.

A plugin has one load and one build on its way at most, and these rules decide what happens to a finished one:

- Turning the plugin off or opening another workspace drops its load. Removing it drops its build too
- A newer build of the plugin replaces one that is on its way. A second install from the dialog is refused until the first is in place
- An update you approved installs only while that same build still waits in the plugin's row
- A build or a load that fails leaves the version that runs as it is
- A dropped build removes its work folder. If Noura quits first, the next launch removes it

`crates/app-core/src/plugins/preparing.rs` holds this.

## Plugins that download

`crates/app-core/src/plugins/downloads.rs` fetches `<id>.noura-plugin.zip` from the GitHub release of the exact version that runs. The app carries each file's size and SHA-256, fixed when it was built, and checks both before it opens the archive. A file that matches gets the same approvals as a plugin inside the app. Any other file is refused, whoever published it. No server of Noura's takes part and no account is needed.

The app downloads one of these plugins in three cases:

- You add it in Settings > Plugins or choose it in the welcome dialog.
- It's on in the open workspace, and this device lacks it. Noura Sync leaves `.noura/workspace.yaml` out, so this happens with a folder that came from another computer some other way, such as Git or a shared drive, and with a choice made offline. A plugin you removed from this device stays away until you add it again.
- It's on in the open workspace, and this device has the build of another version of Noura.

The MCP server never downloads one. A download that can't reach GitHub is tried again after 1, 5, 15 and 60 minutes. The workspace, the other plugins and an earlier build of the same plugin keep running meanwhile.

The code lands in the plugin library in the app data, outside the app, so an update of Noura never takes it away. One download serves every workspace on the device, and works offline from then on. Before Noura restarts for an update, it fetches the files the new version expects. Removing a plugin deletes its code and approvals from the device and leaves `enabled_plugins` and every workspace file alone.

## Turn plugins on and off

`enabled_plugins` in `.noura/workspace.yaml` lists the plugins a workspace turns on. A new one starts with `DEFAULT_PLUGINS` in `crates/local-core/src/engine.rs`, which are Calendar and Tasks, unless you chose others in the welcome dialog. When you open a workspace, `app-core` stops every running plugin, then starts each enabled plugin that this device installed and approved. A plugin that the workspace enables but this device lacks appears in Settings > Plugins and runs nothing, unless it's one of the six that Noura [downloads](#plugins-that-download).

Turning a plugin on or off in Settings writes `enabled_plugins` through the engine's revision-checked `manifest_update`, then starts or stops the plugin. The engine adopts an outside edit of the manifest and emits `workspace:manifest-updated`. Running plugins change only when you open a workspace, turn a plugin on or off, or install or update one. A tool call checks the manifest again and refuses to run a plugin the workspace turned off.

Uninstalling a plugin removes its code and approvals from the device and leaves the workspace's `enabled_plugins` alone. A plugin the AI built also leaves `enabled_plugins`, because only this device had its code.

## Capabilities

`plugin.toml` declares capabilities as `[[capabilities]]` tables. The names are `workspace-read`, `views`, `object-types`, `network` with `hosts`, `commands` with optional `targets`, `inbox-sections`, `settings`, `tools`, `ai`, `speech`, `global-shortcuts` with `shortcuts`, `paste`, `menu-bar-items`, `notifications` and `events` with `events`. The [author guide](../plugins/README.md#declare-what-the-plugin-needs) says what each one allows.

You approve each capability, network host, command target and read-only tool when you install a plugin, and the install dialog lists them before any code runs. Approvals live in this device's app data, never in workspace files, so a workspace that lists a plugin runs none of its code on a device where you haven't approved it. An update that asks for more waits for your approval, and you can revoke any grant in Settings > Plugins.

The `tools` capability's `read-only` list names the tools that run in a chat without asking. Noura reads that list from what you approved, not from the manifest, so a tool the manifest claims and you never approved asks like any other. An update that adds a tool to the list waits for your approval, and the review names the tool. An update that removes one installs without asking and drops its approval, so a later build that adds it back asks again.

`plugin-host` checks the grant on every import a plugin calls and before Noura calls one of the plugin's exports. A call without a grant fails with `capability-not-declared` and names the capability. The `objects` interface also reaches only the object types the plugin registered.

## Plugins the AI builds

A chat, or an Orb with `code: true` whose `tools` cover `install_plugin`, builds a plugin in its scratch folder and calls `install_plugin` with that folder. The plugin is on and running when the call returns. `ai/plugin_builds.rs` holds the tool and `plugins/built.rs` the install.

### When it asks

The access level and who started the run decide:

| Access level | A run you started | Any other run |
|---|---|---|
| Auto | Installs | Follows the next table |
| Ask first | Asks before each install and update | Asks before each install and update |
| Full access | Installs | Installs |

In Auto, a run you started never asks, whatever the plugin can reach, however you limited its Orb and whatever the chat read before. You had the AI build the plugin, so Noura shows you [what it can do](#what-the-chat-shows) once it's in. The checks below still refuse a build in every run.

#### Runs you started

A run is yours when you started it by sending a message in Chat or to an Orb on this device. `ai/yours.rs` keeps the IDs of those runs, and of the messages you send while a run works, in `your-runs.json` in the app data. No plugin and no sandboxed command can write there. The run's record must also say `started_by: you`. The record alone isn't enough, because it's a workspace file. A run missing from the list, or with a record that's missing or unreadable, isn't yours.

| Run | Yours |
|---|---|
| A schedule, a trigger or a heartbeat started it, also in a thread you write in | No |
| Another Orb's run set it off | No |
| **Run now** or a suggestion started it. The words come from a file or from the AI | No |
| A plugin other than Chat and Orbs sent its message, also when an app connected over MCP called that plugin | No |
| Yours, taken up on this device after a quit, or after you press Continue | Yes |
| Yours, but it waited in a queue for a device, or another device ran part of it | No |
| Not yours, and you wrote to it or answered its question | No |
| Yours, and another plugin wrote to it or answered its question | Not from then on |
| It answers messages that waited when the run before it ended | Yes, if you sent every one of them |
| `resume`, which answers your last message again | Yes, if Chat or Orbs called it and the run that answered that message was yours |

The list keeps the last 500 runs and 500 messages.

#### Runs you didn't start

For a run you didn't start, everything the plugin could do after the install counts, not only what the build adds:

| The plugin could then | Auto |
|---|---|
| Show pages and settings, offer tools, notify you, keep its own objects, read the workspace, run commands of Tasks and Projects | Installs |
| Use `network`, `ai`, `speech`, `paste` or commands of any other plugin | Asks |

Asking comes before the install, not before the code runs. Noura starts each build once without permissions to check it, at every access level, Ask first included.

An update follows the same table, because it replaces the code behind what you allowed. The run that got your yes installs the plugin again without a question while the permissions stay exactly the same and the run took in nothing [untrusted](ai-runtime.md#tainted-runs-and-labels), before your yes or after it. Only here, what earlier runs in the chat took in counts too, and so does a run whose record can't be read. An attached file, image or note counts as it does for any run: once a run reads or sends it, when it came from outside the workspace or another member last edited it. A command still running that reached the network counts as untrusted, and so does what a build says when it fails with its permissions.

It also asks when:

- the Orb's `reads` are limited and the plugin would read the whole workspace
- the Orb's `reads` or `writes` are limited and the plugin would keep its own objects or run commands of Tasks or Projects. An Orb without `writes` may change nothing, so it counts as limited
- the workspace syncs and has folders only some members can read, and the plugin would both read and write files. It could copy private text to where the others read it. A command of another plugin counts as both, those of Tasks and Projects included
- the workspace already has files of an object type the plugin would take over. The question says how many

The question's title names what's new, and the lines under it name the rest of what the plugin can reach, read and change. It offers Allow once, for the build with that digest. It waits like any other approval and shows in Waiting for you, so the run waits there until you answer.

### What the chat shows

An install or update has a line of its own in the chat, such as `Added Sun times`, outside the groups of other steps. Under it, a second line says where the plugin reaches: `Reads your notes. Connects to api.sunrise-sunset.org.` An update names only what it added, after `New:`. A plugin that keeps to its own pages, settings and objects, or whose only reach is your AI providers, gets no second line.

`install_plugin` puts the facts in the `can_do` field of its result, and `ai/can_do.rs` words them in the language of the page. The only text from the plugin is its name, its hosts and the IDs of plugins whose commands it runs. There's nothing to click on the second line. **Undo run** stays with the answer.

### What it checks before it installs

Right before the install, with the plugins locked, Noura checks again that the run is live, that its workspace is open, that you still approve the Orb and that its access level is the same. If you revoked something or another build went in while the question waited, nothing installs. One run at a time installs a plugin.

### How Noura tries a build

`install_plugin` takes `actions`, what a person would do on the plugin's pages, such as typing in a box or ticking an item. Before the install, `plugins/trial.rs` starts the build in an empty workspace in a temporary folder, does those actions, and draws every page after each one. An error stops the install, and the AI gets the action, the plugin's own error and what the page showed just before. When all of it works, the result's `shows` field holds what the pages say, and `changed_nothing` the actions after which nothing looked different.

The trial starts after any question, because it runs the build with its permissions: a build with `network` reaches its hosts. It has no AI, speech, shortcuts, paste or other plugins, shows no notification, and never sees the open workspace. Once a build sends a request, what its trial shows or says makes the run [tainted](ai-runtime.md#tainted-runs-and-labels), as a failed start does.

Noura also reads `src/plugin.js` for functions the engine lacks, such as `setTimeout`, and refuses the build with their names and lines. A run gets six failed installs.

After the install, a page that fails shows the plugin's own error. For a plugin the AI built, **Fix it** opens its chat with the error in the message box. You send it yourself.

### What a build can't do

These hold in every run, yours included:

| A build can't | Because |
|---|---|
| Name a tool `read-only`, or keep that mark from Noura 0.7 | You approved the mark for code that's gone |
| Set a global shortcut without Ctrl, Alt or Cmd | It would take a key you type with |
| Get back what you revoked, or a command that shares a call with it, such as `tasks` after you revoked `tasks/create` | The record keeps it as `withheld` |
| Register an object type that Noura or another installed plugin declares, turned on or off | It could change that plugin's files |
| Register a type it didn't list when it was installed | Nobody checked that type |
| Use a name, or a title of a page, section, settings page, command or shortcut, that looks like one of Noura's plugins or screens in English, French or Spanish, or like another plugin's | You might take it for the other one |
| Offer tools to AI apps you connect over MCP | Those apps don't show where a tool comes from |
| Open an address outside its approved hosts from its code. A link you click, in a text or a field, shows the whole address first | An address can carry text out |

Names compare by how they look (Unicode's confusable skeletons), and each is written in one script, so `Météo` and `天気のメモ` work and a Latin name with one Cyrillic letter doesn't. A title that a plugin changes later to a refused one shows the plugin's own name instead.

A build's files must be regular files inside its folder. The manifest takes up to 64 KB and the component up to 16 MB. A plugin built with the TypeScript kit is about 2 MB. Builds that the AI makes compile one at a time.

### What the record says

`plugins/installed.json` in the app data keeps, under the plugin's `built_by_ai`, one entry in `grants` for each install: when, the run, the Orb, the access level (`auto`, `ask-first` or `full-access`), `asked`, the build's digest and version, and the capabilities it added. `plugin-host` enforces the same `approved` list as for any other plugin.

### What can go wrong

Noura reads the folder once and compiles those bytes. It starts them once without permissions, to check that they start and to read their object types, then asks if the run has to. After the install, it waits until the plugin draws its views. A build that doesn't compile, load, start or draw returns the reason to the AI, and the last working build and its grants come back, without what you revoked meanwhile. Once the build has its permissions, the reason may hold what the plugin read, so that result is labeled `plugin`. A new plugin that fails leaves nothing behind.

If Noura quits before the new build has started, the last build comes back at the next launch. It waits in `plugins/previous` until then.

Undo run removes a plugin the run added and puts back the version it updated, unless you or a later run changed the plugin since. What you revoked after the run stays revoked.

### On your other devices

The code and its record stay on the device that ran the run. `enabled_plugins` syncs, so your other devices list the plugin as not installed there and run nothing.

## Kernel or plugin

A new feature starts as a plugin, and moves into the kernel only for what the sandbox can't give a plugin. Take the first lane that fits:

1. **A plugin on today's interfaces**: the `noura:plugin` interfaces already offer what the feature needs. Tasks, Projects and Calendar sit here.
2. **A plugin on a wider interface**: the kernel already holds the data or the service, but no interface reaches it. Add a call to the WIT under `crates/plugin-sdk/wit`, behind a capability, and keep the feature in a plugin. Noura added the `events` interface this way, so Transcription can start Orbs, and the `links` interface, so Graph can list every link at once.
3. **A kernel engine behind a capability**: the work needs something the sandbox can't give a plugin. Put that engine in the kernel and keep the feature in a plugin that calls it through a new capability. Speech set the pattern: `crates/speech` records audio and runs the models, while Dictation and Transcription decide what to do with the text. The `graph` interface works the same way: `crates/graph-layout` places the dots and `crates/app-ui` draws them, while Graph decides which files show and in what color.
4. **A kernel feature**: only the parts the glossary lists under Kernel. Adding to that list takes a new architecture decision record.

The sandbox can't give a plugin these six things:

- Hardware or the operating system: the microphone, system audio, the GPU, global shortcuts, pasting into other apps, the menu bar and system notifications
- Native libraries, such as `transcribe-cpp`
- More than 1 second of its own work per call, or work that goes on between calls
- Secrets, or a limit the plugin mustn't lift for itself, such as the provider keys in `local-core`, the host checks `local-core` makes on each web request, and the Orb triggers only `app-core` starts
- State that belongs to the device rather than a workspace, or that must answer while the plugin is off in the open workspace
- A place inside a frame or a keystroke, since Noura calls each plugin on its own thread and a window draws from the plugin's last views

An engine in lane 3 follows three rules:

- It lives in a crate with no UI dependency, as `crates/speech` does, and `app-core` serves plugins from it.
- Its capability suits any plugin, and third-party plugins get it under the same approval as Noura's own.
- The plugin keeps the product decisions: what to record, what to write to the workspace and what to show.

The plugins Noura makes run in the same sandbox and reach the kernel through the same capabilities. When a feature needs native code, that code goes into a kernel engine, so no plugin runs a sidecar process of its own.

## Storage contract

Durable plugin data lives in workspace files. A plugin writes objects through the `objects` interface as Markdown files with a stable ID, frontmatter checked against the type's schema, and revision-checked durable writes. Plugins can't write under `.noura`, `.git`, `node_modules` or `target`.

A plugin keeps its settings through the `config` interface, which needs no capability. The plugin loads and saves one JSON object per scope and never names a path:

- **Workspace**: Noura writes `.noura/settings/<plugin-id>.yaml`, which syncs with the workspace.
- **Device**: Noura writes `plugin-settings/<plugin-id>.yaml` in its app data, which stays on the device and serves every workspace.

[Plugin settings](../workspace-format/v1.md#plugin-settings) defines the files.

### Why settings work this way

Noura 0.4 kept each plugin's settings as an object of the plugin's own type among your files: `Settings/Dictation.md`, `Calendars/Calendar settings.md` and `Meetings/Transcription settings.md`. Those files cluttered your folders, and Dictation's custom words changed when you opened another workspace, although Dictation works in every app on the computer. The settings now leave your folders:

- **One interface for both places.** Obsidian keeps a plugin's settings in `.obsidian/plugins/<id>/data.json` and gives the plugin `loadData()` and `saveData()`, so the plugin never picks a path. `config` follows it, with a scope, because some choices belong to the device. Third-party plugins get the same interface as Noura's own.
- **Workspace settings stay files that sync.** They live under `.noura`, so they stay out of the file tree, and sync carries that one folder ([sync-v2.md §13](../workspace-format/sync-v2.md#payload)). YAML follows `.noura/workspace.yaml`, so you can read and edit them, and `crates/workspace-format` owns their parsing and their bytes. A save checks the revision the plugin last loaded or saved, so your edit in another app or a change from sync never gets overwritten.
- **Device settings follow speech's lead.** Speech keeps this device's choices in the app data folder. Device settings sit beside them and never sync.
- **Nothing that grants access goes in the workspace's settings.** Anyone who can change the workspace's files, a member through sync included, can change them. Approvals and the AI's ask-before-changes choice stay in this device's app data, and the file tools, the AI's tools and the MCP server refuse every path under `.noura`.
- **The interface version stayed 0.1.0.** `config` is a new import, so a plugin that doesn't call it links as before. `config-events` is a new export that the host looks up only when the plugin has it, so a component built before it still starts. No existing type changed.

## UI contributions

Plugins describe their UI as a tree of nodes, and `crates/app-ui` draws the nodes with the widget kit and the theme's tokens. Through the `view` interface a plugin adds pages to the rail and a sidebar section above the file tree. Through `settings`, `inbox`, `object-types` and `commands` it adds a Settings page, Inbox sections, a properties panel and palette commands. `plugin-host` checks each tree before Noura draws it, with at most 10,000 nodes and 64 levels. Noura draws all of a plugin's views in one pass, and an object list the plugin reads in that pass answers its other views until a file in the workspace changes.

Windows read what plugins show from a frame. After each change, the plugin service in `app-core` makes a new frame holding the rail pages, the views of each page, sidebar section, Inbox section and Settings page, the palette commands and the tools. A frame stays the same after Noura makes it, so a window draws a whole pass from the frame it took while the plugins draw again on their threads, and the next frame shows what they drew. When files change, only the plugins the change can concern draw again: the host notes which types, objects, paths and links each plugin has read, and compares them with the files that changed. A plugin that lists files draws again when one appears, goes away or is renamed, not when the text of a file it never read changes. Each call into the service holds its lock for that one operation. A window draws from the frame it took without the lock, but it polls the service under the lock at the start of each frame, so [nothing slow runs under it](#compile-away-from-the-windows). Virtual list rows and properties panels ask the plugin for more as they show, so they don't come from the frame.

When files change, a running plugin draws its views again, except its pages that nobody looks at. A page is on screen when a window read it from a frame since the plugin last drew it, so a page in a background tab, a hidden side panel or a covered window doesn't count. A page that just left the screen may draw once more. The first window to show a page that missed a change shows its last drawing for a moment, and the plugin draws it right away. Sidebar sections, Inbox sections and Settings pages draw with every change, and so does everything after an event, a command, an AI run or speech. `crates/app-core/src/plugins/shown.rs` holds this.

The `navigation` interface opens pages and objects only in answer to something you did.

## MCP

`crates/mcp-server` offers the kernel's tools plus `<plugin>.<tool>` for each enabled plugin's tools, such as `tasks.list`. It starts the plugins through `app-core`'s plugin service with this device's approvals, and drops a plugin's tools when the workspace turns the plugin off. It leaves out the plugins that Noura's AI built and refuses a call to their tools with `plugin_built_by_ai`.
