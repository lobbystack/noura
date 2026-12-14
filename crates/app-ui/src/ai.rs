//! What the kernel draws for AI: the providers and models on the AI
//! plugin's page in Plugins, where you connect a provider by pasting its
//! key, which goes to the credential store, and choose which of its
//! models the pickers offer; the approval sheet that asks before a call
//! runs; and the review sheet of an Orb that waits for review. Plugins
//! draw none of them, so no plugin can allow its own tool calls, approve
//! an Orb or read a key. The default Orb's Ask before changes lives in
//! its panel.

use std::collections::{BTreeSet, HashMap};

use app_core::{
    AiProviderChoice, AiProviderInput, AiProviderModel, AiProviderRow, App, ChatGptStatus,
    approvals::ApprovalScope,
};
use egui::{
    Frame, Id, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui, UiBuilder, accesskit::Role,
    pos2, vec2,
};
use zeroize::Zeroizing;

use crate::theme::{SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_32, margin_xy};
use crate::{
    common::{Btn, NodeBounds, Size, Variant, badge},
    icons,
    theme::{BODY_SIZE, Palette, SUPPORTING_SIZE, Weight, font, radius},
};

/// The height of a provider's row.
const ROW_HEIGHT: f32 = 48.0;
/// The height of a model's row under its provider.
const MODEL_ROW_HEIGHT: f32 = 40.0;
/// How far a model's name sits in from its provider's.
const MODEL_INDENT: f32 = 24.0;

/// What the AI providers and models remember between frames.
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
    /// What you typed in Search providers.
    search: String,
    /// What you typed in Search models.
    model_search: String,
    /// The providers whose models show, by ID.
    models_open: BTreeSet<String>,
    /// Each provider's models, read again once its row changes.
    models: HashMap<String, Listed>,
    /// Why the last change to a model didn't go in.
    models_problem: Option<String>,
}

/// One provider's models as the Models list last read them.
struct Listed {
    /// The provider's row they were read for.
    row: AiProviderRow,
    models: Vec<AiProviderModel>,
    /// Each model's name and ID in lower case, for Search models.
    folded: Vec<String>,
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

/// A change to a provider's models, by the provider's ID.
enum ModelChange {
    One {
        provider: String,
        model: String,
        on: bool,
    },
    All {
        provider: String,
        on: bool,
    },
}

/// A part's title, such as Providers, with the space under it.
pub(crate) fn section_title(ui: &mut Ui, title: &str) {
    crate::common::field_label(ui, title);
    ui.add_space(SPACE_4);
}

/// The space between two parts, such as Providers and Models.
pub(crate) const SECTION_GAP: f32 = SPACE_32;

/// A divider between two rows of a section's list.
fn row_line(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let y = ui.cursor().top();
    ui.painter()
        .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, palette.border));
}

/// A search field the width of the section.
fn search_field(ui: &mut Ui, text: &mut String, label: &str) {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(label)
            .desired_width(f32::INFINITY),
    )
    .accessible_name(label);
}

/// A row you open and close: its name, a badge at its end and a caret.
/// Returns whether you clicked it.
pub(crate) fn provider_row(ui: &mut Ui, name: &str, badge_text: Option<&str>, open: bool) -> bool {
    row(ui, name, badge_text, open, false).0
}

