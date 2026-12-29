---
title: Projects
navLabel: Projects
description: Create projects, manage Board, List, and Files tabs, group existing task files without duplicating them, and inspect the project Markdown format.
tab: guide
group: Tasks & Planning
order: 5
contentType: How-to
---

The **Projects** plugin groups related tasks, an overview note, and supporting files inside one workspace folder. Moving a card on a board calls the **Tasks** plugin’s `update` command and updates that task’s Markdown file directly on disk.

## Enable Projects for a workspace

Pick Projects when you create a workspace, or add it later:

1. Open **Settings > Plugins**.
2. Click **Add** beside **Projects**. If it’s already on this computer, flip its switch.
3. Close Settings to open the **Projects** page from the left navigation rail.

Projects works on its own if you only want folders and status tracking. Enable **Tasks** alongside it to see and move project tasks inside **Board** and **List** views. If Tasks is off, those sections prompt you to turn on Tasks in Settings.

## Create a project

Click **New project** under the projects in the sidebar, or on the Projects page while you have none. You can also press <kbd>⌘K</kbd> on macOS (<kbd>Ctrl+K</kbd> on Windows and Linux) and run **New project**. Enter a name and confirm to create the project folder and overview note under `Projects/<name>/<name>.md` by default (or inside an existing lowercase `projects/` folder).

Choose a project status from the picker at the top of the project page:

- **Planned** (default for new projects)
- **Active**
- **On hold**
- **Completed**
- **Cancelled**

Each status has a fixed sidebar badge color: `Active` is blue, `On hold` is orange, `Completed` is green, `Cancelled` is red, and `Planned` is gray.

## Switch between Board, List, and Files

Select any project in the sidebar to open its full-page workspace, then switch between three views at the top of the page.

| View | What it shows |
| --- | --- |
| **Board** | Project tasks arranged in status columns (`To do`, `In progress`, `Done`, `Cancelled`) with drag-and-drop ordering saved in each task’s `kanban_order` property. |
| **List** | Every task linked to the project, showing its status, priority, assignee, and due date. |
| **Files** | Every note, PDF, image, and attachment sitting inside the project’s folder. |

To add a task from inside a project, click the project’s task button to open **New task name**. Noura links the new task file to that project automatically.

When you open a project’s `.md` overview file in the Markdown editor, click **Open project** in the header to go to its page, where you can check or change its status. Deleting a project asks for confirmation first, and every edit checks the file’s BLAKE3 revision so outside changes aren’t overwritten.

## How Projects connects to existing tasks

Any task file whose `project` frontmatter property references a project (for example, `[[Garden]]`) belongs to that project automatically, even if the task file itself lives in `Tasks/` or another folder.

- Dragging a card between columns on **Board** updates that task’s `status` and `kanban_order` directly in its `.md` file.
- Renaming or moving a project folder preserves its stable `id`, and Noura updates incoming `[[...]]` links so linked tasks stay attached.
- Because the **Files** tab reflects the real folder on disk, any meeting note, PDF, or asset you save under `Projects/<name>/` appears there automatically.

## Project Markdown file format

A project’s overview file uses `type: project` and a `status` property above your Markdown notes.

```markdown
---
id: project_01k00000000000000000000000
type: project
status: active
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Goals, milestones, and links to reference docs for this release.
```

| Property | Allowed values | Default |
| --- | --- | --- |
| `status` | `planned`, `active`, `on-hold`, `completed`, `cancelled` | `planned` |

When AI chat or the MCP server is enabled, assistants can also list, create, and update projects through the Projects plugin’s tools. Turning Projects off hides its page while leaving project folders, overview notes, and linked task files intact.

## Next steps

Connect your projects with task lists, schedules, and plugin settings.

- Manage task details, filters, and subtasks in [Tasks](/docs/guide/tasks/).
- Place task due dates and project milestones on a schedule in [Calendar](/docs/guide/calendar/).
- Review workspace-level format rules in [Workspace Format](/docs/reference/workspace-format/).
