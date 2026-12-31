//! What the kernel draws for AI: the providers and models on the AI
//! plugin's page in Plugins, where you connect a provider by pasting its
//! key, which goes to the credential store, and choose which of its
//! models the pickers offer; the approval sheet that asks before a call
//! runs; and the review sheet of an Orb that waits for review. Plugins
//! draw none of them, so no plugin can allow its own tool calls, approve
//! an Orb or read a key. The default Orb's Access lives in Chat's
//! message box.

use std::collections::{BTreeSet, HashMap};

use app_core::i18n::Lang;
use app_core::{
    AiKeyState, AiKeyTryState, AiProviderChoice, AiProviderInput, AiProviderModel, AiProviderRow,
    App, ChatGptStatus, LM_STUDIO_DEFAULT_ENDPOINT, LM_STUDIO_KIND, LmStudioModelsStatus,
    approvals::ApprovalScope,
};
use egui::{
    Frame, Id, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui, UiBuilder,
    accesskit::Role,
    pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};
use zeroize::Zeroizing;

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, control_radius,
    control_sm_radius, margin_xy,
};
use crate::{
    common::{Btn, NodeBounds, Size, Variant, badge, section_card},
    icons,
    plugins::status_badge,
    presses::Presses,
    theme::{BODY_SIZE, ICON_SMALL, Palette, SUPPORTING_SIZE, Weight, font},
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
    /// The catalog ID of the provider the key you saved is checked with.
    checking: Option<String>,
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
    /// Cached provider snapshot, rebuilt only when `app.ai_version()` moves.
    cached: Option<CachedProviders>,
    /// Why the last change to a model didn't go in.
    models_problem: Option<String>,
}

/// Provider rows, choices, and ChatGPT status cached by `app.ai_version()`.
struct CachedProviders {
    version: u64,
    rows: Vec<AiProviderRow>,
    choices: Vec<AiProviderChoice>,
    chatgpt: ChatGptStatus,
}

fn cached_providers<'a>(app: &App, slot: &'a mut Option<CachedProviders>) -> &'a CachedProviders {
    let version = app.ai_version();
    if slot.as_ref().is_none_or(|cached| cached.version != version) {
        *slot = Some(CachedProviders {
            version,
            rows: app.ai_providers(),
            choices: app.ai_provider_choices(),
            chatgpt: app.chatgpt_status(),
        });
    }
    slot.as_ref().expect("provider cache was populated")
}

/// The default LM Studio address shown in the Address field before saving.
const LM_STUDIO_DISPLAY_DEFAULT: &str = "http://localhost:1234/v1";

/// One provider's models as the Models list last read them.
struct Listed {
    /// The `app.ai_version()` when they were read, so live-refreshed local
    /// models update even when the saved provider row is unchanged.
    version: u64,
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

/// The local or custom server kind chosen in the setup form.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum CustomServer {
    #[default]
    Ollama,
    LmStudio,
    OpenAiCompatible,
}

/// Local or custom's fields: only what such a provider needs.
#[derive(Default)]
struct CustomForm {
    server: CustomServer,
    address: String,
    model: String,
    key: Zeroizing<String>,
    /// The address and key last queried on LM Studio so selecting LM Studio
    /// probes once without repeating every frame.
    probed: Option<(String, String)>,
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
    Refresh(String),
}

/// A part's title, such as Providers, with the space under it.
pub(crate) fn section_title(ui: &mut Ui, title: &str) {
    crate::common::settings_heading(ui, title);
    ui.add_space((SPACE_12 - ui.spacing().item_spacing.y).max(SPACE_0));
}

/// The space between two parts, such as Providers and Models.
pub(crate) const SECTION_GAP: f32 = SPACE_24;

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
pub(crate) fn provider_row(
    ui: &mut Ui,
    name: &str,
    badge_text: Option<&str>,
    badge_accent: bool,
    open: bool,
    lang: Lang,
) -> bool {
    row(ui, name, badge_text, badge_accent, open, false, lang).0
}

/// A row you open and close, as [`provider_row`], that can also hold a
/// More button before its caret. Returns whether you clicked the row,
/// and More's response when it has one.
fn row(
    ui: &mut Ui,
    name: &str,
    badge_text: Option<&str>,
    badge_accent: bool,
    open: bool,
    more: bool,
    lang: Lang,
) -> (bool, Option<egui::Response>) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, name));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    // SPACE_4 inset keeps hover fills concentric (6 px inside 10 px card) and focus halos unclipped.
    let paint_rect = rect.shrink2(vec2(SPACE_4, SPACE_4));
    // The caret, then More, then the badge, from the row's end.
    let caret = Rect::from_center_size(
        pos2(paint_rect.right() - 12.0, paint_rect.center().y),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    let more_rect = Rect::from_center_size(
        pos2(caret.left() - 8.0 - 14.0, paint_rect.center().y),
        vec2(28.0, 28.0),
    );
    let end = if more {
        more_rect.left() - 8.0
    } else {
        caret.left() - 8.0
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                paint_rect,
                corner,
                crate::common::mix(palette.control_hover, palette.foreground, 0.04),
            );
        } else if response.hovered() {
            painter.rect_filled(paint_rect, corner, palette.control_hover);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, paint_rect, corner, &palette);
        }
        let title = painter.layout_no_wrap(
            name.to_owned(),
            font(ui.ctx(), BODY_SIZE, Weight::Medium),
            palette.foreground,
        );
        painter.galley(
            pos2(
                paint_rect.left() + SPACE_8,
                paint_rect.center().y - title.size().y / 2.0,
            ),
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
        let width = galley.size().x + SPACE_16;
        let badge_rect =
            Rect::from_center_size(pos2(end - width / 2.0, rect.center().y), vec2(width, 20.0));
        let mut badge_ui = ui.new_child(UiBuilder::new().max_rect(badge_rect));
        status_badge(&mut badge_ui, text, badge_accent);
    }
    let more = more.then(|| {
        let mut more_ui = ui.new_child(UiBuilder::new().max_rect(more_rect));
        Btn::icon_only(icons::MORE, lang.pick("More", "Plus", "Más"))
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(&mut more_ui)
    });
    (response.clicked(), more)
}