/// A row you open and close, as [`provider_row`], that can also hold a
/// More button before its caret. Returns whether you clicked the row,
/// and More's response when it has one.
fn row(
    ui: &mut Ui,
    name: &str,
    badge_text: Option<&str>,
    open: bool,
    more: bool,
) -> (bool, Option<egui::Response>) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    // The caret, then More, then the badge, from the row's end.
    let caret =
        Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(16.0, 16.0));
    let more_rect = Rect::from_center_size(
        pos2(caret.left() - 8.0 - 14.0, rect.center().y),
        vec2(28.0, 28.0),
    );
    let end = if more {
        more_rect.left() - 8.0
    } else {
        caret.left() - 8.0
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, radius(1.0), palette.muted.gamma_multiply(0.5));
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, radius(1.0), &palette);
        }
        let title = painter.layout_no_wrap(
            name.to_owned(),
            font(ui.ctx(), BODY_SIZE, Weight::Medium),
            palette.foreground,
        );
        painter.galley(
            pos2(rect.left() + 8.0, rect.center().y - title.size().y / 2.0),
            title,
            palette.foreground,
        );
        let icon = if open {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        };
        icons::paint(painter, icon, caret, palette.muted_foreground, false);
    }
    if let Some(text) = badge_text {
        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
            palette.foreground,
        );
        let width = galley.size().x + 16.0;
        let badge_rect =
            Rect::from_center_size(pos2(end - width / 2.0, rect.center().y), vec2(width, 20.0));
        let mut badge_ui = ui.new_child(UiBuilder::new().max_rect(badge_rect));
        badge(&mut badge_ui, text);
    }
    let more = more.then(|| {
        let mut more_ui = ui.new_child(UiBuilder::new().max_rect(more_rect));
        Btn::icon_only(icons::MORE, "More")
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(&mut more_ui)
    });
    (response.clicked(), more)
}

