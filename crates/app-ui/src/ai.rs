//! What the kernel draws for AI: the AI section of Settings, where you
//! connect a provider by pasting its key, which goes to the credential
//! store, the switch that says whether Noura asks before the AI changes
//! your workspace, and the prompt that asks before such a tool call runs.
//! Plugins draw none of them, so no plugin can allow its own tool calls
//! or read a key.

use app_core::{
    AiProviderChoice, AiProviderInput, AiProviderRow, App, ChatGptStatus, approvals::ApprovalScope,
};
use egui::{Frame, Id, Margin, RichText, Stroke, TextEdit, Ui, UiBuilder, accesskit::Role};
use zeroize::Zeroizing;

use crate::{
    common::{Btn, NodeBounds, Size, Variant, badge},
    theme::Palette,
};

/// What the AI section remembers between frames.
#[derive(Default)]
pub(crate) struct AiSettingsView {
    /// The row you opened.
    open: Option<OpenRow>,
    /// The key being pasted in the open row. It leaves memory when the
    /// row closes or the key saves.
    key: Zeroizing<String>,
    /// Local or custom's fields.
    custom: CustomForm,
    /// Why the last change to a provider didn't go in.
    problem: Option<String>,
    /// Why the last flip of the asking switch didn't go in.
    asking_problem: Option<String>,
    /// What you typed in Search providers.
    search: String,
}

/// A row of the Providers list you can open.
#[derive(Clone, PartialEq, Eq)]
enum OpenRow {
    /// A catalog provider, by its catalog ID.
    Provider(String),
    /// Local or custom: providers that need an address, Ollama and
    /// servers that speak OpenAI's interface.
    Custom,
}

/// The providers the list shows for `query`: with none, the featured
/// ones and any other you connected; otherwise each whose name or ID
/// holds it, ignoring case.
fn shown_choices<'a>(choices: &'a [AiProviderChoice], query: &str) -> Vec<&'a AiProviderChoice> {
    let query = query.trim().to_lowercase();
    choices
        .iter()
        .filter(|choice| {
            if query.is_empty() {
                choice.featured || choice.connected
            } else {
                choice.name.to_lowercase().contains(&query)
                    || choice.id.to_lowercase().contains(&query)
            }
        })
        .collect()
}

/// Local or custom's fields: only what such a provider needs.
#[derive(Default)]
struct CustomForm {
    /// A server that speaks OpenAI's interface rather than Ollama.
    compatible: bool,
    address: String,
    model: String,
    key: Zeroizing<String>,
}

/// A change to one provider, by its ID.
enum Change {
    RemoveKey(String),
    Remove(String),
}

impl Change {
    fn apply(self, app: &mut App) -> Result<(), app_core::AppError> {
        match self {
            Self::RemoveKey(id) => app.remove_ai_provider_key(&id),
            Self::Remove(id) => app.remove_ai_provider(&id),
        }
    }
}

/// A section's title with an optional button at its end, then a line
/// under it, as the legacy AI settings drew its sections.
fn section_title(ui: &mut Ui, title: &str, text: Option<&str>) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::common::field_label(ui, title);
        if let Some(text) = text {
            crate::common::muted(ui, text);
        }
    });
    ui.add_space(16.0);
    ui.separator();
}

/// A divider between two rows of a section's list.
fn row_line(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let y = ui.cursor().top();
    ui.painter()
        .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, palette.border));
}

/// A row you open and close: its name, a badge at its end and a caret.
/// Returns whether you clicked it.
fn provider_row(ui: &mut Ui, name: &str, badge_text: Option<&str>, open: bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(
                rect,
                crate::theme::radius(1.0),
                palette.muted.gamma_multiply(0.5),
            );
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, crate::theme::radius(1.0), &palette);
        }
        let title = painter.layout_no_wrap(
            name.to_owned(),
            crate::theme::font(
                ui.ctx(),
                crate::theme::BODY_SIZE,
                crate::theme::Weight::Medium,
            ),
            palette.foreground,
        );
        painter.galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - title.size().y / 2.0),
            title,
            palette.foreground,
        );
        let caret = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0, rect.center().y),
            egui::vec2(16.0, 16.0),
        );
        let icon = if open {
            crate::icons::CARET_DOWN
        } else {
            crate::icons::CARET_RIGHT
        };
        crate::icons::paint(painter, icon, caret, palette.muted_foreground, false);
    }
    if let Some(text) = badge_text {
        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            crate::theme::font(
                ui.ctx(),
                crate::theme::SUPPORTING_SIZE,
                crate::theme::Weight::Medium,
            ),
            palette.foreground,
        );
        let width = galley.size().x + 16.0;
        let badge_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 32.0 - width / 2.0, rect.center().y),
            egui::vec2(width, 20.0),
        );
        let mut badge_ui = ui.new_child(UiBuilder::new().max_rect(badge_rect));
        badge(&mut badge_ui, text);
    }
    response.clicked()
}