/// The open row's key field: a key icon and its label, the field and
/// Save key, then Remove key once there is a key. `hint` shows in the
/// empty field, `checking` while the provider is asked about the key, and
/// `problem` says why the last one didn't go in. Returns whether you saved
/// the key.
fn key_field(
    ui: &mut Ui,
    key: &mut Zeroizing<String>,
    hint: &str,
    (checking, problem): (bool, Option<&str>),
    saved: Option<(&mut bool, Option<&mut bool>)>,
    lang: Lang,
) -> bool {
    let mut save = false;
    let api_key_label = lang.pick("API key", "Clé API", "Clave de API");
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
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
                icons::paint(
                    ui.painter(),
                    icons::KEY,
                    rect,
                    palette.muted_foreground,
                    false,
                );
                crate::common::field_label(ui, api_key_label);
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let label = if checking {
                    lang.pick("Checking…", "Vérification…", "Comprobando…")
                } else {
                    lang.pick("Save key", "Enregistrer la clé", "Guardar clave")
                };
                let button = Btn::new(label)
                    .variant(Variant::Default)
                    .enabled(!checking && !key.trim().is_empty());
                let field = ui
                    .add_enabled(
                        !checking,
                        TextEdit::singleline(&mut **key)
                            .password(true)
                            .hint_text(hint)
                            .desired_width(button.room_before(ui)),
                    )
                    .accessible_name(api_key_label);
                save |= field.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    && !key.trim().is_empty();
                save |= button.show(ui).clicked();
            });
            if let Some(problem) = problem {
                alert(ui, problem);
            }
            if let Some((remove, again)) = saved {
                if again.is_some() {
                    crate::common::muted(
                        ui,
                        lang.pick(
                            "Noura saved the key but couldn't check it.",
                            "Noura a enregistré la clé, mais n'a pas pu la vérifier.",
                            "Noura guardó la clave, pero no pudo comprobarla.",
                        ),
                    );
                }
                ui.horizontal(|ui| {
                    if let Some(again) = again {
                        *again = Btn::new(lang.pick(
                            "Check again",
                            "Vérifier de nouveau",
                            "Comprobar de nuevo",
                        ))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked();
                    }
                    *remove = Btn::new(lang.pick("Remove key", "Supprimer la clé", "Quitar clave"))
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked();
                });
            }
        });
    save
}

/// The AI providers and their models, as the Orbs page in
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
    let _ = cached_providers(app, &mut view.cached);
    let snapshot = view.cached.take().expect("provider cache was populated");
    providers(
        ui,
        app,
        view,
        &snapshot.rows,
        &snapshot.choices,
        &snapshot.chatgpt,
    );
    if view.cached.is_none() && app.ai_version() == snapshot.version {
        view.cached = Some(snapshot);
    }
    // Re-check version: a key saved above increments ai_version().
    let _ = cached_providers(app, &mut view.cached);
    let rows = view
        .cached
        .as_ref()
        .map(|cached| cached.rows.clone())
        .unwrap_or_default();
    if !rows.is_empty() {
        ui.add_space(SECTION_GAP);
        models(ui, app, view, &rows);
    }
}

