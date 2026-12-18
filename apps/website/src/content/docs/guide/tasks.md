---
title: Tasks
navLabel: Tasks
description: Enable the Tasks plugin, create and filter tasks, edit details and subtasks in the right pane, and inspect the Markdown file format.
tab: guide
group: Tasks & Planning
order: 4
contentType: How-to
---

The **Tasks** plugin ships with Noura as a built-in WebAssembly plugin that stores every task as an ordinary Markdown file in your workspace. Each task carries a stable object ID and validated YAML frontmatter, so moving or renaming a file never breaks links to projects or source notes.

## Enable Tasks for a workspace

New workspaces enable Tasks by default through `enabled_plugins` in `.noura/workspace.yaml`. You can turn it on or off per folder so a personal reference folder stays uncluttered while a work folder tracks tasks.

1. Open **Settings > Plugins**.
2. Toggle **Tasks** on for the current workspace.
3. Close Settings to open the **Tasks** page from the left navigation rail.

Turning Tasks off hides its page and stops its tools while leaving every task `.md` file intact on disk.

## Create a task

Click **New task** in the Tasks page heading, or press <kbd>⌘K</kbd> on macOS (<kbd>Ctrl+K</kbd> on Windows and Linux) outside a note and run **New task**. Either action opens the on-demand **New task name** field so there is no permanent input sitting at the top of the list when you are reading or checking items off. Type the task name and press <kbd>↩</kbd> / <kbd>Enter</kbd> to save it as a Markdown file under `Tasks/` (or inside a lowercase `tasks/` folder if one already exists).

You can also add a task due today directly from the **Inbox** under **Due today**. When AI chat or the MCP server is enabled, assistants can call the Tasks plugin’s `list`, `create`, `update`, and `complete` tools, and other plugins can invoke its `create`, `update`, `complete`, `reopen`, and `list` commands.

## Browse views and filter tasks

The Tasks sidebar lists four built-in views alongside one view per project and one per folder, each showing how many open tasks it holds.

- **Today**: tasks due today or overdue.
- **Next 7 days**: overdue tasks and tasks due over the next seven days.
- **All**: every open task in the workspace.
- **Completed**: finished and cancelled tasks.
- **Projects and folders**: dedicated entries for each project and each folder containing task files.

Within a view, tasks group under **Overdue**, **Today**, **Upcoming**, **No date**, and **Completed**. Each task row includes a menu to open, rename, check off, or move the file to the trash.

Click **Filters** in the page heading to narrow the current view. You can combine filters by status, project (any, none, or a specific project), assignee (any, none, or a specific name ignoring case), folder, and due date (**due by**). Active filters stay visible above the list until you clear them.

## Edit details and subtasks

Select any task row to open its details in the right pane beside the list. Every edit writes directly to that task’s Markdown file using revision checks, so concurrent edits made outside Noura fail with a refresh notice instead of overwriting newer text.

- **Top row**: edit **Due date**, **Status**, and **Priority** side by side, or open **More** for **Open in editor** and **Move to Trash**.
- **Title and description**: edit the task title (its filename without `.md`) and body notes in place.
- **Subtasks**: check off, rename, remove, or click **Add subtask** to manage checklist items. Subtasks are stored as the final run of `- [ ]` and `- [x]` lines at the end of the task’s Markdown body so the file stays readable in any text editor.
- **Project and assignee**: link the task to a project or assign it to a person.

## Task Markdown file format

Task files carry `id`, `type: task`, timestamps, and validated frontmatter properties.

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Summarize user-visible changes.

- [ ] Review release notes
- [x] Verify installer links
```

| Property | Allowed values | Default |
| --- | --- | --- |
| `status` | `todo`, `in-progress`, `done`, `cancelled` | `todo` |
| `priority` | `low`, `medium`, `high`, `urgent` | `medium` |
| `assignee` | Text or empty | Empty |
| `project` | Reference link to a project (for example, `[[Garden]]`) | Empty |
| `source` | Reference link to any note, meeting, or file | Empty |
| `due` | Calendar date (`YYYY-MM-DD`) or RFC 3339 timestamp with offset | Empty |
| `kanban_order` | Sort key used by project board columns | Managed by board |

## Next steps

Group tasks into boards and project folders, or place due dates alongside events on a schedule.

- Organize related tasks and files in [Projects](/docs/guide/projects/).
- View dated tasks alongside events in [Calendar](/docs/guide/calendar/).
- Check schema rules in [Workspace Format](/docs/reference/workspace-format/).