/// The open row's key field: its title with a key icon, what to paste,
/// the field and Save key, then Remove key once it is connected. Returns
/// whether you saved the key.
fn key_field(
    ui: &mut Ui,
    name: &str,
    key: &mut Zeroizing<String>,
    connected: bool,
    remove: &mut bool,
) -> bool {
    let mut save = false;
    Frame::new()
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 0,
            bottom: 16,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                let palette = Palette::of(ui.ctx());
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                crate::icons::paint(
                    ui.painter(),
                    crate::icons::KEY,
                    rect,
                    palette.foreground,
                    false,
                );
                crate::common::field_label(ui, name);
            });
            ui.horizontal(|ui| {
                let button = Btn::new("Save key")
                    .variant(Variant::Default)
                    .enabled(!key.trim().is_empty());
                let field = ui
                    .add(
                        TextEdit::singleline(&mut **key)
                            .password(true)
                            .hint_text("sk-...")
                            .desired_width(button.room_before(ui)),
                    )
                    .accessible_name("API key");
                save |= field.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    && !key.trim().is_empty();
                save |= button.show(ui).clicked();
            });
            if connected {
                *remove = Btn::new("Remove key")
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked();
            }
        });
    save
}

/// The AI section of Settings: the providers Noura connects to, each
/// opening a key field, then Local or custom, then what each provider
/// may read in the open workspace.
pub(crate) fn settings(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView) {
    // The rows below set their own spacing; what follows on the page, such
    // as the Web search card, gets its spacing back.
    ui.scope(|ui| providers(ui, app, view));
}

fn providers(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView) {
    if let Some(problem) = app.ai_settings_problem() {
        alert(ui, &problem);
        return;
    }
    let rows = app.ai_providers();
    let choices = app.ai_provider_choices();
    let chatgpt = app.chatgpt_status();
    if chatgpt.first_sign_in {
        plan_notice(ui, app);
    }
    let mut change = None;
    ui.spacing_mut().item_spacing.y = 8.0;
    section_title(ui, "Providers", None);
    if let Some(problem) = &view.problem {
        alert(ui, problem);
    }
    ui.add(
        TextEdit::singleline(&mut view.search)
            .hint_text("Search providers")
            .desired_width(f32::INFINITY),
    )
    .accessible_name("Search providers");
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut toggled = None;
    let mut connect = None;
    let shown = shown_choices(&choices, &view.search);
    if shown.is_empty() {
        Frame::new()
            .inner_margin(Margin::symmetric(8, 16))
            .show(ui, |ui| crate::common::muted(ui, "No providers"));
    }
    for (index, choice) in shown.into_iter().enumerate() {
        if index > 0 {
            row_line(ui);
        }
        let row = OpenRow::Provider(choice.id.to_owned());
        let open = view.open.as_ref() == Some(&row);
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(choice.name);
        ui.push_id(("ai-provider", choice.id), |ui| {
            ui.bounded_scope(builder, |ui| {
                // Only a connected provider says so. OpenAI says when your
                // ChatGPT plan answers in place of a key.
                let plan = choice.id == "openai" && chatgpt.signed_in;
                let status = if choice.connected {
                    Some("Connected")
                } else {
                    plan.then_some("ChatGPT plan")
                };
                if provider_row(ui, choice.name, status, open) {
                    toggled = Some(row);
                }
                if open && choice.id == "openai" {
                    chatgpt_plan(ui, app, &chatgpt);
                }
                if open {
                    let mut remove = false;
                    if key_field(
                        ui,
                        choice.name,
                        &mut view.key,
                        choice.connected,
                        &mut remove,
                    ) {
                        connect = Some(choice.id);
                    }
                    if remove && let Some(id) = &choice.provider {
                        change = Some(Change::RemoveKey(id.clone()));
                    }
                }
            });
        });
    }
    // Local or custom, last: providers that need an address.
    row_line(ui);
    // Your ChatGPT plan shows under OpenAI.
    let custom_rows: Vec<&AiProviderRow> = rows
        .iter()
        .filter(|row| row.kind != "chatgpt")
        .filter(|row| {
            !choices
                .iter()
                .any(|choice| choice.provider.as_deref() == Some(row.id.as_str()))
        })
        .collect();
    let open = view.open == Some(OpenRow::Custom);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label("Local or custom");
    ui.bounded_scope(builder, |ui| {
        let count = (!custom_rows.is_empty()).then(|| format!("{} set up", custom_rows.len()));
        let status = count.as_deref();
        if provider_row(ui, "Local or custom", status, open) {
            toggled = Some(OpenRow::Custom);
        }
        if open {
            for row in &custom_rows {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&row.name).size(crate::theme::BODY_SIZE));
                    crate::common::muted(ui, &row.model);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = format!("Remove {}", row.name);
                        let response = Btn::new("Remove")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .show(ui);
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_label(label);
                        });
                        if response.clicked() {
                            change = Some(Change::Remove(row.id.clone()));
                        }
                    });
                });
            }
            if custom_form(ui, app, &mut view.custom, &mut view.problem) {
                view.open = None;
            }
        }
    });
    if let Some(id) = connect {
        match app.connect_ai_provider(id, &view.key) {
            Ok(_) => {
                view.problem = None;
                view.key = Zeroizing::new(String::new());
                view.open = None;
            }
            Err(error) => view.problem = Some(error.message),
        }
    }
    if let Some(row) = toggled {
        view.key = Zeroizing::new(String::new());
        view.open = (view.open.as_ref() != Some(&row)).then_some(row);
    }

    if let Some(change) = change {
        view.problem = change.apply(app).err().map(|error| error.message);
    }
}

