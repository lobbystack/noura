---
title: Write notes and Markdown
navLabel: Notes and Markdown
description: Use the live Markdown editor, formatting toolbar, links, embeds, callouts, tables, find and replace, and conflict recovery.
tab: guide
group: Core Workspace
order: 1
contentType: How-to
---

Noura opens Markdown files in a live preview editor that hides formatting markers until your caret, selection, or active find match touches them. Your files stay standard Markdown on disk, and unchanged notes remain byte-for-byte identical when you open and close them.

## Format text with the toolbar or shortcuts

The formatting toolbar sits above every editable Markdown note, and a smaller toolbar appears over selected text. Each button matches a keyboard shortcut listed in [Keyboard shortcuts](/docs/getting-started/keyboard-shortcuts/).

- **Paragraph style**: switch between **Text**, **Heading 1**, **Heading 2**, and **Heading 3**.
- **Inline styles**: toggle **Bold** (`**text**`), **Italic** (`*text*`), **Underline** (`<u>text</u>`), and **Strikethrough** (`~~text~~`).
- **Links, code, and blocks**: insert a **Link**, **Quote**, **Inline code**, **Bulleted list**, **Numbered list**, or **Checklist**.
- **History and search**: trigger **Undo**, **Redo**, or **Find** from the end of the toolbar.

## Supported Markdown syntax

Beyond standard paragraphs, headings (ATX `#` and setext `===` or `---`), emphasis, lists, quotes, and fenced code blocks, the editor draws these constructs in place.

| Construct | Example | Behavior |
| --- | --- | --- |
| Task checklists | `- [ ] Draft` / `- [x] Ship` | Toggle with a click or <kbd>⌘↩</kbd> / <kbd>Ctrl+Enter</kbd>. Nest with <kbd>⇥</kbd> / <kbd>Tab</kbd>. |
| Highlight | `==important==` | Drawn highlighted. |
| Inline comment | `%%draft note%%` | Hidden while the caret is elsewhere. |
| Callout | `> [!tip] Title` | Drawn labeled with its type and color family. Add `+` or `-` after the closing bracket for fold markers. |
| Table | GitHub Flavored Markdown table | Drawn as a grid while the caret is outside the table. |
| Math | `$x + 1$` or `$$…$$` | Shown as formatted source. |
| Tag | `#planning` | Drawn styled inside note text. |
| Block ID | `Water at dawn. ^tip` | Drawn styled at the end of a line or on the line after a block. |
| Frontmatter (unmanaged files) | YAML block at file start | Shown as literal text on Markdown files without an `id`. |

Built-in callout colors cover `note`, `tip`, `success`, `question`, `warning`, `danger`, `example`, and `quote`. Aliases map to those families: `hint`, `important`, `check`, `done`, `help`, `faq`, `caution`, `attention`, `failure`, `fail`, `missing`, `error`, `bug`, and `cite`. Any custom type name still renders with its capitalized label.

## Add links and embeds

Type `[[` inside a Markdown note to open link suggestions under the caret. Use the arrow keys to move, <kbd>↩</kbd> / <kbd>Enter</kbd> or <kbd>⇥</kbd> / <kbd>Tab</kbd> to insert, and <kbd>⎋</kbd> / <kbd>Escape</kbd> to close the list.

