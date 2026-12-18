---
title: Tasks, Projects, and Calendar
navLabel: Tasks, projects & calendar
description: Track tasks, organize project boards, and view due dates beside events using plain Markdown files in your workspace.
tab: guide
group: Planning & Workflows
order: 3
contentType: How-to
---

Tasks, Projects, and Calendar ship with Noura as built-in WebAssembly plugins that store every item as an ordinary Markdown file in your workspace. Turn each plugin on only in the folders that need it, and turn it off later without deleting your files. Dated tasks show up on your calendar automatically, and project boards group existing task files without duplicating them.

## Enable planning plugins for a workspace

Each workspace controls its own active plugins through `.noura/workspace.yaml`, so you can track tasks in a work folder while keeping a personal reference folder uncluttered.

1. Open **Settings > Plugins**.
2. Toggle on **Tasks**, **Projects**, or **Calendar** for the current workspace.
3. Close Settings to see the new pages in the navigation rail and sidebar.

Disabling a plugin hides its views and stops its tools for that workspace. Every task, project, calendar, and event `.md` file remains untouched on disk.

> [!NOTE] Tasks, Projects, and Calendar work independently. Enable Tasks alone for a personal to-do list, add Calendar to place due dates on a schedule, or add Projects to organize work into boards.

## Capture and track tasks

Each task is a Markdown file with a stable object ID and validated YAML frontmatter properties, so moves and renames never break links to projects or source notes.

Open the **Tasks** page to browse four built-in views from the sidebar: **Today**, **Next 7 days**, **All**, and **Completed**. You can also filter by project or folder, narrow results by status or assignee, and inspect overdue items inside the **Inbox** under **Due today**.

A task file supports these properties:

| Property | Allowed values | Default |
| --- | --- | --- |
| `status` | `todo`, `in-progress`, `done`, `cancelled` | `todo` |
| `priority` | `low`, `medium`, `high`, `urgent` | `medium` |
| `assignee` | Text or empty | Empty |
| `project` | Reference link to a project (for example, `[[Garden]]`) | Empty |
| `source` | Reference link to any note, meeting, or file | Empty |
| `due` | Calendar date (`YYYY-MM-DD`) or RFC 3339 timestamp with offset | Empty |
| `kanban_order` | Sort key used by project board columns | Managed by board |

To create a task from anywhere, open the command palette with <kbd>⌘K</kbd> on macOS (or <kbd>Ctrl+K</kbd> on Windows and Linux) and run **New task**. Click any task row to edit its status, priority, due date, assignee, project, or source note link in the properties panel. When AI chat or MCP is enabled, assistants can also list, create, update, and complete tasks through the plugin’s tools.

## Organize work with projects

The **Projects** plugin groups related tasks, overview notes, and supporting files into a single folder under `Projects/<name>/<name>.md` by default.

1. Open **Projects** from the navigation rail and create a project.
2. Choose a project status: **Planned**, **Active**, **On hold**, **Completed**, or **Cancelled**.
3. Switch between **Board**, **List**, and **Files** at the top of the project page.

| View | What it shows |
| --- | --- |
| **Board** | Project tasks arranged in status columns with drag-and-drop ordering saved in `kanban_order`. |
| **List** | Tasks belonging to the project with status, priority, assignee, and due date details. |
| **Files** | Every note, PDF, and attachment sitting inside the project’s folder. |

Projects never copies tasks into a separate board database. Moving a card between columns calls the Tasks plugin’s command to update that task’s Markdown file directly on disk, and opening a project `.md` file in the editor shows an inspector panel beside the overview text.

## Plan deadlines on the calendar

The **Calendar** plugin scans your workspace for dated items and displays them in **Month**, **Week**, and **Day** views offline.

Calendar creates two object types inside your folder:

- **Calendars** live in `Calendars/` and store a `color` property (`red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, or `gray`; defaults to `blue`).
- **Events** live in `Events/` and store a `calendar` stable ID plus `start` and optional `end` values. Using a date without a time creates an all-day event.

Any workspace object carrying a `due`, `date`, or `start` property appears on the calendar automatically, including tasks with due dates. Press **Today** to jump back to the current date, and check the **Inbox** section **Next 7 days** for an overview of upcoming deadlines and events.

## Next steps

Read these guides to configure plugin controls, inspect schemas, or connect AI workflows.

- Learn how plugin permissions and updates work in [Plugins Overview](/docs/plugins/overview/).
- Read the schema definitions in [Workspace Format](/docs/developers/workspace-format/).
- Extract tasks from meeting notes using [AI Chat and Orbs](/docs/guide/ai-and-orbs/) or [Dictation and Meeting Transcription](/docs/guide/dictation-and-transcription/).