/// Continue with ChatGPT, in the OpenAI row beside the key field: the
/// button, then the browser to finish in, then the plan in use with
/// Manage usage and Sign out, following OpenAI's guidelines for apps that
/// use your ChatGPT plan.
fn chatgpt_plan(ui: &mut Ui, app: &mut App, status: &ChatGptStatus) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label("ChatGPT plan");
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: 8,
                right: 8,
                top: 0,
                bottom: 16,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if let Some(problem) = &status.problem {
                    alert(ui, problem);
                }
                if status.signed_in {
                    ui.horizontal(|ui| {
                        crate::common::field_label(ui, "Using ChatGPT plan");
                        if let Some(email) = &status.email {
                            crate::common::muted(ui, email);
                        }
                    });
                    ui.horizontal(|ui| {
                        if Btn::new("Manage usage")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            app.open_chatgpt_usage();
                        }
                        if Btn::new("Sign out")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            app.sign_out_chatgpt();
                        }
                    });
                } else if status.waiting {
                    ui.horizontal(|ui| {
                        crate::common::muted(ui, "Finish in your browser.");
                        if Btn::new("Cancel")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            app.cancel_chatgpt_sign_in();
                        }
                    });
                } else if Btn::new("Continue with ChatGPT")
                    .variant(Variant::Default)
                    .show(ui)
                    .clicked()
                {
                    app.sign_in_with_chatgpt();
                }
            });
    });
}

/// The notice after your first ChatGPT sign-in, once: Noura now uses
/// your plan, and where to manage it.
fn plan_notice(ui: &mut Ui, app: &mut App) {
    let title = "You're using your ChatGPT plan";
    let mut manage = false;
    let mut done = false;
    let modal =
        crate::common::dialog(ui.ctx(), Id::unique("chatgpt-plan-notice")).show(ui.ctx(), |ui| {
            let builder = UiBuilder::new()
                .accessibility_role(Role::Dialog)
                .accessibility_label(title);
            ui.bounded_scope(builder, |ui| {
                ui.set_width(400.0);
                crate::common::dialog_title(ui, title);
                ui.add_space(4.0);
                ui.label("Requests to ChatGPT in Noura count toward your plan.");
                let pressed = crate::common::dialog_footer(
                    ui,
                    vec![
                        Btn::new("Manage usage"),
                        Btn::new("Got it").variant(Variant::Default),
                    ],
                );
                manage = pressed[0].clicked();
                done = pressed[1].clicked();
            });
        });
    if manage {
        app.open_chatgpt_usage();
    }
    // Escape closes this notice, not the Settings under it.
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if done || manage || modal.should_close() {
        app.dismiss_chatgpt_notice();
    }
}