/// The Providers part: Search providers, then the catalog's providers,
/// then Local or custom.
fn providers(
    ui: &mut Ui,
    app: &mut App,
    view: &mut AiSettingsView,
    rows: &[AiProviderRow],
    choices: &[AiProviderChoice],
    chatgpt: &ChatGptStatus,
) {
    let lang = app.lang();
    if chatgpt.first_sign_in {
        plan_notice(ui, app);
    }
    let mut change = None;
    ui.spacing_mut().item_spacing.y = SPACE_8;
    section_title(ui, lang.pick("Providers", "Fournisseurs", "Proveedores"));
    if let Some(problem) = &view.problem {
        alert(ui, problem);
    }
    search_field(
        ui,
        &mut view.search,
        lang.pick(
            "Search providers",
            "Rechercher des fournisseurs",
            "Buscar proveedores",
        ),
    );
    let mut toggled = None;
    let mut connect = None;
    let mut again = None;
    let tried = app.ai_key_try();
    if tried.is_none() {
        settle_key(app, view);
    }
    let shown = shown_choices(choices, &view.search);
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
    let custom_label = lang.pick(
        "Local or custom",
        "Local ou personnalisé",
        "Local o personalizado",
    );
    // The search also finds Local or custom, by its name, built-in local
    // server options, or any provider set up there.
    let query = view.search.trim().to_lowercase();
    let custom_found = custom_label.to_lowercase().contains(&query)
        || "ollama".contains(&query)
        || "lm studio".contains(&query)
        || custom_rows
            .iter()
            .any(|row| row.name.to_lowercase().contains(&query));
    let only_custom = shown.is_empty() && custom_found;
    section_card(ui.ctx()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = SPACE_0;
        if shown.is_empty() && !custom_found {
            Frame::new()
                .inner_margin(margin_xy(SPACE_8, SPACE_16))
                .show(ui, |ui| {
                    crate::common::muted(
                        ui,
                        lang.pick("No providers", "Aucun fournisseur", "Sin proveedores"),
                    )
                });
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
                    let tried = tried.as_ref().filter(|tried| tried.provider == choice.id);
                    let tried = tried.map(|tried| &tried.state);
                    let refused = tried == Some(&AiKeyTryState::Refused)
                        || choice.key_state == Some(AiKeyState::Refused);
                    // Only a provider whose key works says so. OpenAI says
                    // when your ChatGPT plan answers in place of a key.
                    let plan = choice.id == "openai" && chatgpt.signed_in;
                    let (status, accent) = if refused {
                        (Some(key_refused(lang)), false)
                    } else if choice.connected && choice.key_state.is_some() {
                        (
                            Some(lang.pick("Not checked", "Non vérifié", "Sin comprobar")),
                            false,
                        )
                    } else if choice.connected {
                        (Some(lang.pick("Connected", "Connecté", "Conectado")), true)
                    } else if plan {
                        (
                            Some(lang.pick("ChatGPT plan", "Forfait ChatGPT", "Plan de ChatGPT")),
                            true,
                        )
                    } else {
                        (None, false)
                    };
                    if provider_row(ui, choice.name, status, accent, open, lang) {
                        toggled = Some(row);
                    }
                    if open && choice.id == "openai" {
                        chatgpt_plan(ui, app, chatgpt);
                    }
                    if open {
                        let mut remove = false;
                        let mut check = false;
                        let name = choice.name;
                        let problem = match tried {
                            Some(AiKeyTryState::Failed(problem)) => Some(problem.clone()),
                            Some(AiKeyTryState::Checking) => None,
                            _ => refused.then(|| match lang {
                                Lang::En => format!("{name} refused this key."),
                                Lang::Fr => format!("{name} a refusé cette clé."),
                                Lang::Es => format!("{name} rechazó esta clave."),
                            }),
                        };
                        let unchecked = choice.key_state == Some(AiKeyState::Unchecked);
                        if key_field(
                            ui,
                            &mut view.key,
                            "sk-...",
                            (tried == Some(&AiKeyTryState::Checking), problem.as_deref()),
                            choice
                                .connected
                                .then_some((&mut remove, unchecked.then_some(&mut check))),
                            lang,
                        ) {
                            connect = Some(choice.id);
                        }
                        if check {
                            again.clone_from(&choice.provider);
                        }
                        if remove && let Some(id) = &choice.provider {
                            change = Some(Change::RemoveKey(id.clone()));
                        }
                    }
                });
            });
        }
        // Local or custom, last: providers that need an address.
        if !only_custom {
            row_line(ui);
        }
        let open = view.open == Some(OpenRow::Custom);
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(custom_label);
        ui.bounded_scope(builder, |ui| {
            let count = (!custom_rows.is_empty()).then(|| match lang {
                Lang::En => format!("{} set up", custom_rows.len()),
                Lang::Fr => format!("{} configuré(s)", custom_rows.len()),
                Lang::Es => format!("{} configurado(s)", custom_rows.len()),
            });
            let status = count.as_deref();
            if provider_row(ui, custom_label, status, false, open, lang) {
                toggled = Some(OpenRow::Custom);
            }
            if open {
                for row in &custom_rows {
                    ui.horizontal(|ui| {
                        ui.add_space(SPACE_8);
                        ui.label(RichText::new(&row.name).size(BODY_SIZE));
                        crate::common::muted(ui, &row.model);
                        if row.key_state == Some(AiKeyState::Refused) {
                            status_badge(ui, key_refused(lang), false);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let name = &row.name;
                            let label = match lang {
                                Lang::En => format!("Remove {name}"),
                                Lang::Fr => format!("Supprimer {name}"),
                                Lang::Es => format!("Quitar {name}"),
                            };
                            let response = Btn::new(lang.pick("Remove", "Supprimer", "Quitar"))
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
    });
    if let Some(id) = connect {
        match app.try_ai_provider_key(id, &view.key) {
            Ok(()) => {
                view.problem = None;
                view.checking = Some(id.to_owned());
            }
            Err(error) => view.problem = Some(error.message),
        }
    }
    if let Some(id) = again {
        app.check_ai_provider_key(&id);
    }
    if let Some(row) = toggled {
        // A check under way still saves the key.
        if tried.is_some_and(|tried| tried.state != AiKeyTryState::Checking) {
            app.drop_ai_key_try();
        }
        view.key = Zeroizing::new(String::new());
        let closing_custom = view.open == Some(OpenRow::Custom) && row == OpenRow::Custom;
        view.open = (view.open.as_ref() != Some(&row)).then_some(row);
        if closing_custom {
            view.custom.probed = None;
            app.clear_lm_studio_models();
        }
    }

    if let Some(change) = change {
        view.problem = change.apply(app).err().map(|error| error.message);
    }
}

/// Once the key you saved is in, forget it, and close its row unless the
/// provider couldn't be asked about it.
fn settle_key(app: &App, view: &mut AiSettingsView) {
    let Some(id) = view.checking.take() else {
        return;
    };
    if view.open != Some(OpenRow::Provider(id.clone())) {
        return;
    }
    view.key = Zeroizing::new(String::new());
    // Read again: the key may be in since this frame read the providers.
    let unchecked = app
        .ai_provider_choices()
        .iter()
        .any(|choice| choice.id == id && choice.key_state.is_some());
    if !unchecked {
        view.open = None;
    }
}

fn key_refused(lang: Lang) -> &'static str {
    lang.pick("Key refused", "Clé refusée", "Clave rechazada")
}

/// Continue with ChatGPT, in the OpenAI row beside the key field: the
/// button, then the browser to finish in, then the plan in use with
/// Manage usage and Sign out, following OpenAI's guidelines for apps that
/// use your ChatGPT plan.
fn chatgpt_plan(ui: &mut Ui, app: &mut App, status: &ChatGptStatus) {
    let lang = app.lang();
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(lang.pick("ChatGPT plan", "Forfait ChatGPT", "Plan de ChatGPT"));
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
                        crate::common::field_label(
                            ui,
                            lang.pick(
                                "Using ChatGPT plan",
                                "Forfait ChatGPT actif",
                                "Usando el plan de ChatGPT",
                            ),
                        );
                        if let Some(email) = &status.email {
                            crate::common::muted(ui, email);
                        }
                    });
                    ui.horizontal(|ui| {
                        if Btn::new(lang.pick(
                            "Manage usage",
                            "Gérer l'utilisation",
                            "Administrar uso",
                        ))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                        {
                            app.open_chatgpt_usage();
                        }
                        if Btn::new(lang.pick("Sign out", "Se déconnecter", "Cerrar sesión"))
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
                        crate::common::muted(
                            ui,
                            lang.pick(
                                "Finish in your browser.",
                                "Terminez dans votre navigateur.",
                                "Termina en tu navegador.",
                            ),
                        );
                        if Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            app.cancel_chatgpt_sign_in();
                        }
                    });
                } else {
                    if Btn::new(lang.pick(
                        "Sign in with ChatGPT",
                        "Se connecter avec ChatGPT",
                        "Iniciar sesión con ChatGPT",
                    ))
                    .variant(Variant::Default)
                    .show(ui)
                    .clicked()
                    {
                        app.sign_in_with_chatgpt();
                    }
                    // OpenAI shares only Plus and Pro plans, so say so
                    // before its consent page turns a free account away.
                    crate::common::muted(
                        ui,
                        lang.pick(
                            app_core::CHATGPT_PLANS_NEEDED,
                            "Nécessite ChatGPT Plus ou Pro.",
                            "Requiere ChatGPT Plus o Pro.",
                        ),
                    );
                }
            });
    });
}

