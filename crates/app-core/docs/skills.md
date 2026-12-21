# Skills and instructions

Skills package reusable instructions for Noura and Orbs under `.agents/skills/<name>/`. Each skill stays off until the user turns it on, and Noura records its BLAKE3 file hash in `.noura/settings/noura.yaml`. Any change disables the skill and marks it Changed until approved again.

## `SKILL.md` format

- Folder name and `name` must match: 1 to 64 lowercase letters, digits, or hyphens.
- `description`: 1 to 1,024 characters explaining when to use the skill.
- Body: clear steps, commands, and file references relative to the skill's folder.

See `examples/skill-example.md` for a minimal template.

## `AGENTS.md`

Place `AGENTS.md` (or `AGENTS.override.md`) at the workspace root or in a subfolder. Noura loads them root first up to 32 KiB into the system prompt. Keep them short and specific.

## Patterns

- **CLI tool skill**: describe the binary, flags, expected output format, and when to run it with `bash`.
- **Browser CLI skill**: call a local browser CLI (such as Playwright CLI or `agent-browser`) through `bash` instead of expecting built-in browser tools. Keep login steps manual.
- **On-demand MCP CLI skill**: run an MCP server's CLI wrapper through `bash` only when the task needs that service, avoiding large permanent tool schemas in every prompt.

Because `.agents/skills/` and `AGENTS.md` are instruction surfaces, `write`, `edit`, and `bash` cannot modify them silently. When asked to create or update one, use the review proposal flow so the user can inspect the diff and approve it.