/// Local or custom's form: Ollama or a server that speaks OpenAI's
/// interface, its address, its model and, for the latter, its key.
/// Returns whether it saved.
fn custom_form(
    ui: &mut Ui,
    app: &mut App,
    form: &mut CustomForm,
    problem: &mut Option<String>,
) -> bool {
    let mut saved = false;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Form)
        .accessibility_label("Add a local or custom provider");
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: 8,
                right: 8,
                top: 8,
                bottom: 16,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let mut compatible = form.compatible;
                let builder = UiBuilder::new()
                    .accessibility_role(Role::RadioGroup)
                    .accessibility_label("Server");
                ui.bounded_scope(builder, |ui| {
                    crate::common::segmented(
                        ui,
                        &[(false, "Ollama"), (true, "OpenAI-compatible")],
                        &mut compatible,
                    );
                });
                form.compatible = compatible;
                let hint = if form.compatible {
                    "https://"
                } else {
                    "http://localhost:11434/v1/"
                };
                ui.add(
                    TextEdit::singleline(&mut form.address)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                )
                .accessible_name("Address");
                ui.add(
                    TextEdit::singleline(&mut form.model)
                        .hint_text("Model")
                        .desired_width(f32::INFINITY),
                )
                .accessible_name("Model");
                if form.compatible {
                    ui.add(
                        TextEdit::singleline(&mut *form.key)
                            .password(true)
                            .hint_text("sk-...")
                            .desired_width(f32::INFINITY),
                    )
                    .accessible_name("API key");
                }
                let ready = !form.model.trim().is_empty()
                    && (!form.compatible || !form.address.trim().is_empty());
                if Btn::new("Save provider")
                    .variant(Variant::Default)
                    .enabled(ready)
                    .show(ui)
                    .clicked()
                {
                    let (kind, name) = if form.compatible {
                        ("openai", "Custom")
                    } else {
                        ("ollama", "Ollama")
                    };
                    let address = form.address.trim();
                    let endpoint = match address {
                        "" => Some("http://localhost:11434/v1/".to_owned()),
                        address => Some(address.to_owned()),
                    };
                    let key = (form.compatible && !form.key.trim().is_empty())
                        .then(|| (*form.key).clone());
                    let result = app.save_ai_provider(AiProviderInput {
                        id: None,
                        name: name.to_owned(),
                        kind: kind.to_owned(),
                        model: form.model.trim().to_owned(),
                        endpoint,
                        enabled: true,
                        key,
                        context_window: None,
                    });
                    match result {
                        Ok(_) => {
                            *form = CustomForm::default();
                            *problem = None;
                            saved = true;
                        }
                        Err(error) => *problem = Some(error.message),
                    }
                }
            });
    });
    saved
}

pub(crate) fn alert(ui: &mut Ui, message: &str) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new().accessibility_role(Role::Alert);
    ui.bounded_scope(builder, |ui| {
        ui.label(RichText::new(message).color(palette.destructive));
    });
}

/// The label of the switch that says whether a chat asks before each call
/// to a tool that may change the workspace.
pub(crate) const ASK_BEFORE_CHANGES: &str = "Ask before the AI changes your workspace";

/// The AI plugin's switch for whether a chat asks before each call to a
/// tool that may change the workspace. Read-only tools never ask.
pub(crate) fn asking(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView) {
    let mut on = app.ai_asks_before_changes();
    let mut flipped = false;
    crate::common::settings_card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let width = (ui.available_width() - 32.0 - 16.0).max(0.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::common::field_label(ui, ASK_BEFORE_CHANGES);
                if let Some(problem) = &view.asking_problem {
                    alert(ui, problem);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                flipped = crate::common::switch(ui, &mut on, ASK_BEFORE_CHANGES, true).changed();
            });
        });
    });
    if flipped {
        view.asking_problem = app
            .set_ai_asks_before_changes(on)
            .err()
            .map(|error| error.message);
    }
}

