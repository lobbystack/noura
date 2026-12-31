# Orbs

An Orb is a persistent agent stored in `Orbs/<Name>/`:

```text
Orbs/<Name>/
  <Name>.md       Instructions (body) and capabilities (frontmatter)
  Memory.md       Facts and preferences the Orb remembers across runs
  Heartbeat.md    Optional checklist sent on scheduled runs
  Runs/           One run record per run (Runs/YYYY-MM-DD/orb-run_<ulid>.md)
```

## Frontmatter fields

- `id`: `orb_<ulid>`
- `type`: `orb`
- `avatar`, `color`: optional emoji/short text and palette color
- `provider`, `model`, `effort`: AI provider ID (`null` for default), optional model override, and reasoning effort (`off`, `low`, `medium`, `high`, `xhigh`, `max`, or `null`)
- `tools`: list of allowed tools. Use `'*'` for all bare core tools (`read`, `write`, `edit`, `bash`, `bash_poll`, `install_plugin`, `ask`, mobile `list`/`search`, `web_search`/`web_fetch` when configured, and `browser_*` when `browser: true`). `'*'` leaves plugin tools out: add each as `<plugin>__<tool>`, such as `tasks__create`, or `tasks__*` for all of a plugin's tools. See `mcp.md` for how a run calls them.
- `reads`: links limiting what the Orb can read; `[]` allows the whole workspace.
- `writes`: links limiting what the Orb can write; `['*']` allows the whole workspace.
- `memory`: link to the memory file (usually `'[[Memory]]'`).
- `triggers`: list of legacy trigger strings (see below).
- `routines`: list of named, toggleable routines (`id`, `title`, `trigger`, `task` or `null`, `enabled`). Enabled routines contribute their triggers to capabilities.
- `network`: allowed hostnames for network commands and web calls (for example `api.example.com` or `*.example.com`).
- `env`: approved OS-keychain credential bindings exposed only inside command child processes. Never store secret values in Markdown files.
- `code`, `browser`, `full_access`: booleans. `browser` defaults to `false` so plain runs stay small; turn it on from the Orb's panel to offer `browser_open`, `browser_snapshot`, `browser_click`, `browser_type`, `browser_select`, `browser_press`, `browser_scroll`, `browser_back`, `browser_tabs`, `browser_screenshot`, and `browser_upload`. Keep `full_access: false` unless the user asks to run commands outside the sandbox. Payments and sign-in fields always pause for the user, even with `full_access: true`.
- `approval`: `auto` (asks only on consequential actions) or `ask` (asks before any workspace change).
- `paused`: `true` stops all triggers.

See `examples/orb-example.md` for a starter file.

## Triggers

- `schedule <cron>` (optionally followed by `active_hours HH:MM-HH:MM`): 5-field cron pattern in the device's time zone, at least 5 minutes apart. Outside `active_hours`, the schedule skips quietly.
- `watch <glob>`: starts one run for each change to a matching workspace file (for example `watch Inbox/**`), once the file holds still for 5 seconds, up to the hourly run cap. A note the user writes in inside Noura counts once they close it, or once nobody has typed in it for 2 minutes. The Orb's own edits start none.
- `event <plugin>.<event>`: fires when a plugin emits a declared event (for example `event transcription.finished`).

An Orb can't write its own file. When the person asks for something regular, clarify what it should do and when it should run if needed, then call `suggest_routine` with `title`, `when` (such as `every day at 8:00` or `every Sunday at 6:00 pm`), and `task`. Noura adds the named routine once they allow it.

## Memory and heartbeats

- `Memory.md`: loaded once at run start. An Orb may edit its own `Memory.md` directly with `edit` or `write` when the run has not read untrusted content.
- `Heartbeat.md`: sent as the prompt on scheduled runs. Without it, a scheduled run follows the instructions. If it holds only whitespace and headings, or if both are empty, the scheduled run skips without calling the model.
- Quiet replies: answer `HEARTBEAT_OK` or `NO_REPLY` (optionally with a short note of 300 characters or fewer) when nothing needs attention. Noura marks the run `Nothing new` and hides its chatter from the main thread.

## Capabilities and grants

Changing capability fields (`tools`, `reads`, `writes`, `triggers`, `network`, `connectors`, `env`, `code`, `browser`, `full_access`, `approval`, `provider`) pauses the Orb until the user approves a new signed grant.