/// The open row's key field: a key icon and its label, the field and
/// Save key, then Remove key once there is a key. `hint` shows in the
/// empty field. Returns whether you saved the key.
pub(crate) fn key_field(
    ui: &mut Ui,
    key: &mut Zeroizing<String>,
    hint: &str,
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
            ui.spacing_mut().item_spacing.y = SPACE_8;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let palette = Palette::of(ui.ctx());
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(
                    ui.painter(),
                    icons::KEY,
                    rect,
                    palette.muted_foreground,
                    false,
                );
                crate::common::field_label(ui, "API key");
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new("Save key")
                    .variant(Variant::Default)
                    .enabled(!key.trim().is_empty());
                let field = ui
                    .add(
                        TextEdit::singleline(&mut **key)
                            .password(true)
                            .hint_text(hint)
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

/// The AI providers and their models, as the AI plugin's page in
/// Settings shows them: the providers Noura connects to, each opening a
/// key field, then Local or custom, then each connected provider's
/// models with a switch on each.
pub(crate) fn settings(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView) {
    // The rows below set their own spacing; what follows on the page, such
    // as the Web search card, gets its spacing back.
    ui.scope(|ui| providers_and_models(ui, app, view));
}

fn providers_and_models(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView) {
    if let Some(problem) = app.ai_settings_problem() {
        alert(ui, &problem);
        return;
    }
    let rows = app.ai_providers();
    providers(ui, app, view, &rows);
    // Read again: a key saved above adds a provider.
    let rows = app.ai_providers();
    if !rows.is_empty() {
        ui.add_space(SECTION_GAP);
        models(ui, app, view, &rows);
    }
}

/// The Providers part: Search providers, then the catalog's providers,
/// then Local or custom.
fn providers(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView, rows: &[AiProviderRow]) {
    let choices = app.ai_provider_choices();
    let chatgpt = app.chatgpt_status();
    if chatgpt.first_sign_in {
        plan_notice(ui, app);
    }
    let mut change = None;
    ui.spacing_mut().item_spacing.y = SPACE_8;
    section_title(ui, "Providers");
    if let Some(problem) = &view.problem {
        alert(ui, problem);
    }
    search_field(ui, &mut view.search, "Search providers");
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut toggled = None;
    let mut connect = None;
    let shown = shown_choices(&choices, &view.search);
    if shown.is_empty() {
        Frame::new()
            .inner_margin(margin_xy(SPACE_8, SPACE_16))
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
                    if key_field(ui, &mut view.key, "sk-...", choice.connected, &mut remove) {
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
                    ui.add_space(SPACE_8);
                    ui.label(RichText::new(&row.name).size(BODY_SIZE));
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
                ui.spacing_mut().item_spacing.y = SPACE_8;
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
                } else {
                    if Btn::new("Continue with ChatGPT")
                        .variant(Variant::Default)
                        .show(ui)
                        .clicked()
                    {
                        app.sign_in_with_chatgpt();
                    }
                    // OpenAI shares only Plus and Pro plans, so say so
                    // before its consent page turns a free account away.
                    crate::common::muted(ui, app_core::CHATGPT_PLANS_NEEDED);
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
                ui.add_space(SPACE_4);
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

/// The models of the provider `row`, read again only once the row
/// changed, as turning a model off changes it.
fn listed<'a>(
    cache: &'a mut HashMap<String, Listed>,
    app: &App,
    row: &AiProviderRow,
) -> &'a Listed {
    let stale = cache.get(&row.id).is_none_or(|listed| listed.row != *row);
    if stale {
        let models = app.ai_provider_models(&row.id);
        let folded = models
            .iter()
            .map(|model| format!("{} {}", model.name, model.id).to_lowercase())
            .collect();
        cache.insert(
            row.id.clone(),
            Listed {
                row: row.clone(),
                models,
                folded,
            },
        );
    }
    &cache[&row.id]
}

/// The Models part: Search models, then a row for each provider you set
/// up that opens its models, each with a switch. While you search, every
/// provider with a matching model shows it.
fn models(ui: &mut Ui, app: &mut App, view: &mut AiSettingsView, rows: &[AiProviderRow]) {
    view.models
        .retain(|id, _| rows.iter().any(|row| row.id == *id));
    ui.spacing_mut().item_spacing.y = SPACE_8;
    section_title(ui, "Models");
    if let Some(problem) = &view.models_problem {
        alert(ui, problem);
    }
    search_field(ui, &mut view.model_search, "Search models");
    ui.spacing_mut().item_spacing.y = 0.0;
    let query = view.model_search.trim().to_lowercase();
    let searching = !query.is_empty();
    let mut change = None;
    let mut toggled = None;
    let mut shown_any = false;
    for row in rows {
        let listed = listed(&mut view.models, app, row);
        let matching: Vec<&AiProviderModel> = listed
            .models
            .iter()
            .zip(&listed.folded)
            .filter(|(_, folded)| folded.contains(&query))
            .map(|(model, _)| model)
            .collect();
        if searching && matching.is_empty() {
            continue;
        }
        if shown_any {
            row_line(ui);
        }
        shown_any = true;
        let open = searching || view.models_open.contains(&row.id);
        let label = format!("{} models", row.name);
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(&label);
        ui.push_id(("ai-models", &row.id), |ui| {
            ui.bounded_scope(builder, |ui| {
                let (clicked, more) = self::row(ui, &row.name, None, open, true);
                if clicked {
                    toggled = Some(row.id.clone());
                }
                if let Some(more) = more {
                    let id = row.id.clone();
                    more_menu(ui, &more, &mut change, id);
                }
                if open {
                    if let Some(chosen) = model_rows(ui, &matching) {
                        change = Some(ModelChange::One {
                            provider: row.id.clone(),
                            model: chosen.0,
                            on: chosen.1,
                        });
                    }
                    ui.add_space(SPACE_8);
                }
            });
        });
    }
    if !shown_any {
        Frame::new()
            .inner_margin(margin_xy(SPACE_8, SPACE_16))
            .show(ui, |ui| crate::common::muted(ui, "No models"));
    }
    if let Some(id) = toggled
        && !view.models_open.remove(&id)
    {
        view.models_open.insert(id);
    }
    let Some(change) = change else {
        return;
    };
    let result = match change {
        ModelChange::One {
            provider,
            model,
            on,
        } => app.set_ai_model_enabled(&provider, &model, on),
        ModelChange::All { provider, on } => {
            let ids: Vec<String> = view
                .models
                .get(&provider)
                .map(|listed| listed.models.iter().map(|model| model.id.clone()).collect())
                .unwrap_or_default();
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            app.set_ai_models_enabled(&provider, &ids, on)
        }
    };
    view.models_problem = result.err().map(|error| error.message);
}

/// The menu More opens on a provider's row in Models: Turn all on and
/// Turn all off.
fn more_menu(
    ui: &mut Ui,
    more: &egui::Response,
    change: &mut Option<ModelChange>,
    provider: String,
) {
    egui::Popup::menu(more)
        .frame(crate::common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_END)
        .gap(SPACE_4)
        .show(|ui| {
            ui.set_width(160.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (text, on) in [("Turn all on", true), ("Turn all off", false)] {
                if crate::common::menu_item(ui, None, text, None, false, true).clicked() {
                    *change = Some(ModelChange::All {
                        provider: provider.clone(),
                        on,
                    });
                    ui.close();
                }
            }
        });
}

/// The rows of `models`, drawing only those in view, as a provider can
/// offer hundreds. Each shows the model's name and a switch; the
/// provider's own model says Default, and its switch stays on. Returns
/// the model you switched, and whether it's now on.
fn model_rows(ui: &mut Ui, models: &[&AiProviderModel]) -> Option<(String, bool)> {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, models.len() as f32 * MODEL_ROW_HEIGHT),
        Sense::hover(),
    );
    let clip = ui.clip_rect().intersect(rect);
    if !clip.is_positive() {
        return None;
    }
    let first = ((clip.top() - rect.top()) / MODEL_ROW_HEIGHT).floor() as usize;
    let last =
        (((clip.bottom() - rect.top()) / MODEL_ROW_HEIGHT).ceil() as usize).min(models.len());
    let mut switched = None;
    for (index, model) in models.iter().enumerate().take(last).skip(first) {
        let row_rect = Rect::from_min_size(
            pos2(rect.left(), rect.top() + index as f32 * MODEL_ROW_HEIGHT),
            vec2(width, MODEL_ROW_HEIGHT),
        );
        let mut row_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(row_rect)
                .id_salt(("ai-model", &model.id))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        // The switch ends where the caret above it does.
        let switch_left = row_rect.right() - 8.0 - 32.0;
        let left = row_rect.left() + 8.0 + MODEL_INDENT;
        let badge_room = if model.default { 72.0 } else { 0.0 };
        let name = egui::WidgetText::from(RichText::new(&model.name).size(BODY_SIZE)).into_galley(
            &row_ui,
            Some(egui::TextWrapMode::Truncate),
            (switch_left - 16.0 - left - badge_room).max(0.0),
            egui::TextStyle::Body,
        );
        let name_width = name.size().x;
        row_ui.painter().galley(
            pos2(left, row_rect.center().y - name.size().y / 2.0),
            name,
            palette.foreground,
        );
        if model.default {
            let badge_rect = Rect::from_min_size(
                pos2(left + name_width + 8.0, row_rect.center().y - 10.0),
                vec2(64.0, 20.0),
            );
            let mut badge_ui = row_ui.new_child(UiBuilder::new().max_rect(badge_rect));
            badge(&mut badge_ui, "Default");
        }
        let switch_rect = Rect::from_min_size(
            pos2(switch_left, row_rect.center().y - 10.0),
            vec2(32.0, 20.0),
        );
        let mut switch_ui = row_ui.new_child(UiBuilder::new().max_rect(switch_rect));
        let mut on = model.enabled;
        let response = crate::common::switch(&mut switch_ui, &mut on, &model.name, !model.default);
        if response.changed() {
            switched = Some((model.id.clone(), on));
        }
    }
    switched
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
                ui.spacing_mut().item_spacing.y = SPACE_8;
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
                        shown_models: None,
                        hidden_models: None,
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
    let Some(prompt) = app.approval_sheet() else {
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
            let under = if prompt.run_title.trim().is_empty() || prompt.run_title == prompt.orb {
                prompt.orb.clone()
            } else {
                format!("{} \u{b7} {}", prompt.orb, prompt.run_title)
            };
            let badge = app.orb_badge(&prompt.asked.orb, &prompt.orb);
            sheet_header(ui, &badge, &title, &under);
            ui.add_space(SPACE_16);
            arguments(ui, &prompt);
            ui.add_space(SPACE_8);
            crate::common::muted(ui, &format!("{} · {}", prompt.plugin_name, prompt.tool));
            ui.add_space(SPACE_12);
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
            ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
            for (index, (name, value)) in prompt.fields.iter().enumerate() {
                if index > 0 {
                    ui.add_space(SPACE_6); // half-step: between two fields of one prompt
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
        .gap(SPACE_4)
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
/// what it may do: the Orb's avatar beside "{Orb} is paused" and the
/// reason, then a list of each change, a plus before each addition and a
/// minus before each removal. It starts on Keep paused, and Escape or a
/// click outside it keeps the Orb paused. Approve signs a grant on this
/// device.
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
            .accessibility_role(Role::Dialog)
            .accessibility_label(&title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(440.0);
            let badge = app_core::OrbBadge::new(
                &review.orb_id,
                &review.title,
                review.avatar.as_deref(),
                review.color.as_deref(),
            );
            sheet_header(ui, &badge, &title, &review.because);
            if !review.changes.is_empty() {
                ui.add_space(SPACE_12);
                changes(ui, &review.changes);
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

/// The diameter of a sheet's avatar.
const SHEET_AVATAR: f32 = 40.0;

/// A sheet's top: the Orb's avatar, then `title` over `under`.
fn sheet_header(ui: &mut Ui, orb: &app_core::OrbBadge, title: &str, under: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_12;
        let (rect, _) = ui.allocate_exact_size(vec2(SHEET_AVATAR, SHEET_AVATAR), Sense::hover());
        if ui.is_rect_visible(rect) {
            crate::plugin_view::paint_avatar(ui, rect.center(), SHEET_AVATAR / 2.0, &orb.avatar);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            crate::common::dialog_title(ui, title);
            if !under.trim().is_empty() {
                crate::common::muted(ui, under);
            }
        });
    });
}

/// What changed in what an Orb may do, as a bordered list: a plus before
/// each addition, a minus before each removal.
fn changes(ui: &mut Ui, changes: &[app_core::grants::CapabilityChange]) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label("Changes");
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .fill(palette.sidebar)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(radius(1.0))
            .inner_margin(margin_xy(SPACE_16, SPACE_4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("orb-review-changes")
                    .max_height(TOOL_INPUT_HEIGHT)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = SPACE_0;
                        for (index, change) in changes.iter().enumerate() {
                            if index > 0 {
                                row_line(ui);
                            }
                            change_row(ui, change);
                        }
                    });
            });
    });
}

/// The height of a change's line.
const CHANGE_ROW: f32 = 44.0;

/// One change: its sign and its words, as a list item.
fn change_row(ui: &mut Ui, change: &app_core::grants::CapabilityChange) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), CHANGE_ROW), Sense::hover());
    let spoken = if change.added {
        change.words.clone()
    } else {
        format!("Remove: {}", change.words)
    };
    response.widget_info(|| egui::WidgetInfo::labeled(Role::ListItem, true, &spoken));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let sign =
            Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(14.0, 14.0));
        let mid = sign.center();
        let stroke = Stroke::new(1.3, palette.muted_foreground);
        painter.line_segment(
            [pos2(sign.left(), mid.y), pos2(sign.right(), mid.y)],
            stroke,
        );
        if change.added {
            painter.line_segment(
                [pos2(mid.x, sign.top()), pos2(mid.x, sign.bottom())],
                stroke,
            );
        }
        let words = painter.layout_no_wrap(
            change.words.clone(),
            font(ui.ctx(), BODY_SIZE, Weight::Regular),
            palette.foreground,
        );
        painter.galley(
            pos2(
                sign.right() + SPACE_12,
                rect.center().y - words.size().y / 2.0,
            ),
            words,
            palette.foreground,
        );
    }
}