/// The notice after your first ChatGPT sign-in, once: Noura now uses
/// your plan, and where to manage it.
fn plan_notice(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let title = lang.pick(
        "You\u{2019}re using your ChatGPT plan",
        "Vous utilisez votre forfait ChatGPT",
        "Estás usando tu plan de ChatGPT",
    );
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
                ui.label(lang.pick(
                    "Requests to ChatGPT in Noura count toward your plan.",
                    "Les requêtes vers ChatGPT dans Noura sont décomptées de votre forfait.",
                    "Las solicitudes a ChatGPT en Noura cuentan para tu plan.",
                ));
                let pressed = crate::common::dialog_footer(
                    ui,
                    vec![
                        Btn::new(lang.pick(
                            "Manage usage",
                            "Gérer l'utilisation",
                            "Administrar uso",
                        )),
                        Btn::new(lang.pick("Got it", "Compris", "Entendido"))
                            .variant(Variant::Default),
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
    let version = app.ai_version();
    let stale = cache
        .get(&row.id)
        .is_none_or(|listed| listed.version != version || listed.row != *row);
    if stale {
        let models = app.ai_provider_models(&row.id);
        let folded = models
            .iter()
            .map(|model| format!("{} {}", model.name, model.id).to_lowercase())
            .collect();
        cache.insert(
            row.id.clone(),
            Listed {
                version,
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
    let lang = app.lang();
    view.models
        .retain(|id, _| rows.iter().any(|row| row.id == *id));
    ui.spacing_mut().item_spacing.y = SPACE_8;
    section_title(ui, lang.pick("Models", "Modèles", "Modelos"));
    if let Some(problem) = &view.models_problem {
        alert(ui, problem);
    }
    search_field(
        ui,
        &mut view.model_search,
        lang.pick("Search models", "Rechercher des modèles", "Buscar modelos"),
    );
    let query = view.model_search.trim().to_lowercase();
    let searching = !query.is_empty();
    let mut change = None;
    let mut toggled = None;
    let mut shown_any = false;
    section_card(ui.ctx()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = SPACE_0;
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
            let name = &row.name;
            let label = match lang {
                Lang::En => format!("{name} models"),
                Lang::Fr => format!("Modèles {name}"),
                Lang::Es => format!("Modelos de {name}"),
            };
            let builder = UiBuilder::new()
                .accessibility_role(Role::Group)
                .accessibility_label(&label);
            ui.push_id(("ai-models", &row.id), |ui| {
                ui.bounded_scope(builder, |ui| {
                    let (clicked, more) = self::row(ui, &row.name, None, false, open, true, lang);
                    if clicked {
                        toggled = Some(row.id.clone());
                    }
                    if let Some(more) = more {
                        let id = row.id.clone();
                        let can_refresh = row.kind == LM_STUDIO_KIND;
                        more_menu(ui, &more, &mut change, id, can_refresh, lang);
                    }
                    if open {
                        if let Some(chosen) = model_rows(ui, &matching, lang) {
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
                .show(ui, |ui| {
                    crate::common::muted(ui, lang.pick("No models", "Aucun modèle", "Sin modelos"))
                });
        }
    });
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
        ModelChange::Refresh(provider) => {
            app.refresh_ai_provider_models(&provider);
            Ok(())
        }
    };
    view.models_problem = result.err().map(|error| error.message);
}

/// The menu More opens on a provider's row in Models: Turn all on, Turn all
/// off, and for local servers with a live model list, Refresh models.
fn more_menu(
    ui: &mut Ui,
    more: &egui::Response,
    change: &mut Option<ModelChange>,
    provider: String,
    can_refresh: bool,
    lang: Lang,
) {
    egui::Popup::menu(more)
        .frame(crate::common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_END)
        .gap(SPACE_4)
        .show(|ui| {
            ui.set_width(160.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if can_refresh
                && crate::common::menu_item(
                    ui,
                    None,
                    lang.pick(
                        "Refresh models",
                        "Actualiser les modèles",
                        "Actualizar modelos",
                    ),
                    None,
                    false,
                    true,
                )
                .clicked()
            {
                *change = Some(ModelChange::Refresh(provider.clone()));
                ui.close();
            }
            for (text, on) in [
                (
                    lang.pick("Turn all on", "Tout activer", "Activar todos"),
                    true,
                ),
                (
                    lang.pick("Turn all off", "Tout désactiver", "Desactivar todos"),
                    false,
                ),
            ] {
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
fn model_rows(ui: &mut Ui, models: &[&AiProviderModel], lang: Lang) -> Option<(String, bool)> {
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
        let switch_left = row_rect.right() - SPACE_8 - 32.0;
        let left = row_rect.left() + SPACE_12 + MODEL_INDENT;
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
            badge(
                &mut badge_ui,
                lang.pick("Default", "Par défaut", "Predeterminado"),
            );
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

/// Local or custom's form: Ollama, LM Studio, or a server that speaks
/// OpenAI's interface, with its address, its model and optional key.
/// Returns whether it saved.
fn custom_form(
    ui: &mut Ui,
    app: &mut App,
    form: &mut CustomForm,
    problem: &mut Option<String>,
) -> bool {
    let lang = app.lang();
    let mut saved = false;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Form)
        .accessibility_label(lang.pick(
            "Add a local or custom provider",
            "Ajouter un fournisseur local ou personnalisé",
            "Agregar un proveedor local o personalizado",
        ));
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
                let mut server = form.server;
                let builder = UiBuilder::new()
                    .accessibility_role(Role::RadioGroup)
                    .accessibility_label(lang.pick("Server", "Serveur", "Servidor"));
                ui.bounded_scope(builder, |ui| {
                    crate::common::segmented(
                        ui,
                        &[
                            (CustomServer::Ollama, "Ollama"),
                            (CustomServer::LmStudio, "LM Studio"),
                            (
                                CustomServer::OpenAiCompatible,
                                lang.pick(
                                    "OpenAI-compatible",
                                    "Compatible OpenAI",
                                    "Compatible con OpenAI",
                                ),
                            ),
                        ],
                        &mut server,
                    );
                });
                if server != form.server {
                    let was_lm_studio = form.server == CustomServer::LmStudio;
                    form.server = server;
                    if server == CustomServer::LmStudio {
                        if form.address.trim().is_empty() {
                            form.address = LM_STUDIO_DISPLAY_DEFAULT.to_owned();
                        }
                        form.probed = None;
                    } else if was_lm_studio {
                        let trimmed = form.address.trim();
                        if trimmed == LM_STUDIO_DISPLAY_DEFAULT
                            || trimmed == LM_STUDIO_DEFAULT_ENDPOINT
                        {
                            form.address.clear();
                        }
                        form.probed = None;
                        app.clear_lm_studio_models();
                    }
                }

                let address_label = lang.pick("Address", "Adresse", "Dirección");
                crate::common::field_label(ui, address_label);
                let hint = match form.server {
                    CustomServer::Ollama => "",
                    CustomServer::LmStudio => LM_STUDIO_DISPLAY_DEFAULT,
                    CustomServer::OpenAiCompatible => "https://",
                };
                let address_response = ui
                    .add(
                        TextEdit::singleline(&mut form.address)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    )
                    .accessible_name(address_label);
                if form.server == CustomServer::Ollama {
                    crate::common::description(
                        ui,
                        lang.pick(
                            "Uses http://localhost:11434/v1/ when empty.",
                            "Utilise http://localhost:11434/v1/ si le champ est vide.",
                            "Usa http://localhost:11434/v1/ si está vacío.",
                        ),
                    );
                }

                let mut trigger_lm_probe = false;
                if form.server == CustomServer::LmStudio {
                    let current_pair = (form.address.clone(), (*form.key).clone());
                    if form.probed.is_none()
                        || (address_response.lost_focus()
                            && form.probed.as_ref() != Some(&current_pair))
                    {
                        trigger_lm_probe = true;
                    }
                }

                let model_label = lang.pick("Model", "Modèle", "Modelo");
                if form.server == CustomServer::LmStudio {
                    let lm_state = app.lm_studio_models();
                    let loading = matches!(
                        lm_state.as_ref().map(|state| &state.status),
                        Some(LmStudioModelsStatus::Loading)
                    );
                    ui.horizontal(|ui| {
                        crate::common::field_label(ui, model_label);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Btn::new(lang.pick("Refresh", "Actualiser", "Actualizar"))
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .enabled(!loading)
                                .show(ui)
                                .clicked()
                            {
                                trigger_lm_probe = true;
                            }
                        });
                    });
                    match lm_state.as_ref().map(|state| &state.status) {
                        Some(LmStudioModelsStatus::Loaded(models)) if !models.is_empty() => {
                            if form.model.trim().is_empty()
                                || !models.iter().any(|model| model == form.model.trim())
                            {
                                form.model = models[0].clone();
                            }
                            let trigger =
                                crate::common::dropdown_outlined(ui, &form.model, model_label);
                            let menu_width = trigger.rect.width().max(220.0);
                            egui::Popup::menu(&trigger)
                                .frame(crate::common::menu_frame(ui.ctx()))
                                .align(egui::RectAlign::BOTTOM_START)
                                .gap(SPACE_4)
                                .width(menu_width)
                                .show(|ui| {
                                    ui.set_width((menu_width - SPACE_8).max(160.0));
                                    ui.spacing_mut().item_spacing.y = SPACE_0;
                                    egui::ScrollArea::vertical()
                                        .max_height(240.0)
                                        .show(ui, |ui| {
                                            for model in models {
                                                if crate::common::menu_item(
                                                    ui,
                                                    None,
                                                    model,
                                                    None,
                                                    model == &form.model,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    form.model = model.clone();
                                                    ui.close();
                                                }
                                            }
                                        });
                                });
                        }
                        status => {
                            ui.add(
                                TextEdit::singleline(&mut form.model).desired_width(f32::INFINITY),
                            )
                            .accessible_name(model_label);
                            match status {
                                Some(LmStudioModelsStatus::Loading) => {
                                    crate::common::muted(
                                        ui,
                                        lang.pick(
                                            "Loading models\u{2026}",
                                            "Chargement des modèles\u{2026}",
                                            "Cargando modelos\u{2026}",
                                        ),
                                    );
                                }
                                Some(LmStudioModelsStatus::Loaded(_)) => {
                                    crate::common::muted(
                                        ui,
                                        lang.pick(
                                            "No models loaded in LM Studio.",
                                            "Aucun modèle chargé dans LM Studio.",
                                            "No hay modelos cargados en LM Studio.",
                                        ),
                                    );
                                }
                                Some(LmStudioModelsStatus::Failed(reason)) => {
                                    crate::common::muted(ui, &lang.message(reason));
                                }
                                None => {}
                            }
                        }
                    }
                } else {
                    crate::common::field_label(ui, model_label);
                    ui.add(TextEdit::singleline(&mut form.model).desired_width(f32::INFINITY))
                        .accessible_name(model_label);
                }

                if matches!(
                    form.server,
                    CustomServer::LmStudio | CustomServer::OpenAiCompatible
                ) {
                    let api_key_label = lang.pick("API key", "Clé API", "Clave de API");
                    crate::common::field_label(ui, api_key_label);
                    let key_hint = if form.server == CustomServer::LmStudio {
                        lang.pick("Optional", "Facultatif", "Opcional")
                    } else {
                        "sk-..."
                    };
                    let key_response = ui
                        .add(
                            TextEdit::singleline(&mut *form.key)
                                .password(true)
                                .hint_text(key_hint)
                                .desired_width(f32::INFINITY),
                        )
                        .accessible_name(api_key_label);
                    if form.server == CustomServer::LmStudio && key_response.lost_focus() {
                        let current_pair = (form.address.clone(), (*form.key).clone());
                        if form.probed.as_ref() != Some(&current_pair) {
                            trigger_lm_probe = true;
                        }
                    }
                }

                if trigger_lm_probe && form.server == CustomServer::LmStudio {
                    let probe_address = match form.address.trim() {
                        "" => LM_STUDIO_DISPLAY_DEFAULT,
                        other => other,
                    };
                    let probe_key = (!form.key.trim().is_empty()).then_some(form.key.as_str());
                    form.probed = Some((form.address.clone(), (*form.key).clone()));
                    app.fetch_lm_studio_models(probe_address, probe_key);
                }

                let ready = !form.model.trim().is_empty()
                    && (form.server != CustomServer::OpenAiCompatible
                        || !form.address.trim().is_empty());
                if Btn::new(lang.pick(
                    "Save provider",
                    "Enregistrer le fournisseur",
                    "Guardar proveedor",
                ))
                .variant(Variant::Default)
                .enabled(ready)
                .show(ui)
                .clicked()
                {
                    let (kind, name) = match form.server {
                        CustomServer::Ollama => ("ollama", "Ollama"),
                        CustomServer::LmStudio => (LM_STUDIO_KIND, "LM Studio"),
                        CustomServer::OpenAiCompatible => (
                            "openai",
                            lang.pick("Custom", "Personnalisé", "Personalizado"),
                        ),
                    };
                    let address = form.address.trim();
                    let endpoint = match (form.server, address) {
                        (CustomServer::Ollama, "") => Some("http://localhost:11434/v1/".to_owned()),
                        (CustomServer::LmStudio, "") => Some(LM_STUDIO_DEFAULT_ENDPOINT.to_owned()),
                        (_, address) => Some(address.to_owned()),
                    };
                    let key = (form.server != CustomServer::Ollama && !form.key.trim().is_empty())
                        .then(|| (*form.key).clone());
                    let has_key = key.is_some();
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
                        Ok(id) => {
                            if has_key {
                                app.check_ai_provider_key(&id);
                            }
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
    crate::settings::alert_box(ui, message);
}

/// What the approval sheet remembers between frames.
#[derive(Default)]
pub(crate) struct ToolPromptView {
    /// The run and the call the sheet asked about last frame.
    asking: Option<(String, String)>,
    presses: Option<Presses>,
}

impl ToolPromptView {
    /// Whether a key that goes down now answers the question that `app`
    /// asks on the sheet.
    pub(crate) fn counts_key(&self, ctx: &egui::Context, app: &App) -> bool {
        app.approval_sheet().is_some_and(|prompt| {
            self.presses
                .is_some_and(|presses| presses.count_key(ctx, question(&prompt)))
        })
    }
}

/// The ID of the question `prompt` asks.
fn question(prompt: &app_core::AiToolPrompt) -> Id {
    Id::unique(("ai-question", &prompt.run, &prompt.call))
}

/// The tallest the sheet draws a call's details before they scroll.
const TOOL_INPUT_HEIGHT: f32 = 240.0;

/// How wide the approval sheet is, its inset included.
const SHEET_WIDTH: f32 = 440.0;

/// The side of the Orb's avatar at the top of the sheet.
const SHEET_AVATAR: f32 = 32.0;

/// The approval sheet (ADR 0009): a kernel dialog that asks before a tool
/// call runs. The Orb's avatar leads its title, the action in the
/// kernel's words, with the Orb and the run under it, then only the
/// details the title doesn't say: an address, a command line, or the
/// call's fields by their labels for people. Deny leads, focused, and
/// Escape or a click outside the sheet denies. Allow allows this call
/// once, and its menu allows it for the run, for an hour, for today or,
/// when the Orb's file can hold it, always. A press meant for the question
/// before this one answers nothing, as [`Presses`] says.
pub(crate) fn tool_prompt(ui: &mut Ui, app: &mut App, view: &mut ToolPromptView) {
    let lang = app.lang();
    let Some(prompt) = app.approval_sheet() else {
        *view = ToolPromptView::default();
        return;
    };
    let asking = (prompt.run.clone(), prompt.call.clone());
    let opened = view.asking.as_ref() != Some(&asking);
    view.asking = Some(asking);
    let title = lang.action(&prompt.heading).into_owned();
    let mut answer = None;
    let modal = crate::common::dialog(ui.ctx(), Id::unique("ai-tool")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::AlertDialog)
            .accessibility_label(&title);
        ui.bounded_scope(builder, |ui| {
            let inset = crate::theme::spacing(ui.ctx()).inset_page;
            ui.set_width(SHEET_WIDTH - inset * 2.0);
            // Each question has its own buttons and its own menu.
            ui.push_id(question(&prompt), |ui| {
                answer = sheet(ui, &prompt, opened, lang);
            });
        });
    });
    if answer.is_none() && crate::common::clicked_outside(&modal) {
        answer = Some(None);
    }
    // The sheet covers the window, so only its question can change.
    let presses = Presses::show(view.presses, ui.ctx(), question(&prompt));
    view.presses = Some(presses);
    if let Some(scope) = answer
        && presses.count()
    {
        // The call runs or stops as you answered either way, unless nothing
        // waits for it anymore, which app-core shows a notice about. It logs
        // an approval it couldn't keep for later calls.
        let _ = app.answer_ai_approval(&prompt, scope);
    }
}

/// The sheet's contents for `prompt`, and your answer when you gave one:
/// the scope you allowed the call for, or none when you denied it.
/// `opened` says the sheet opened this frame, which focuses Deny.
fn sheet(
    ui: &mut Ui,
    prompt: &app_core::AiToolPrompt,
    opened: bool,
    lang: Lang,
) -> Option<Option<ApprovalScope>> {
    let roles = crate::theme::spacing(ui.ctx());
    sheet_header(ui, prompt);
    if !prompt.details.is_empty() {
        ui.add_space(SPACE_16);
        egui::ScrollArea::vertical()
            .id_salt("ai-tool-input")
            .max_height(TOOL_INPUT_HEIGHT)
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(margin_xy(SPACE_4, SPACE_4))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = roles.gap_stack;
                        for detail in &prompt.details {
                            sheet_detail(ui, detail, lang);
                        }
                    });
            });
    }
    ui.add_space((SPACE_24 - ui.spacing().item_spacing.y).max(SPACE_0));
    let choices = allow_choices(prompt, lang);
    let mut answer = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = roles.gap_inline;
        let deny = Btn::new(lang.pick("Deny", "Refuser", "Denegar"));
        let widths = deny.measure(ui) + split_width(ui, !choices.is_empty(), lang);
        ui.add_space((ui.available_width() - widths - roles.gap_inline * 2.0).max(SPACE_0));
        let denied = deny.show(ui);
        if opened {
            denied.request_focus();
        }
        if denied.clicked() {
            answer = Some(None);
        }
        if let Some(scope) = allow_button(ui, &choices, lang) {
            answer = Some(Some(scope));
        }
    });
    answer
}

/// The sheet's header: the Orb's avatar, then the title, with the Orb and
/// the run under it on one line, cut between words to fit.
fn sheet_header(ui: &mut Ui, prompt: &app_core::AiToolPrompt) {
    let palette = Palette::of(ui.ctx());
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_12;
        let (rect, _) = ui.allocate_exact_size(vec2(SHEET_AVATAR, SHEET_AVATAR), Sense::hover());
        if ui.is_rect_visible(rect) {
            crate::plugin_view::paint_avatar(
                ui,
                rect.center(),
                SHEET_AVATAR / 2.0,
                &prompt.avatar,
                Some(&prompt.orb),
            );
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            let title = crate::common::lang(ui.ctx()).action(&prompt.heading);
            crate::common::dialog_title(ui, &title);
            let context = if prompt.run_title.trim().is_empty() {
                prompt.orb.clone()
            } else {
                format!("{} · {}", prompt.orb, prompt.run_title)
            };
            let font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
            let width = ui.available_width();
            let shown = app_core::shorten(&context, |text| {
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font.clone(), palette.muted_foreground)
                    .size()
                    .x
                    <= width
            });
            let response = ui
                .add(
                    egui::Label::new(
                        RichText::new(&shown)
                            .font(font.clone())
                            .color(palette.muted_foreground),
                    )
                    .truncate(),
                )
                .accessible_name(&context);
            if shown != context {
                response.on_hover_text(&context);
            }
        });
    });
}

/// Highlight background for marked approval-sheet spans, calibrated for both themes.
fn mark_bg(ctx: &egui::Context, palette: &Palette) -> egui::Color32 {
    let alpha = if ctx.theme() == egui::Theme::Dark {
        0.35
    } else {
        0.18
    };
    palette.brand.gamma_multiply(alpha)
}

/// The start of a command too long to take in at a glance, or none for one
/// the sheet shows whole. A command that holds text from your workspace
/// never folds, since its marks could be in the part left out.
fn folded_command(line: &str) -> Option<String> {
    const LINES: usize = 4;
    const CHARS: usize = 240;
    let line = line.trim_end();
    let end = line
        .match_indices('\n')
        .nth(LINES - 1)
        .map_or(line.len(), |(end, _)| end);
    let end = line[..end]
        .char_indices()
        .nth(CHARS)
        .map_or(end, |(end, _)| end);
    (end < line.len()).then(|| format!("{}…", line[..end].trim_end()))
}

/// One detail of the call, as [`app_core::AiToolDetail`] describes it.
fn sheet_detail(ui: &mut Ui, detail: &app_core::AiToolDetail, lang: Lang) {
    let palette = Palette::of(ui.ctx());
    let highlight = mark_bg(ui.ctx(), &palette);
    match detail {
        app_core::AiToolDetail::MarkedLink { url, marks } => {
            let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
            let response = ui
                .add(
                    egui::Label::new(marked_text(
                        url,
                        marks,
                        font,
                        palette.muted_foreground,
                        highlight,
                    ))
                    .wrap()
                    .sense(Sense::click()),
                )
                .accessible_name(url);
            response.context_menu(|ui| {
                ui.set_width(120.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if crate::common::menu_item(
                    ui,
                    None,
                    lang.pick("Copy", "Copier", "Copiar"),
                    None,
                    false,
                    true,
                )
                .clicked()
                {
                    ui.ctx().copy_text(url.clone());
                    ui.close();
                }
            });
        }
        app_core::AiToolDetail::Link(url) => {
            let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
            let width = ui.available_width().max(0.0);
            let shown = middle_cut(url, |text| {
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font.clone(), palette.muted_foreground)
                    .size()
                    .x
                    <= width
            });
            let response = ui
                .add(
                    egui::Label::new(
                        RichText::new(&shown)
                            .font(font)
                            .color(palette.muted_foreground),
                    )
                    .sense(Sense::click()),
                )
                .accessible_name(url);
            let response = if shown == *url {
                response
            } else {
                response.on_hover_text(url)
            };
            response.context_menu(|ui| {
                ui.set_width(120.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if crate::common::menu_item(
                    ui,
                    None,
                    lang.pick("Copy", "Copier", "Copiar"),
                    None,
                    false,
                    true,
                )
                .clicked()
                {
                    ui.ctx().copy_text(url.clone());
                    ui.close();
                }
            });
        }
        app_core::AiToolDetail::Command(line) => {
            let shown = Id::unique(("ai-tool-command", line));
            let folded = folded_command(line)
                .filter(|_| !ui.data(|data| data.get_temp(shown).unwrap_or(false)));
            Frame::new()
                .fill(palette.muted)
                .stroke(Stroke::new(HAIRLINE, palette.border))
                .corner_radius(control_radius())
                .inner_margin(crate::theme::margin(SPACE_8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let text = folded.as_deref().unwrap_or(line);
                    ui.add(egui::Label::new(RichText::new(text).monospace()).wrap())
                        .accessible_name(text);
                });
            if folded.is_some()
                && Btn::new(lang.pick(
                    "Show the whole command",
                    "Afficher toute la commande",
                    "Mostrar todo el comando",
                ))
                .quiet()
                .show(ui)
                .clicked()
            {
                ui.data_mut(|data| data.insert_temp(shown, true));
            }
        }
        app_core::AiToolDetail::MarkedCommand { line, marks } => {
            Frame::new()
                .fill(palette.muted)
                .stroke(Stroke::new(HAIRLINE, palette.border))
                .corner_radius(control_radius())
                .inner_margin(crate::theme::margin(SPACE_8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
                    let monospace = egui::FontId::monospace(font.size);
                    ui.add(
                        egui::Label::new(marked_text(
                            line,
                            marks,
                            monospace,
                            palette.foreground,
                            highlight,
                        ))
                        .wrap(),
                    )
                    .accessible_name(line);
                });
        }
        app_core::AiToolDetail::Text(text) => {
            let text = lang.message(text);
            let text = text.as_ref();
            ui.add(egui::Label::new(text).wrap()).accessible_name(text);
        }
        app_core::AiToolDetail::MarkedText { text, marks } => {
            let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
            ui.add(
                egui::Label::new(marked_text(
                    text,
                    marks,
                    font,
                    palette.foreground,
                    highlight,
                ))
                .wrap(),
            )
            .accessible_name(text);
        }
        app_core::AiToolDetail::Field { label, value } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
                crate::common::muted(ui, &lang.message(label));
                ui.add(egui::Label::new(value).wrap())
                    .accessible_name(format!("{}: {value}", lang.message(label)));
            });
        }
        app_core::AiToolDetail::MarkedField {
            label,
            value,
            marks,
        } => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
                crate::common::muted(ui, &lang.message(label));
                let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
                ui.add(
                    egui::Label::new(marked_text(
                        value,
                        marks,
                        font,
                        palette.foreground,
                        highlight,
                    ))
                    .wrap(),
                )
                .accessible_name(format!("{}: {value}", lang.message(label)));
            });
        }
        app_core::AiToolDetail::Sentence(line) => {
            let line = lang.message(line);
            ui.add(egui::Label::new(&*line).wrap())
                .accessible_name(&*line);
        }
    }
}

