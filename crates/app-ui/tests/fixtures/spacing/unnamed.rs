// One of each way to write spacing as a number, which
// `spacing::no_unnamed_spacing_literals` must catch. The lines marked
// `flagged` are the ones it names; the others are fine.

const ROW_GAP: f32 = 6.0; // flagged
const CARD_PADDING: i8 = 12; // flagged
const SIDE_MARGIN: f32 = SPACE_16;
const ITEM_INSET: Vec2 = vec2(8.0, 0.0); // flagged
const ICON_SPACING: f32 = 4.0; // flagged

fn draw(ui: &mut Ui) {
    ui.add_space(12.0); // flagged
    ui.add_space(-1.0); // flagged
    ui.add_space(0.0);
    ui.add_space(roles.gap_stack);
    let frame = Frame::new().inner_margin(Margin::same(16)); // flagged
    let frame = Frame::new().inner_margin(Margin::symmetric(12, 0)); // flagged
    let frame = Frame::new().inner_margin(margin_xy(SPACE_12, SPACE_0));
    egui::Popup::menu(&button).gap(4.0); // flagged
    ui.spacing_mut().item_spacing = vec2(8.0, 8.0); // flagged
    ui.spacing_mut().item_spacing.x = 10.0; // flagged
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.spacing_mut().item_spacing.y = roles.gap_tight;
    style.spacing.button_padding = vec2(12.0, 0.0); // flagged
    style.spacing.icon_spacing = 4.0; // flagged
    style.spacing.menu_spacing = 2.0; // flagged
    style.spacing.indent = 18.0; // flagged
    style.spacing.menu_margin = Margin::same(6); // flagged
    style.spacing.window_margin = Margin::same(roles.inset_panel as i8);
}