/// What the approval sheet remembers between frames.
#[derive(Default)]
pub(crate) struct ToolPromptView {
    /// The run and the call the sheet asked about last frame.
    asking: Option<(String, String)>,
    /// The scope picked, Once until you pick another.
    scope: Option<ApprovalScope>,
    /// What the timed segment reads: 1 hour, or Today from its menu.
    timed: Option<ApprovalScope>,
}

/// The tallest the sheet draws a call's arguments before they scroll.
const TOOL_INPUT_HEIGHT: f32 = 240.0;

/// The approval sheet (ADR 0009): a kernel dialog that asks before a tool
/// call runs. Its title is the action in the kernel's words, with the Orb
/// and the run under it, then the call's full arguments, the plugin and
/// the tool, and the scope to allow it for: Once, This run, 1 hour (with
/// Today in its menu) and, when the Orb's file can hold what it asks for,
/// Always. It opens on Deny, and Escape or a click outside it denies.
pub(crate) fn tool_prompt(ui: &mut Ui, app: &mut App, view: &mut ToolPromptView) {
    let Some(prompt) = app.ai_tool_prompt() else {
        view.asking = None;
        return;
    };
    let asking = (prompt.run.clone(), prompt.call.clone());
    let opened = view.asking.as_ref() != Some(&asking);
    if opened {
        view.scope = Some(ApprovalScope::Once);
        view.timed = Some(ApprovalScope::Hour);
    }
    view.asking = Some(asking);
    let title = prompt.title.clone();
    let mut answer = None;
    let modal = crate::common::dialog(ui.ctx(), Id::unique("ai-tool")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::AlertDialog)
            .accessibility_label(&title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(440.0);
            crate::common::dialog_title(ui, &title);
            let under = if prompt.run_title.trim().is_empty() {
                prompt.orb.clone()
            } else {
                format!("{} · {}", prompt.orb, prompt.run_title)
            };
            crate::common::muted(ui, &under);
            ui.add_space(12.0);
            arguments(ui, &prompt);
            ui.add_space(8.0);
            crate::common::muted(ui, &format!("{} · {}", prompt.plugin_name, prompt.tool));
            ui.add_space(12.0);
            scope_control(ui, &prompt, view);
            let pressed = crate::common::dialog_footer(
                ui,
                vec![
                    Btn::new("Deny"),
                    Btn::new("Allow").variant(Variant::Default),
                ],
            );
            if opened {
                pressed[0].request_focus();
            }
            if pressed[0].clicked() {
                answer = Some(None);
            }
            if pressed[1].clicked() {
                answer = Some(Some(view.scope.unwrap_or(ApprovalScope::Once)));
            }
        });
    });
    if answer.is_none() && crate::common::clicked_outside(&modal) {
        answer = Some(None);
    }
    if let Some(scope) = answer {
        // The call runs or stops as you answered either way; app-core logs
        // an approval it couldn't keep for later calls.
        let _ = app.answer_ai_approval(&prompt, scope);
    }
}

