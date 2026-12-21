# Workspace format

A Noura workspace is an ordinary folder on disk. Markdown files with valid `id` and `type` frontmatter become indexed workspace objects. Plain Markdown files stay ordinary notes.

## Envelope

Every managed object shares these frontmatter rules:

- `id`: `<type>_<lowercase-ulid>`, unique in the workspace.
- `type`: lowercase letters or hyphens, starting with a letter. Must match `id`'s prefix.
- `created`, `updated`: RFC 3339 timestamps (for example `2026-12-20T09:00:00Z`).
- Title: the file name without `.md`. Renaming the file renames the object. Do not put a duplicate title heading unless you want it in the body.
- Links: `[[Title]]`, or `[[Folder/Title]]` when two files share a title. Inside YAML frontmatter, quote links: `project: '[[Release]]'`.

When you create a new Markdown file with `write` or `bash` and include `type:` without `id:`, Noura assigns a fresh `<type>_<ulid>` automatically when the write commits. When editing an existing file, keep its `id` and `type` unchanged.

## Object types

### Note (`type: note`)

Default path: `Notes/<Title>.md`.

No required properties beyond `id` and `type`. Body is ordinary Markdown.

```markdown
---
id: note_01jd8x3k9q2m7v4c6b1n0p5r8s
type: note
---
Notes from the meeting.
```

### Task (`type: task`)

Default path: `Tasks/<Title>.md`.

| Property | Type | Values / format | Default |
| --- | --- | --- | --- |
| `status` | enum | `todo`, `in-progress`, `done`, `cancelled` | `todo` |
| `priority` | enum | `low`, `medium`, `high`, `urgent` | `medium` |
| `assignee` | string or `null` | Plain name, e.g. `Alice` | `null` |
| `project` | link to `project`, or `null` | `'[[Garden]]'` | `null` |
| `source` | link to any object, or `null` | `'[[Weekly sync]]'` | `null` |
| `due` | date or `null` | `YYYY-MM-DD` or RFC 3339 instant | `null` |
| `kanban_order` | string | Sort key | `""` |

```markdown
---
type: task
status: todo
priority: high
due: 2026-12-24
project: '[[Garden]]'
---
Order compost before the weekend.
```

### Project (`type: project`)

Default path: `Projects/<Title>/<Title>.md` so the folder holds the project's notes and files.

| Property | Type | Values | Default |
| --- | --- | --- | --- |
| `status` | enum | `planned`, `active`, `on-hold`, `completed`, `cancelled` | `planned` |

```markdown
---
type: project
status: active
---
Plan the spring beds.
```

### Calendar (`type: calendar`)

Default path: `Calendars/<Title>.md`.

| Property | Type | Values | Default |
| --- | --- | --- | --- |
| `color` | enum | `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, `gray` | `blue` |

```markdown
---
type: calendar
color: blue
---
```

### Event (`type: event`)

Default path: `Events/<Title>.md`.

| Property | Type | Format |
| --- | --- | --- |
| `calendar` | `calendar` ID | `calendar_01...` |
| `start` | date | `YYYY-MM-DD` (all-day) or RFC 3339 with offset (timed) |
| `end` | date or `null` | Exclusive day for all-day; instant for timed |

If `end` is omitted, an all-day event lasts one day and a timed event lasts 30 minutes.

```markdown
---
type: event
calendar: calendar_01jd8x3k9q2m7v4c6b1n0p5r8c
start: 2026-12-22T14:00:00-05:00
end: 2026-12-22T15:00:00-05:00
---
Bring the revised sketches.
```

## Protected paths

Do not write directly to `.noura/`, `.agents/`, `Chats/`, `AGENTS.md`, `AGENTS.override.md`, or files declaring `orb`, `orb-run`, `chat`, or `chat-message`. Propose changes to skills, `AGENTS.md`, or Orbs for user review instead.