/// The text with the byte ranges in `marks` drawn over a highlight;
/// clamping each range to character boundaries so a mark never splits one.
fn marked_text(
    text: &str,
    marks: &[app_core::approvals::TextSpan],
    font: egui::FontId,
    color: egui::Color32,
    background: egui::Color32,
) -> egui::WidgetText {
    let mut job = LayoutJob::default();
    let plain = TextFormat {
        font_id: font.clone(),
        color,
        ..TextFormat::default()
    };
    let marked = TextFormat {
        font_id: font,
        color,
        background,
        ..TextFormat::default()
    };
    let mut ranges: Vec<(usize, usize)> = marks
        .iter()
        .filter_map(|mark| {
            let start = clamp_boundary(text, mark.start);
            let end = clamp_boundary(text, mark.end).max(start);
            (end > start).then_some((start, end))
        })
        .collect();
    ranges.sort_unstable();
    let mut at = 0;
    for (start, end) in ranges {
        let start = start.max(at);
        if start >= end || start >= text.len() {
            continue;
        }
        if start > at {
            job.append(&text[at..start], 0.0, plain.clone());
        }
        let end = end.min(text.len());
        job.append(&text[start..end], 0.0, marked.clone());
        at = end;
    }
    if at < text.len() {
        job.append(&text[at..], 0.0, plain.clone());
    }
    if job.text.is_empty() {
        job = LayoutJob::single_section(text.to_owned(), plain);
    }
    egui::WidgetText::LayoutJob(job.into())
}

