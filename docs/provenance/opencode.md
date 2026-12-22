# OpenCode: how a chat shows a run

Noura's chat follows OpenCode's desktop client in how it shows a run: which steps share a line, how that line changes, and how an answer streams in. OpenCode draws with its own framework, Rune, and Noura with egui, so Noura adapts rules, timings and three formulas and copies no file.

## Source

- Repository: https://github.com/anomalyco/opencode
- Commit: `ead10db65d8c845fd98e22c024257b0ba2c89515`
- License: MIT. The nearest license file is `packages/desktop/LICENSE`, "Copyright (c) 2026 Anomaly".

Source paths below start at `packages/desktop/crates`, and destinations at `crates`.

## What Noura adapted

| Source | Destination | Changes |
|---|---|---|
| `session-view/src/activity/rules.rs` and `label.rs`: thoughts and tool calls between two messages share one line, which counts what they did | `app-core/src/ai/flow.rs` | The rules only, rewritten for Noura's tools and worded in English, French and Spanish. |
| `opencode-kit/src/model/reasoning.rs`: `reasoning_heading`, the heading of a thought shown beside "Thinking" | `app-core/src/ai/thinking.rs`, `heading` | The rule only, rewritten. |
| `session-view/src/working/sweep.rs` and `knobs.rs`: the light over the step under way, 140 points wide at 145 points a second | `app-ui/src/plugin_view/conversation/words.rs`, `Line::shine` | Colors the glyphs egui laid out, 30 times a second. |
| `opencode-ui/src/roll.rs` and `drum.rs`: words that change roll up and out, with an 8-point fade and a 12-point soft edge | `app-ui/src/plugin_view/conversation/words.rs`, `roll` | Moves glyphs instead of masked boxes, and takes 0.30 seconds. |
| `session-view/src/working/steady.rs`: a new activity shows once it holds still, and stays a moment | `app-ui/src/plugin_view/conversation/words.rs`, `Line::follow` | The rule only, rewritten. |
| `session-view/src/line_reveal/drip.rs`: `advance_streaming`, the first rate, the 90 ms drain and the 0.18 s table hold | `app-ui/src/plugin_view/conversation/stream.rs`, `Stream` | Keeps the formula and its constants. Leaves out OpenCode's timers, stall handling and software rendering mode. |
| `session-view/src/line_reveal/snap.rs`: text shows up to the end of a word, and a block's marker waits for its text | `app-ui/src/plugin_view/conversation/stream.rs`, `words` | The rule only, rewritten. |
| `session-view/src/knobs.rs`: `glow`, the light on a message you sent, and the spring for rows that open | `app-ui/src/plugin_view/conversation/motion.rs` | Keeps `glow`'s formula and constants. The spring is Noura's own, tuned to look alike. |

Noura wrote the rest: how rows open and close, how the end of a chat stays in place while it grows, and `closed`, which finishes half-written Markdown.

## Notice

Each adapted file in `app-ui`, and `flow.rs` and `thinking.rs` in `app-core`, names this record in its module comment. `THIRD_PARTY_NOTICES.md` carries OpenCode's copyright line and license text.

Reviewed by the implementing agent on 2026-12-22 for the owner's approval.
