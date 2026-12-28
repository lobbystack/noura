---
title: Calendar
navLabel: Calendar
description: Enable Calendar, switch between Month, Week, and Day views, create color-coded calendars and events, and display dated tasks alongside events.
tab: guide
group: Tasks & Planning
order: 6
contentType: How-to
---

The **Calendar** plugin scans your workspace offline and shows every object with a `due`, `date`, or `start` property across **Month**, **Week**, and **Day** views. Your own calendars and events live as ordinary Markdown files under `Calendars/` and `Events/`, while dated tasks and other plugin objects appear automatically in built-in calendars.

## Enable Calendar for a workspace

New workspaces enable Calendar by default in `.noura/workspace.yaml`. To toggle it per workspace:

1. Open **Settings > Plugins**.
2. Toggle **Calendar** on for the current workspace.
3. Close Settings to open the **Calendar** page from the left navigation rail.

## Switch between Month, Week, and Day views

Use the view switcher in the Calendar header to pick how much time appears on screen:

- **Month**: a six-week grid running Sunday to Saturday around the focused month.
- **Week**: seven days running Sunday to Saturday.
- **Day**: a single focused day.

Use **Previous** and **Next** to step backward or forward by one month, week, or day, and click **Today** to return immediately to the current date in your device’s time zone. Each view displays up to 5,000 entries.

## Create and manage calendars

Your custom calendars are Markdown files stored in `Calendars/`. The Calendar sidebar lists each custom calendar alongside built-in calendars generated for other dated object types (such as **Tasks**).

- Each entry draws in its calendar’s color: `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, or `gray` (defaulting to `blue`).
- Uncheck any calendar in the sidebar to hide its entries across Month, Week, and Day views. Visibility preferences save to workspace settings under `.noura/settings/calendar.yaml` and sync with the workspace.

## Create, inspect, and edit events

Calendar events live as Markdown files under `Events/`, linked to their parent calendar by stable ID.

- Select any entry on the grid to open a popover beside it.
- Custom **event** items edit in place inside the popover, saving directly back to their Markdown file.
- Other dated items, such as tasks, display their title and schedule inside the popover with an **Open** button to jump to the underlying file or plugin view.

Set `start` as a date (`YYYY-MM-DD`) to create an all-day event, or use an RFC 3339 timestamp with an explicit offset for a timed event. Add an optional `end` value using the same format for multi-day or ranged events.

## Move an event

- **Drag** an event to another day or, in Week and Day views, to another time. Times move in 15-minute steps.
- **Drag its bottom edge** in Week and Day views to change when it ends.
- **Use the keyboard**: select an event, then press an arrow key while you hold <kbd>⌥</kbd> on macOS or <kbd>Ctrl</kbd> on Windows and Linux. Add <kbd>⇧</kbd> (<kbd>Shift</kbd>) to move only its end.

Press <kbd>Escape</kbd> during a drag to cancel it. After a move, choose **Undo** in the notice or press <kbd>⌘Z</kbd> (<kbd>Ctrl+Z</kbd>).

Tasks and meetings stay where they are, since Calendar can’t write their files. So does an event with a repeat rule, such as an `rrule` property from another app. You can still change that event’s time in its popover.

## Display dated tasks alongside events

Calendar works across plugins without duplicating files. Any workspace object carrying a `due`, `date`, or `start` property appears on the grid automatically, including tasks created with the **Tasks** plugin.

- Tasks show under a built-in **Tasks** calendar in the sidebar so you can show or hide them independently of your event calendars.
- Calendar writes only to its own `calendar` and `event` files plus `.noura/settings/calendar.yaml`. Updating or removing a task happens in the task’s own file.

## Calendar and event Markdown file format

A calendar file stores its display name as the filename and its color in frontmatter:

```markdown
---
id: calendar_01k00000000000000000000000
type: calendar
color: blue
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---
```

An event file points to its calendar using that calendar’s stable `id`:

```markdown
---
id: event_01k00000000000000000000000
type: event
calendar: calendar_01k00000000000000000000000
start: 2026-09-04T14:00:00-04:00
end: 2026-09-04T15:00:00-04:00
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Review release milestones and open issues.
```

| Type | Property | Allowed values | Default |
| --- | --- | --- | --- |
| `calendar` | `color` | `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, `gray` | `blue` |
| `event` | `calendar` | Stable `id` of a `calendar` file | Required |
| `event` | `start` | `YYYY-MM-DD` (all-day) or RFC 3339 timestamp with offset | Required |
| `event` | `end` | `YYYY-MM-DD` or RFC 3339 timestamp with offset | Empty |

## Next steps

Pair Calendar with tasks, projects, and plugin settings.

- Manage due dates and subtasks in [Tasks](/docs/guide/tasks/).
- Track milestones inside project folders with [Projects](/docs/guide/projects/).
- Inspect shared date and frontmatter rules in [Workspace Format](/docs/reference/workspace-format/).