/// `at`, moved down to the nearest character boundary of `text`.
fn clamp_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// `text` whole when `fits` takes it, or else its start and its end with
/// an ellipsis between them, as long as `fits` allows.
fn middle_cut(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |kept: usize| {
        let end = kept / 2;
        let start = kept - end;
        let mut shown: String = chars[..start].iter().collect();
        shown.push('\u{2026}');
        shown.extend(&chars[chars.len() - end..]);
        shown
    };
    // The most characters that fit, found by halving.
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(&cut(middle)) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    cut(low)
}

/// The ways Allow's menu offers to allow the call beyond this once, each
/// with its words, in the order of `prompt`'s scopes.
fn allow_choices(prompt: &app_core::AiToolPrompt, lang: Lang) -> Vec<(ApprovalScope, String)> {
    prompt
        .scopes
        .iter()
        .filter_map(|scope| {
            let words = match scope {
                ApprovalScope::Once => return None,
                ApprovalScope::Run => lang
                    .pick(
                        "Allow for this run",
                        "Autoriser pour cette exécution",
                        "Permitir en esta ejecución",
                    )
                    .to_owned(),
                ApprovalScope::Hour => lang
                    .pick(
                        "Allow for 1 hour",
                        "Autoriser pendant 1 heure",
                        "Permitir durante 1 hora",
                    )
                    .to_owned(),
                ApprovalScope::Today => lang
                    .pick("Allow today", "Autoriser aujourd'hui", "Permitir hoy")
                    .to_owned(),
                ApprovalScope::Always => {
                    let target = prompt.always.as_deref()?;
                    match lang {
                        Lang::En => format!("Always allow {target}"),
                        Lang::Fr => format!("Toujours autoriser {target}"),
                        Lang::Es => format!("Permitir siempre {target}"),
                    }
                }
            };
            Some((*scope, words))
        })
        .collect()
}

