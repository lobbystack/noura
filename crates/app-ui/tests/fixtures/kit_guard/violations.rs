// Seeded fixture proving every kit_guard rule fires and `// kit-ok: <reason>`
// skips only the annotated line or the immediately following line.

fn sample(ui: &mut egui::Ui, flag: &mut bool, text: &mut String, pick: &mut u8) {
    let _ = ui.checkbox(flag, "raw"); // flagged
    let _ = ui.add(egui::Checkbox::new(flag, "raw")); // flagged
    let _ = ui.radio(*flag, "raw"); // flagged
    let _ = ui.radio_value(pick, 1, "raw"); // flagged
    let _ = egui::ComboBox::from_label("raw").show_ui(ui, |_| {}); // flagged
    let _ = ui.add(egui::Button::new("raw")); // flagged
    let _ = ui.button("raw"); // flagged
    let _ = ui.small_button("raw"); // flagged
    let _ = ui.add(egui::TextEdit::singleline(text)); // flagged
    let _ = ui.add(TextEdit::singleline(text)); // flagged
    let _ = egui::Frame::new().show(ui, |_| {}); // flagged
    let _ = Frame::group(ui.style()).show(ui, |_| {}); // flagged
    ui.separator(); // flagged
    let _ = egui::Modal::new(egui::Id::unique("m")); // flagged
    let _ = Modal::new(egui::Id::unique("m2")); // flagged
    let _ = egui::Popup::menu(&response); // flagged
    let _ = Popup::from_response(&response); // flagged
    let _ = egui::accesskit::HasPopup::Menu;
    ui.horizontal(|_| {}); // flagged
    ui.horizontal_centered(|_| {}); // flagged
    ui.horizontal_wrapped(|_| {}); // flagged

    // Empty reason must NOT suppress the violation:
    // kit-ok:
    let _ = ui.button("still flagged"); // flagged

    // Valid inline escape hatch skips only this line:
    let _ = ui.button("allowed"); // kit-ok: seeded inline allow
    let _ = ui.button("next line must fail"); // flagged

    // Valid preceding-line escape hatch skips only the immediately next line:
    // kit-ok: seeded prev-line allow
    ui.horizontal(|_| {});
    ui.horizontal(|_| {}); // flagged
}

fn alert() {} // flagged
fn status_badge() {} // flagged
fn key_cap() {} // flagged
