---
title: Graph
navLabel: Graph
description: See every file as a dot and every link as a line, find a note on the map, and choose which kinds of file show.
tab: guide
group: Notes & Files
order: 3.5
contentType: How-to
---

The **Graph** plugin adds a page that shows your workspace as a map. Each file is a dot, and each link between two files is a line. Files with more links get larger dots.

## Turn on Graph for a workspace

New workspaces have Graph on. To add it to a workspace you already use:

1. Open **Settings > Plugins**.
2. Turn on **Graph**.
3. Close Settings and select **Graph** in the left navigation rail.

## What the dots and lines show

Every Markdown file has a dot, and so does any other file that a note links to, such as an image. A `[[link]]` makes a line, and so does a property that names another object, such as a task’s project. Tasks, projects, events and meetings have the colors Calendar gives them.

A ring stands for a link to a note that nobody created yet. Click it, and Noura offers to create the note.

Chats, Orbs, and ignored files stay out of the graph.

## Move around the map

- **Zoom**: scroll the mouse wheel, or pinch on a trackpad.
- **Move**: drag the background, or scroll with two fingers.
- **See a file’s links**: point at its dot. The rest of the map fades.
- **Open a file**: click its dot. Hold <kbd>⌘</kbd> on macOS or <kbd>Ctrl</kbd> on Windows and Linux to open it in a tab of its own.
- **Pull a dot**: drag it, and the dots around it follow. It goes back the next time you open the page.
- **See everything**: double-click the background.

## Find a file and choose what shows

Type in **Find** to light the files whose names match. Press <kbd>Enter</kbd> to go to the match with the most links.

The legend at the bottom names each kind of file. Click a kind to hide it, and click it again to bring it back. **No links** hides the files that nothing links to. Your choices are saved in the workspace.

## Use the keyboard

Press <kbd>Tab</kbd> until the map has the focus, then:

| Key | What it does |
| --- | --- |
| Arrow keys | Go to the linked file on that side, or to the nearest one |
| <kbd>Enter</kbd> | Open the file |
| <kbd>+</kbd> and <kbd>-</kbd> | Zoom in and out |
| <kbd>0</kbd> | Show everything |
| <kbd>Esc</kbd> | Let go of the file |

A screen reader gets the same map as a list of files, each with the files it links with.