- **Notes and paths**: link by title (`[[Garden]]`) or by workspace path without `.md` when two files share a name (`[[Projects/Garden/Garden]]`).
- **Headings and blocks**: add `#` after a target (`[[Garden#Beds]]`, `[[Garden#Spring#Tasks]]`, or `[[Garden#^tip]]`). Type `#` inside `[[…]]` to get heading suggestions. Leave the name empty (`[[#Beds]]`) to jump within the current note.
- **Labels**: add `|` and display text (`[[Garden|the beds]]`). Inside a table row, escape the bar (`[[Garden\|the beds]]`) so it doesn’t split the cell.
- **Following links**: click a link or press <kbd>⌥↩</kbd> / <kbd>Alt+Enter</kbd> at the caret. <kbd>⌘</kbd>+click, <kbd>Ctrl</kbd>+click, or middle-click opens the target in a new tab. Links to missing Markdown notes offer to create the file, and `http`, `https`, and `www.` links open in your browser.
- **Note embeds**: place `![[Garden]]` or `![[Garden#Beds]]` alone on a line to render a preview block with the note’s title and text.
- **Image embeds**: use `![[diagram.png|300]]` or `![Diagram|300x200](diagram.png)` to set width or width-and-height in logical points. Noura displays `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `bmp`, and `avif` workspace images up to `20 MB`. Gzip-compressed SVGs and external file references inside SVGs don’t draw; embedded data URLs do. Remote image URLs wait until you click **Load image**.
- **PDF embeds**: use `![[Report.pdf#page=2]]` to show a specific page inline with an **Open in tab** button. Locked PDFs ask you to open them in a tab to enter the password.

## Rename notes and edit source files

A note’s title is always its file name without `.md`. A level-1 heading matching that name hides the separate title field so the title doesn’t repeat. Press <kbd>F2</kbd> inside the note to reveal and focus the name field.

- **Managed notes** (valid `id` and `type` frontmatter) show only the note body. If a plugin provides a single action such as **Open project** or **Open task**, it appears in the header; richer plugin panels sit beside the note.
- **Unmanaged Markdown files** (no `id`) show the entire file, including any frontmatter block.
- **Broken frontmatter**: if properties at the top of a Markdown file can’t be read, Noura opens the whole file as source and shows a **Properties can’t be read** banner so you can fix it.
- **Plain-text and code files**: Noura opens `.txt`, `.json`, `.jsonc`, `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.svelte`, `.rs`, `.toml`, `.yaml`, `.yml`, `.css`, `.scss`, `.html`, `.htm`, `.xml`, `.csv`, `.sql`, `.py`, `.sh`, `.mdx`, `.c`, `.cpp`, `.h`, `.go`, `.java`, `.rb`, `.php`, `.swift`, `.kt`, `.ini`, `.conf`, `.log`, `.vue`, plus `Makefile`, `Dockerfile`, `LICENSE`, and `NOTICE` directly as source without Markdown rendering.

## Find and replace inside a note

Press <kbd>⌘F</kbd> or <kbd>Ctrl+F</kbd> (or click the magnifying glass on the toolbar) to open the find bar above the note.

1. Type your search query. Noura highlights every match and marks the current match in a stronger tint.
2. Press <kbd>↩</kbd> / <kbd>Enter</kbd> (or the down button) for the next match, and <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> (or the up button) for the previous match.
3. Enter text in **Replace with**, then choose **Replace** or **Replace all**.
4. Press <kbd>⎋</kbd> / <kbd>Escape</kbd> to close the bar.

## Handle autosave and edit conflicts

Autosave starts `300 ms` after you pause typing, or every 2 seconds if you type continuously. Press <kbd>⌘S</kbd> or <kbd>Ctrl+S</kbd> to save immediately. Untouched line endings, any byte-order mark, and whether the file ends with a newline stay preserved on save.

When another app modifies the file while it’s open in Noura:

- **Different sections edited**: autosave merges the outside change into your open note automatically.
- **Same section edited**: autosave pauses and opens **Choose a version**, showing **Your version** and **The file’s version** side by side. Pick **Keep editing**, **Use the file’s version**, or **Use my version**. Before replacing either version, Noura keeps a backup snapshot in `.noura/history/`.
- **File moved or deleted outside Noura**: autosave pauses and holds your unsaved text until you restore the file or choose what to do next.

## Customize reading settings

Open `Settings > Editor` under **This computer** to adjust how notes look on this device. These preferences live in your app data folder, never in the workspace.

- **Text size**: choose **Small** (15 pt), **Default** (16 pt), or **Large** (18 pt).
- **Line width**: choose **Narrow** (640 pt), **Default** (768 pt), or **Full width**.
- **Check spelling**: toggle system spell checking when your operating system provides one.
