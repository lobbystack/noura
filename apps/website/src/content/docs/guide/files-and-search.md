---
title: Files and search
navLabel: Files & Search
description: Find notes by name or full text, filter results, manage files and tabs, ignore folders, and inspect PDFs and images.
tab: guide
group: Notes & Files
order: 2
contentType: How-to
---

One dialog searches file names, file contents, and commands. The workspace window includes a keyboard-driven file tree, a docked side panel, `.gitignore` exclusions, and built-in PDF and image viewers.

## Search files, contents, and commands

Press <kbd>⌘K</kbd> on macOS or <kbd>Ctrl+K</kbd> on Windows and Linux (outside a note’s text) to open Search. As you type, results group under **Files**, **Contents**, and **Commands**.

- Jump directly to file names with <kbd>⌘O</kbd> or <kbd>Ctrl+O</kbd> (**Names** filter chip).
- Jump directly to full-text search with <kbd>⇧⌘F</kbd> or <kbd>Ctrl+Shift+F</kbd> (**Contents** filter chip).
- Click a filter chip’s close mark, or press <kbd>⌫</kbd> / <kbd>Backspace</kbd> when the search box is empty, to widen back to everything.
- When unfiltered, select a group’s **Show all** row to switch into that group and see every match.

Name search matches every typed word’s letters in order, ignoring case and accents. Exact names rank first, followed by prefix matches, other name matches, and path matches (folders and extensions included).

Full-text search treats your input as plain text rather than query syntax. Every word must match, partial words match the start of a word, and accents don’t matter. Results load 50 per page, with title matches ahead of body-only matches.

## Filter content searches

While the **Contents** filter chip is active, three filters appear under the search box to narrow down large workspaces.

- **Type**: pick **Any type** or any managed object type currently in the index (for example, `Note`, `Task`, or `Project`).
- **Folder**: enter a workspace folder path (such as `Notes/Ideas`) to match files inside that folder and its subfolders.
- **Tag**: enter a tag name to match files whose `tags` frontmatter property holds it, ignoring case and a leading `#`.

## Manage files in the sidebar

Right-click any file or folder (or press <kbd>⇧F10</kbd> / <kbd>Menu</kbd> with focus in the tree) to open its menu.

- **Open in new tab** or **Open in side panel**: view a document beside what you’re working on.
- **New note** and **New folder**: create items directly inside the selected folder.
- **Rename** and **Duplicate**: rename items in place, or copy any downloaded file.
- **Reveal in Finder** (macOS), **Show in Explorer** (Windows), or **Show in file manager** (Linux), and **Copy path**.
- **Move to Trash**: sends the item to your system trash (folders ask for confirmation first), or to `.noura/trash/` if no system trash is available.

Drag files and folders to move them inside the workspace, or type letters while the file tree has focus to jump to a matching name.

> [!IMPORTANT] Files that Noura doesn’t open in a tab are handed to your system’s default app, except executable files, scripts, installers, and shortcuts (such as `.exe`, `.app`, `.sh`, `.bat`, `.dmg`, `.msi`, `.py`, `.js`, `.url`, or Unix files marked executable). Noura blocks launching those so an untrusted workspace can’t run code.

## Work with tabs, pages, and the side panel

Open the docked right **side panel** with <kbd>⌥⌘\</kbd> or <kbd>Ctrl+Alt+\</kbd> to keep a reference note, PDF, or plugin view open beside your main tab.

- Reorder pages on the left rail by dragging them, or by pressing <kbd>⌥↑</kbd>/<kbd>⌥↓</kbd> (<kbd>Alt+Up</kbd>/<kbd>Alt+Down</kbd>) while a rail page has focus.
- Turn on **Files in plugin sidebars** in `Settings > General` if you want the file tree to stay visible beneath a plugin’s own sidebar section.
- Reopen a closed tab with <kbd>⇧⌘T</kbd> / <kbd>Ctrl+Shift+T</kbd>, jump between tabs with <kbd>⌘1</kbd> to <kbd>⌘8</kbd> or <kbd>Ctrl+1</kbd> to <kbd>Ctrl+8</kbd> (<kbd>9</kbd> for the last tab), and move through tab history with <kbd>⌘[</kbd>/<kbd>⌘]</kbd> or <kbd>Alt+Left</kbd>/<kbd>Alt+Right</kbd>.

## Ignore files and folders

Noura always leaves `.noura/`, `.git/`, other dot-prefixed entries, and top-level `node_modules/` and `target/` directories out of the tree and search index. Cloud-storage placeholders such as `.Note.md.icloud` stay visible as undownloaded files.

To exclude extra folders or patterns:

1. Open `Settings > Workspace`.
2. Under **Ignored files**, enter a `.gitignore` pattern such as `drafts/` and choose **Add** (or press <kbd>↩</kbd> / <kbd>Enter</kbd>).
3. Click the close button beside any listed pattern to stop ignoring it.

Patterns save to `ignore` in `.noura/workspace.yaml`, and Noura reindexes your workspace immediately when the list changes.

## View PDFs

Open any `.pdf` up to `512 MB` directly in a tab. Pages render in tiles off the UI thread so scrolling and zooming stay responsive even in long documents.

- **Panels**: toggle **Thumbnails** for page previews, or **Outline** when the PDF includes a table of contents.
- **Navigation and zoom**: step through pages, press <kbd>⌥⌘G</kbd> / <kbd>Ctrl+Alt+G</kbd> to jump to a page number, pinch or hold Command/Ctrl while scrolling to zoom at the pointer, or use zoom buttons between `25%` and `400%` and **Fit width**.
- **Search and copy**: press <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> to search inside the PDF (<kbd>↩</kbd> / <kbd>Enter</kbd> and <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> cycle matches), drag to select text, press <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> or right-click **Copy**, and click links inside the pages.
- **Locked PDFs**: enter the password (up to 127 characters) in the password prompt to open the document. Noura wipes its copy of the password after use and never saves or logs it.

## View images

Open `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`, `.svg`, `.bmp`, and `.avif` files up to `20 MB` inside a tab.

- Images open scaled to fit the tab without enlarging past their own size. Zoom from `5%` to `1600%` with <kbd>⌘+</kbd>/<kbd>⌘-</kbd>/<kbd>⌘0</kbd> (or `Ctrl` equivalents), pinch, or Command/Ctrl-scroll. Interface zoom leaves an image’s on-screen size unchanged.
- Press <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> while focused, or right-click **Copy image**, to copy the decoded pixels. The context menu also offers **Copy path** and your platform’s reveal command.

If Noura finds workspace issues such as duplicate IDs or unreadable files, it lists them on the **Files** home page under **Needs attention**. See [Troubleshooting](/docs/reference/troubleshooting/) if a file fails to open or index.
