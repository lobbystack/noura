//! Shared App UI Component Kit (`kit/`): Noura's canonical widgets and
//! surface primitives aligned with `theme.rs` tokens and `docs/design/spacing.md`.

pub(crate) mod alert;
pub(crate) mod badge;
pub(crate) mod button;
pub(crate) mod card;
pub(crate) mod checkbox;
pub(crate) mod dialog;
pub(crate) mod empty_state;
pub(crate) mod input;
pub(crate) mod popover;
pub(crate) mod segmented;
pub(crate) mod select;
pub(crate) mod separator;
pub(crate) mod spinner;
pub(crate) mod switch;
pub(crate) mod typography;

pub(crate) use alert::{Alert, AlertTone, alert, callout_frame, status_callout};
pub(crate) use badge::{badge, measure_role_badge, role_badge, status_badge};
pub(crate) use button::{Button, Size, Variant, primary_button};
pub(crate) use card::{Card, CardPadding, CardVariant, ListCard, ListRow, section_card};
pub(crate) use checkbox::{Checkbox, Radio};
#[cfg(test)]
pub(crate) use dialog::dialog_frame;
pub(crate) use dialog::{
    BACKDROP, BoundedModal, Dialog, DialogFooter, DialogSize, clicked_outside, dialog,
    dialog_footer, dialog_title,
};
pub(crate) use empty_state::{EmptyState, empty_state_with};
pub(crate) use input::{Input, SearchInput, Textarea, readonly_textarea};
#[cfg(test)]
pub(crate) use popover::menu_frame;
pub(crate) use popover::{
    Leading, MenuAction, MenuItem, MenuSeparator, Popover, destructive_menu_item, menu_item,
    menu_item_with, menu_item_with_action, menu_label, menu_separator, paint_mark,
};
pub(crate) use segmented::{segmented, segmented_toggles, segmented_toggles_width};
pub(crate) use select::{
    chevron_row, dropdown_open, dropdown_outlined, dropdown_width, setting_select,
};
pub(crate) use separator::{Separator, divider, hline};
pub(crate) use spinner::{ProgressBar, Spinner, loading, paint_spinner};
#[cfg(test)]
pub(crate) use switch::switch_off;
pub(crate) use switch::{SWITCH, paint_switch, switch, switch_icon_row, switch_row};
pub(crate) use typography::{
    Kbd, ScreenTitle, description, link_item, muted, row_label, section_heading, section_title,
};
