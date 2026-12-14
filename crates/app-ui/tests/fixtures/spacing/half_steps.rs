// Raw half-steps, which `spacing::half_steps_use_roles` must catch unless
// a line says why. The lines marked `flagged` are the ones it names.

fn draw(ui: &mut Ui) {
    ui.add_space(SPACE_2); /* flagged */
    ui.add_space(SPACE_6); /* flagged */
    ui.add_space(SPACE_24);
    ui.add_space(roles.gap_tight);
    ui.add_space(SPACE_2); // half-step: the arrow belongs to its anchor
    ui.add_space(SPACE_6); /* flagged */ // half-step:
    let x = SPACE_2 + SPACE_4; /* flagged */
    // SPACE_6 in a comment is fine.
}
