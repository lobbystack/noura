# Spacing

Spacing is measured in points, egui's logical points. The scale is exactly 0, 2, 4, 6, 8, 12, 16, 24, 32 and 48, named by value: `SPACE_0` to `SPACE_48`. Screens use spacing roles (`gap_tight`, `gap_icon`, `gap_inline`, `gap_stack`, `gap_section`, `inset_popover`, `inset_row`, `inset_panel`, `inset_page`) from one `Spacing` struct with an instance per density; egui's style takes its spacing from those roles at startup. 2 and 6 belong inside components: items that read as one group, and an icon beside its label. Component sizes and platform metrics are separate named constants, never spacing. Plugins never set spacing; the kernel maps their layout to roles. Type sizes keep their own scale.

`crates/app-ui/src/theme.rs` holds the scale, the roles and the sizes, and stays the source of truth. This page quotes it.

## The ten values of the scale

Each value has one constant and a typical use:

| Constant | Points | Use |
|---|---|---|
| `SPACE_0` | 0 | Flush layouts and resets |
| `SPACE_2` | 2 | Items that read as one group: a tab strip's buttons, calendar entries, a popover's offset |
| `SPACE_4` | 4 | Tight gaps: title to subtitle, a popover's inner edge, icon buttons in a toolbar |
| `SPACE_6` | 6 | Icon to label, and the inset a 20-point icon leaves in a 32-point button |
| `SPACE_8` | 8 | Between sibling controls, and between a header and its control |
| `SPACE_12` | 12 | Between groups inside a panel, and from a control to its label |
| `SPACE_16` | 16 | Panel and sidebar content inset |
| `SPACE_24` | 24 | Page and dialog inset, and between sections |
| `SPACE_32` | 32 | Large separation in empty states |
| `SPACE_48` | 48 | The top of an empty state or a wide page |

Each constant carries its value in its name, so adding a step never renames one. Rust identifiers can't start with a digit, hence the `SPACE_` prefix.

## Spacing roles

Screens and the plugin view's widget kit space their parts with roles. `Spacing::DESKTOP` holds the desktop's values:

| Role | Desktop | Use |
|---|---|---|
| `gap_tight` | `SPACE_2` | Items that read as one group |
| `gap_icon` | `SPACE_6` | An icon to its label in rows, buttons, tabs and the workspace switcher |
| `gap_inline` | `SPACE_8` | Sibling controls in a row |
| `gap_stack` | `SPACE_8` | A header to its control, and items in a form |
| `gap_section` | `SPACE_24` | Sections of a page or a Settings screen |
| `inset_popover` | `SPACE_4` | A menu's or popover's edge to its rows |
| `inset_row` | `SPACE_8` | The leading and trailing padding of list, tree and menu rows |
| `inset_panel` | `SPACE_16` | The sidebar's and side panel's content edge |
| `inset_page` | `SPACE_24` | A page's, dialog's and Settings' content edge |

`theme::spacing(ctx)` returns the roles a window draws with, and `theme::set_spacing(ctx, roles)` changes them. A touch client adds its own instance, such as `Spacing::TOUCH`, and changes nothing else.

egui's own widgets take their spacing from the roles. `theme::style()` sets:

- `item_spacing` to (`gap_inline`, `gap_stack`)
- `menu_margin` to `inset_popover`
- `window_margin` to `inset_panel`
- `menu_spacing` to `gap_tight`
- `icon_spacing` to `gap_icon`
- `button_padding` to `SPACE_12` across, with the height a 20-point icon leaves in a 32-point control
- `indent` to a 16-point icon plus `gap_icon`, as egui computes its own

## Rules for writing spacing

Follow these rules in `crates/app-ui/src`:

- Write spacing as a role, a `SPACE_*` constant, a sum of them, or a position derived from named sizes. Write zero as `SPACE_0`.
- Reach 2 and 6 through `gap_tight` and `gap_icon`. Where no role fits, end the line with `// half-step: <reason>` so review sees each one.
- Keep each control's height. Where a padding only centers text in a control of fixed height, derive it from that height with `theme::centered`.
- Write a 1-point offset that overlaps two borders as `-HAIRLINE`. It is a stroke width.
- Treat a change as visible when a rendered size or position moves by more than 2 points. A margin counts both its sides, and a gap repeated down a list counts its sum. Attach before and after renders of each visible change to its pull request.

## Sizes and platform metrics stay apart

Two groups of named constants sit beside the scale. Code never mixes them with spacing:

- **Component sizes**, in `theme.rs`: `ROW_HEIGHT` (28), `CONTROL_HEIGHT` (32), `TITLE_BAR_HEIGHT` (36), `RAIL_WIDTH` (48), `RAIL_ITEM` (32), `TITLE_BUTTON` (32), `ICON_SMALL` (16), `ICON` (20) and `MENU_ROW` (28). A touch client changes these without touching the scale.
- **Platform metrics**, in `crates/app-ui/src/platform_metrics.rs`: AppKit's window buttons and libadwaita's header bar buttons. Each names its source, and these values may fall off the scale.

## Plugins never choose spacing

The plugin interface, the WebAssembly Interface Types (WIT) files in `crates/plugin-sdk/wit`, has no spacing, gap, padding, margin or density field. The widget kit decides every distance a plugin's view gets: a run of buttons sits `gap_inline` apart, and stacked nodes sit `gap_stack` apart. If plugins ever need a say, the interface gets a closed choice of two or three values, as Primer's Stack takes `condensed`, `normal` or `spacious`, never a number.

## Add a step or a role

To add a step, add its `SPACE_*` constant to `theme.rs`, add it to the table above, and update `theme::the_spacing_scale_is_the_adopted_one`. To add a role, add its field to `Spacing`, give it a value in every density instance, and add it to both tables. Leave existing names alone.

## Tests that enforce the rules

The `app-ui` integration tests check the rules:

- `spacing::no_unnamed_spacing_literals` reads `crates/app-ui/src` and names the file and line of each number passed to `add_space`, `Margin::same`, `Margin::symmetric`, `Popup::gap`, `menu_margin` or `window_margin`, assigned to `item_spacing`, `button_padding`, `icon_spacing`, `menu_spacing` or `indent`, or held by a constant whose name contains `GAP`, `SPACING`, `PAD`, `MARGIN` or `INSET`. `theme.rs` and `platform_metrics.rs` are exempt.
- `spacing::half_steps_use_roles` names each raw `SPACE_2` or `SPACE_6` outside `theme.rs` without a `// half-step:` reason.
- A seeded fixture for each of those two tests holds one of each mistake, and the tests check that the scan catches all of them.
- `spacing::the_plugin_interface_has_no_spacing` scans the WIT for spacing words.
- `plugin_view::layout_uses_roles` draws a plugin page under changed roles and checks that its gaps follow them.
- `theme::egui_spacing_comes_from_the_roles` reads egui's installed style.

The editor's own style in `crates/editor-egui/src/style` doesn't use the scale yet.

## Where the scale comes from

The scale comes from the research note *Spacing Scales in Design Systems* (2026-12-13), which compared Fluent, Primer, Atlassian, Material 3, Ant Design and Apple's platforms. Dense desktop systems keep 2 and 6 for component internals. Atlassian named its steps by size and had to rename them when it added 2 and 6, which is why Noura names each step by its value.