/// How wide Allow draws: its text, and the part that opens its menu when
/// `menu` says it has one.
fn split_width(ui: &Ui, menu: bool, lang: Lang) -> f32 {
    Btn::new(lang.pick("Allow", "Autoriser", "Permitir")).measure(ui)
        + if menu {
            crate::theme::CONTROL_HEIGHT
        } else {
            SPACE_0
        }
}

/// Allow, a split button: its text allows the call once, and the arrow at
/// its end opens a menu of `choices`. Returns the scope you allowed for.
fn allow_button(
    ui: &mut Ui,
    choices: &[(ApprovalScope, String)],
    lang: Lang,
) -> Option<ApprovalScope> {
    let allow_label = lang.pick("Allow", "Autoriser", "Permitir");
    let main = Btn::new(allow_label).variant(Variant::Default);
    if choices.is_empty() {
        return main.show(ui).clicked().then_some(ApprovalScope::Once);
    }
    let palette = Palette::of(ui.ctx());
    let height = crate::theme::CONTROL_HEIGHT;
    let text_width = main.measure(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(text_width + height, height), Sense::hover());
    let left = Rect::from_min_size(rect.min, vec2(text_width, height));
    let right = Rect::from_min_max(pos2(left.right(), rect.top()), rect.max);
    let allow = ui.interact(left, ui.make_persistent_id("allow-once"), Sense::click());
    allow.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, allow_label));
    let more = ui.interact(right, ui.make_persistent_id("allow-more"), Sense::click());
    more.widget_info(|| {
        egui::WidgetInfo::labeled(
            Role::Button,
            true,
            lang.pick(
                "More ways to allow",
                "Autres options d'autorisation",
                "Más opciones para permitir",
            ),
        )
    });
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more));
    ui.ctx().accesskit_node_builder(more.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(open);
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_radius();
        painter.rect_filled(rect, corner, palette.primary);
        let hover_tint = palette.primary_foreground.gamma_multiply(0.15);
        let press_tint = palette.primary_foreground.gamma_multiply(0.28);
        let (start, end) = (
            egui::CornerRadius {
                ne: 0,
                se: 0,
                ..corner
            },
            egui::CornerRadius {
                nw: 0,
                sw: 0,
                ..corner
            },
        );
        if allow.is_pointer_button_down_on() {
            painter.rect_filled(left, start, press_tint);
        } else if allow.hovered() {
            painter.rect_filled(left, start, hover_tint);
        }
        if more.is_pointer_button_down_on() {
            painter.rect_filled(right, end, press_tint);
        } else if more.hovered() || open {
            painter.rect_filled(right, end, hover_tint);
        }
        let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
        painter.text(
            left.center(),
            egui::Align2::CENTER_CENTER,
            allow_label,
            font,
            palette.primary_foreground,
        );
        painter.vline(
            left.right(),
            left.y_range().shrink(SPACE_8),
            Stroke::new(
                crate::theme::HAIRLINE,
                palette.primary_foreground.gamma_multiply(0.3),
            ),
        );
        let arrow = Rect::from_center_size(
            right.center(),
            vec2(crate::theme::ICON_SMALL, crate::theme::ICON_SMALL),
        );
        icons::paint(
            painter,
            icons::CARET_DOWN,
            arrow,
            palette.primary_foreground,
            false,
        );
        if allow.has_focus() {
            crate::common::focus_ring(painter, left, start, &palette);
        }
        if more.has_focus() {
            crate::common::focus_ring(painter, right, end, &palette);
        }
    }
    let mut allowed = allow.clicked().then_some(ApprovalScope::Once);
    let roles = crate::theme::spacing(ui.ctx());
    let label_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let widest = choices
        .iter()
        .map(|(_, words)| {
            ui.painter()
                .layout_no_wrap(words.clone(), label_font.clone(), palette.foreground)
                .size()
                .x
        })
        .fold(SPACE_0, f32::max);
    egui::Popup::menu(&more)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .frame(crate::common::menu_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_END)
        .gap(SPACE_4)
        .show(|ui| {
            ui.set_width(widest + roles.inset_row * 2.0 + SPACE_24);
            ui.spacing_mut().item_spacing.y = SPACE_0;
            for (scope, words) in choices {
                if crate::common::menu_item(ui, None, words, None, false, true).clicked() {
                    allowed = Some(*scope);
                    ui.close();
                }
            }
        });
    allowed
}

/// What the Orb review sheet remembers between frames.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_text_highlights_the_marked_stretches_only() {
        let marks = [app_core::approvals::TextSpan {
            start: 4,
            end: 8,
            text: "safe".to_owned(),
        }];
        let egui::WidgetText::LayoutJob(job) = marked_text(
            "The safe code",
            &marks,
            egui::FontId::monospace(14.0),
            egui::Color32::WHITE,
            egui::Color32::YELLOW,
        ) else {
            panic!("a layout job");
        };
        let marked: Vec<&str> = job
            .sections
            .iter()
            .filter(|section| section.format.background != egui::Color32::TRANSPARENT)
            .map(|section| &job.text[section.byte_range.start.0..section.byte_range.end.0])
            .collect();
        assert_eq!(marked, ["safe"], "{job:?}");
        assert_eq!(job.text, "The safe code");
    }
}