/// The call's full arguments: one field each, by the names the tool's
/// schema gives them, or the arguments as JSON when it names none.
fn arguments(ui: &mut Ui, prompt: &app_core::AiToolPrompt) {
    egui::ScrollArea::vertical()
        .id_salt("ai-tool-input")
        .max_height(TOOL_INPUT_HEIGHT)
        .show(ui, |ui| {
            if prompt.fields.is_empty() {
                ui.add(egui::Label::new(RichText::new(&prompt.input).monospace()).wrap())
                    .accessible_name(&prompt.input);
                return;
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            for (index, (name, value)) in prompt.fields.iter().enumerate() {
                if index > 0 {
                    ui.add_space(6.0);
                }
                crate::common::muted(ui, name);
                ui.add(egui::Label::new(value).wrap())
                    .accessible_name(format!("{name}: {value}"));
            }
        });
}

/// The scope control: a radio group named "Allow for", whose timed
/// segment opens a menu with 1 hour and Today once it's picked.
fn scope_control(ui: &mut Ui, prompt: &app_core::AiToolPrompt, view: &mut ToolPromptView) {
    let timed = view.timed.unwrap_or(ApprovalScope::Hour);
    let mut options: Vec<(ApprovalScope, &str, Option<crate::icons::Icon>)> = Vec::new();
    for scope in &prompt.scopes {
        match scope {
            ApprovalScope::Hour => {
                options.push((timed, timed.label(), Some(crate::icons::CARET_DOWN)));
            }
            ApprovalScope::Today => {}
            other => options.push((*other, other.label(), None)),
        }
    }
    let mut chosen = view.scope.unwrap_or(ApprovalScope::Once);
    // The timed segment stands for whichever time you picked last.
    if matches!(chosen, ApprovalScope::Hour | ApprovalScope::Today) {
        chosen = timed;
    }
    let was = chosen;
    let builder = UiBuilder::new()
        .accessibility_role(Role::RadioGroup)
        .accessibility_label("Allow for");
    let responses = ui
        .bounded_scope(builder, |ui| {
            crate::common::segmented_responses(ui, &options, &mut chosen).1
        })
        .inner;
    view.scope = Some(chosen);
    let Some(index) = options
        .iter()
        .position(|(scope, _, _)| matches!(scope, ApprovalScope::Hour | ApprovalScope::Today))
    else {
        return;
    };
    let segment = &responses[index];
    ui.ctx().accesskit_node_builder(segment.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let mut picked = None;
    // A click on the timed segment once it's picked opens its menu.
    let open = segment.clicked() && matches!(was, ApprovalScope::Hour | ApprovalScope::Today);
    egui::Popup::from_response(segment)
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .open_memory(open.then_some(egui::SetOpenCommand::Bool(true)))
        .frame(crate::common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_START)
        .gap(4.0)
        .show(|ui| {
            ui.set_width(140.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for scope in [ApprovalScope::Hour, ApprovalScope::Today] {
                if crate::common::menu_item(ui, None, scope.label(), None, scope == timed, true)
                    .clicked()
                {
                    picked = Some(scope);
                    ui.close();
                }
            }
        });
    if let Some(scope) = picked {
        view.timed = Some(scope);
        view.scope = Some(scope);
    }
}

/// What the Orb review sheet remembers between frames.
#[derive(Default)]
pub(crate) struct OrbReviewView {
    /// The Orb the sheet showed last frame.
    showing: Option<String>,
}

/// The title of the sheet that asks whether an Orb may run again.
pub(crate) fn orb_review_title(title: &str) -> String {
    format!("{title} is paused")
}

/// The sheet that shows why an Orb waits for review and what changed in
/// what it may do, a plus before each addition and a minus before each
/// removal. It starts on Keep paused, and Escape or a click outside it
/// keeps the Orb paused. Approve signs a grant on this device.
pub(crate) fn orb_review(ui: &mut Ui, app: &mut App, view: &mut OrbReviewView) {
    let Some(review) = app.orb_review() else {
        view.showing = None;
        return;
    };
    let opened = view.showing.as_deref() != Some(review.orb_id.as_str());
    view.showing = Some(review.orb_id.clone());
    let title = orb_review_title(&review.title);
    let mut answer = None;
    let modal = crate::common::dialog(ui.ctx(), Id::unique("orb-review")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::AlertDialog)
            .accessibility_label(&title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(440.0);
            crate::common::dialog_title(ui, &title);
            crate::common::muted(ui, &review.reason);
            if !review.lines.is_empty() {
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt("orb-review-lines")
                    .max_height(TOOL_INPUT_HEIGHT)
                    .show(ui, |ui| {
                        for line in &review.lines {
                            let sign = if line.added { "+" } else { "−" };
                            ui.label(format!("{sign}  {}", line.text));
                        }
                    });
            }
            let pressed = crate::common::dialog_footer(
                ui,
                vec![
                    Btn::new("Keep paused"),
                    Btn::new("Approve").variant(Variant::Default),
                ],
            );
            if opened {
                pressed[0].request_focus();
            }
            if pressed[0].clicked() {
                answer = Some(false);
            }
            if pressed[1].clicked() {
                answer = Some(true);
            }
        });
    });
    if answer.is_none() && crate::common::clicked_outside(&modal) {
        answer = Some(false);
    }
    if let Some(approve) = answer {
        // A review that no longer applies, as when the Orb went, just
        // closes.
        let _ = app.answer_orb_review(&review.orb_id, approve);
    }
}
