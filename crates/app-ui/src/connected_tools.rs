//! What the kernel draws for the MCP servers that Chat and Orbs use: the
//! Connected tools list on each plugin's page in Settings, and the dialog
//! that adds or changes one. No plugin draws or answers any of it, so none
//! can add a server, start a program or read a key.

use app_core::{
    AUTHORIZATION, App, McpDraft, McpDraftKey, McpProblem, McpSave, McpSaving, McpServerRow,
    McpState, i18n::Lang,
};
use egui::{
    Align, Frame, Id, Key, Label, Layout, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui,
    UiBuilder, accesskit::Role, pos2, vec2,
};

use crate::{
    ai::{alert, section_title},
    common::{
        self, Btn, NodeBounds, Size, Variant, description, dialog, dialog_footer, dialog_title,
        field_label, muted, section_card, switch,
    },
    icons,
    theme::{
        BODY_SIZE, HAIRLINE, ICON_SMALL, Palette, SPACE_0, SPACE_2, SPACE_4, SPACE_8, SPACE_12,
        SPACE_16, SUPPORTING_SIZE, Weight, control_sm_radius, font, margin, margin_xy,
    },
};

const DIALOG_WIDTH: f32 = 440.0;
const ROW: f32 = 56.0;
/// The tallest a server's tools draw before they scroll.
const TOOLS_HEIGHT: f32 = 240.0;

/// What the list and its dialogs remember between frames.
#[derive(Default)]
pub(crate) struct ConnectedToolsView {
    /// The server whose tools show.
    open: Option<String>,
    form: Option<Form>,
    /// The server that a dialog asks to remove, by ID and name.
    removing: Option<(String, String)>,
    problem: Option<String>,
}

/// The dialog that adds or changes a server.
struct Form {
    draft: McpDraft,
    /// The servers of the JSON you pasted that come after this one.
    next: Vec<McpDraft>,
    problem: Option<String>,
    /// It didn't work, but Noura can keep it as it is.
    can_keep: bool,
    /// The server asks you to sign in.
    sign_in: bool,
    /// The Orbs that can use it at once, for the draft they were read for.
    waiting: (McpDraft, Vec<String>),
    focused: bool,
}

impl Form {
    fn new(draft: McpDraft, next: Vec<McpDraft>) -> Self {
        Self {
            draft,
            next,
            problem: None,
            can_keep: false,
            sign_in: false,
            waiting: Default::default(),
            focused: false,
        }
    }
}

impl Form {
    fn save(&mut self, app: &App, how: McpSave) {
        let pasted = if self.draft.local {
            &self.draft.command
        } else {
            &self.draft.address
        };
        self.can_keep = false;
        self.problem = match McpDraft::from_json(pasted) {
            Some(Err(problem)) => Some(problem),
            _ => app
                .save_mcp_draft(&self.draft, how)
                .err()
                .map(|error| error.message),
        };
    }

    /// Whether the dialog's button signs in: the server asks for it, and
    /// you typed no key instead.
    fn signs_in(&self) -> bool {
        self.sign_in && self.draft.keys.iter().all(|key| key.value.is_empty())
    }
}

/// The part's name, with the word that people who know it look for.
fn heading(lang: Lang) -> &'static str {
    lang.pick(
        "Connected tools (MCP)",
        "Outils connectés (MCP)",
        "Herramientas conectadas (MCP)",
    )
}

/// The same name where MCP was said already, as in an Orb's panel.
pub(crate) fn short_heading(lang: Lang) -> &'static str {
    lang.pick(
        "Connected tools",
        "Outils connectés",
        "Herramientas conectadas",
    )
}

/// How a server stands in a few words, and whether that's an error.
fn status(row: &McpServerRow, lang: Lang) -> (String, bool) {
    let words = match row.state {
        Some(McpState::Off) => lang.pick("Off", "Désactivé", "Desactivado"),
        None | Some(McpState::Checking) => lang.pick(
            "Connecting\u{2026}",
            "Connexion\u{2026}",
            "Conectando\u{2026}",
        ),
        Some(McpState::Working) => return (tool_count(row.tools, lang), false),
        Some(McpState::Problem(problem)) => {
            let words = match problem {
                McpProblem::NeedsKey => {
                    lang.pick("Needs a key", "Clé requise", "Necesita una clave")
                }
                McpProblem::NeedsSignIn | McpProblem::NoSignIn | McpProblem::SignInFailed => lang
                    .pick(
                        "Needs sign-in",
                        "Connexion requise",
                        "Requiere iniciar sesión",
                    ),
                McpProblem::KeyRefused => {
                    lang.pick("Key refused", "Clé refusée", "Clave rechazada")
                }
                McpProblem::NoProgram | McpProblem::NotStarted => {
                    lang.pick("Doesn't start", "Ne démarre pas", "No se inicia")
                }
                _ => lang.pick("Not reachable", "Injoignable", "Sin conexión"),
            };
            return (words.to_owned(), !asks(problem));
        }
    };
    (words.to_owned(), false)
}

/// Whether the server only waits for you, so nothing went wrong.
fn asks(problem: McpProblem) -> bool {
    matches!(problem, McpProblem::NeedsKey | McpProblem::NeedsSignIn)
}

fn sign_in_words(lang: Lang) -> &'static str {
    lang.pick("Sign in", "Se connecter", "Iniciar sesión")
}

fn tool_count((on, all): (usize, usize), lang: Lang) -> String {
    match (on == all, all) {
        (_, 0) => lang
            .pick("No tools", "Aucun outil", "Sin herramientas")
            .to_owned(),
        (true, 1) => lang.pick("1 tool", "1 outil", "1 herramienta").to_owned(),
        (true, _) => match lang {
            Lang::En => format!("{all} tools"),
            Lang::Fr => format!("{all} outils"),
            Lang::Es => format!("{all} herramientas"),
        },
        (false, _) => match lang {
            Lang::En => format!("{on} of {all} tools on"),
            Lang::Fr => format!("{on} outils activés sur {all}"),
            Lang::Es => format!("{on} de {all} herramientas activas"),
        },
    }
}

/// The Connected tools part of a plugin's page.
pub(crate) fn settings(ui: &mut Ui, app: &mut App, view: &mut ConnectedToolsView) {
    let lang = app.lang();
    app.check_mcp_servers(None);
    let rows = app.mcp_server_rows();
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(heading(lang));
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        section_title(ui, heading(lang));
        if let Some(problem) = &view.problem {
            alert(ui, problem);
        }
        let mut add = false;
        section_card(ui.ctx()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_0;
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    line(ui);
                }
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Group)
                    .accessibility_label(&row.name);
                ui.push_id(("connected-tools", &row.id), |ui| {
                    ui.bounded_scope(builder, |ui| server(ui, app, view, row));
                });
            }
            if !rows.is_empty() {
                line(ui);
            }
            Frame::new()
                .inner_margin(margin_xy(SPACE_16, SPACE_12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if rows.is_empty() {
                            muted(
                                ui,
                                lang.pick(
                                    "No connected tools",
                                    "Aucun outil connecté",
                                    "Sin herramientas conectadas",
                                ),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            add = Btn::new(connect_words(lang))
                                .size(Size::Sm)
                                .show(ui)
                                .clicked();
                        });
                    });
                });
        });
        if add {
            app.end_mcp_saving();
            view.form = Some(Form::new(McpDraft::default(), Vec::new()));
        }
    });
    form_dialog(ui, app, view);
    remove_dialog(ui, app, view);
}

fn connect_words(lang: Lang) -> &'static str {
    lang.pick(
        "Connect tools",
        "Connecter des outils",
        "Conectar herramientas",
    )
}

/// A divider between two rows of the card.
fn line(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let y = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(HAIRLINE, palette.border),
    );
}

/// One server: its name and how it stands, which open what it offers, and
/// its switch.
fn server(ui: &mut Ui, app: &mut App, view: &mut ConnectedToolsView, row: &McpServerRow) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let open = view.open.as_deref() == Some(&row.id);
    let mut on = row.state != Some(McpState::Off);
    let mut toggled = false;
    let (words, wrong) = status(row, lang);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let width = (ui.available_width() - 32.0 - SPACE_16 - SPACE_8).max(0.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &row.name));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_expanded(open);
            node.set_description(words.clone());
        });
        let room = (width - SPACE_16 - SPACE_12 - ICON_SMALL - SPACE_8).max(0.0);
        let cut = |text: &str, font: egui::FontId| {
            egui::WidgetText::from(text).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                room,
                font,
            )
        };
        let name = cut(&row.name, font(ui.ctx(), BODY_SIZE, Weight::Medium));
        let state = cut(&words, egui::FontId::proportional(SUPPORTING_SIZE));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let inside = rect.shrink2(vec2(SPACE_4, SPACE_4));
            let corner = control_sm_radius();
            if response.is_pointer_button_down_on() {
                let pressed = common::mix(palette.control_hover, palette.foreground, 0.04);
                painter.rect_filled(inside, corner, pressed);
            } else if response.hovered() {
                painter.rect_filled(inside, corner, palette.control_hover);
            }
            let left = rect.left() + SPACE_16;
            let height = name.size().y + 2.0 + state.size().y;
            let top = rect.center().y - height / 2.0;
            let under = top + name.size().y + 2.0;
            painter.galley(pos2(left, top), name, palette.foreground);
            let color = if wrong {
                palette.destructive
            } else {
                palette.muted_foreground
            };
            painter.galley(pos2(left, under), state, color);
            let caret = Rect::from_center_size(
                pos2(inside.right() - SPACE_12, rect.center().y),
                vec2(ICON_SMALL, ICON_SMALL),
            );
            let icon = if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            };
            icons::paint(painter, icon, caret, palette.muted_foreground, false);
            if response.has_focus() {
                common::focus_ring(painter, inside, corner, &palette);
            }
        }
        if response.clicked() {
            view.open = (!open).then(|| row.id.clone());
        }
        toggled = switch(ui, &mut on, &row.name, true).changed();
    });
    if toggled {
        view.problem = app
            .turn_mcp_server(&row.id, on)
            .err()
            .map(|error| error.message);
    }
    if open {
        details(ui, app, view, row);
    }
}

/// What's wrong with a server and its tools, then Edit and Remove.
fn details(ui: &mut Ui, app: &mut App, view: &mut ConnectedToolsView, row: &McpServerRow) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    Frame::new()
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 0,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_8;
            let problem = match row.state {
                Some(McpState::Problem(problem)) => Some(problem),
                _ => None,
            };
            if let Some(problem) = problem {
                if asks(problem) {
                    let words = common::message(ui.ctx(), problem.message()).into_owned();
                    description(ui, &words);
                } else {
                    alert(ui, problem.message());
                }
            }
            let mut flipped = None;
            let tools = app.mcp_server_tools(&row.id);
            ScrollArea::vertical()
                .id_salt("tools")
                .max_height(TOOLS_HEIGHT)
                .min_scrolled_height(TOOLS_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    for tool in &tools {
                        common::centered_row(ui, 36.0, |ui| {
                            let width = (ui.available_width() - 32.0 - SPACE_16).max(0.0);
                            common::row_text(ui, width, |ui| {
                                ui.spacing_mut().item_spacing.y = SPACE_2; // half-step: a tool and its description
                                ui.add(
                                    Label::new(RichText::new(&tool.name).size(BODY_SIZE))
                                        .truncate(),
                                );
                                // The server wrote it, so it stays on one
                                // line, whatever it holds.
                                let words: Vec<&str> =
                                    tool.description.split_whitespace().take(40).collect();
                                if !words.is_empty() {
                                    ui.add(
                                        Label::new(
                                            RichText::new(words.join(" "))
                                                .size(SUPPORTING_SIZE)
                                                .color(palette.muted_foreground),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let mut on = tool.on;
                                if switch(ui, &mut on, &tool.name, true).changed() {
                                    flipped = Some((tool.name.clone(), on));
                                }
                            });
                        });
                    }
                });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let sign_in = problem == Some(McpProblem::NeedsSignIn);
                if sign_in
                    && Btn::new(sign_in_words(lang))
                        .variant(Variant::Default)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    && let Some(draft) = app.mcp_draft(&row.id)
                {
                    app.end_mcp_saving();
                    let mut form = Form::new(draft, Vec::new());
                    form.save(app, McpSave::SignIn);
                    view.form = Some(form);
                }
                let edit = Btn::new(lang.pick("Edit", "Modifier", "Editar")).size(Size::Sm);
                if edit.show(ui).clicked()
                    && let Some(draft) = app.mcp_draft(&row.id)
                {
                    app.end_mcp_saving();
                    view.form = Some(Form::new(draft, Vec::new()));
                }
                if problem.is_some()
                    && !sign_in
                    && Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                {
                    app.check_mcp_servers(Some(&row.id));
                }
                if Btn::new(lang.pick("Remove", "Retirer", "Quitar"))
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                {
                    view.removing = Some((row.id.clone(), row.name.clone()));
                }
            });
            if let Some((tool, on)) = flipped {
                view.problem = app
                    .turn_mcp_tool(&row.id, &tool, on)
                    .err()
                    .map(|error| error.message);
            }
        });
}

/// Asks before a server and its keys go.
fn remove_dialog(ui: &mut Ui, app: &mut App, view: &mut ConnectedToolsView) {
    let Some((id, name)) = view.removing.clone() else {
        return;
    };
    let lang = app.lang();
    let title = match lang {
        Lang::En => format!("Remove {name}?"),
        Lang::Fr => format!("Retirer {name}\u{a0}?"),
        Lang::Es => format!("¿Quitar {name}?"),
    };
    let mut close = false;
    let modal = dialog(ui.ctx(), Id::unique("connected-tools-remove")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(&title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(380.0);
            dialog_title(ui, &title);
            description(
                ui,
                lang.pick(
                    "Its saved keys are deleted too.",
                    "Ses clés enregistrées sont aussi supprimées.",
                    "También se eliminan sus claves guardadas.",
                ),
            );
            let pressed = dialog_footer(
                ui,
                vec![
                    Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                    Btn::new(lang.pick("Remove", "Retirer", "Quitar"))
                        .variant(Variant::Destructive),
                ],
            );
            if ui.memory(|memory| memory.focused().is_none()) {
                pressed[0].request_focus();
            }
            if pressed[1].clicked() {
                view.problem = app.remove_mcp_server(&id).err().map(|error| error.message);
                view.open = None;
            }
            close = pressed.iter().any(egui::Response::clicked);
        });
    });
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if close || modal.should_close() {
        view.removing = None;
    }
}

/// What you did in the dialog this frame.
#[derive(Default)]
struct Did {
    save: bool,
    keep: bool,
    close: bool,
}

/// What the dialog does now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    No,
    Testing,
    SigningIn,
}

/// The dialog that adds a server or changes one. It connects to the server
/// before Noura keeps it.
fn form_dialog(ui: &mut Ui, app: &mut App, view: &mut ConnectedToolsView) {
    let Some(form) = view.form.as_mut() else {
        return;
    };
    let lang = app.lang();
    let busy = match app.mcp_saving() {
        Some(McpSaving::Testing) => Busy::Testing,
        Some(McpSaving::SigningIn) => Busy::SigningIn,
        Some(McpSaving::Failed(problem)) => {
            form.sign_in = matches!(problem, McpProblem::NeedsSignIn | McpProblem::SignInFailed);
            form.problem =
                (problem != McpProblem::NeedsSignIn).then(|| problem.message().to_owned());
            form.can_keep = !form.sign_in;
            // The field it asks for shows with the sentence.
            if !form.draft.local && form.draft.keys.is_empty() && problem == McpProblem::NeedsKey {
                form.draft.keys.push(authorization());
            }
            app.end_mcp_saving();
            Busy::No
        }
        Some(McpSaving::NotKept(problem)) => {
            form.problem = Some(problem);
            app.end_mcp_saving();
            Busy::No
        }
        Some(McpSaving::Saved(id)) => {
            app.end_mcp_saving();
            view.problem = None;
            view.open = Some(id);
            let mut next = std::mem::take(&mut form.next);
            view.form = (!next.is_empty()).then(|| Form::new(next.remove(0), next));
            ui.ctx().request_repaint();
            return;
        }
        None => Busy::No,
    };
    let title = match form.draft.id {
        Some(_) => lang.pick(
            "Edit connection",
            "Modifier la connexion",
            "Editar conexión",
        ),
        None => connect_words(lang),
    };
    if form.waiting.0 != form.draft {
        form.waiting = (form.draft.clone(), app.orbs_awaiting_mcp(&form.draft));
    }
    let mut did = Did::default();
    let modal = dialog(ui.ctx(), Id::unique("connected-tools-form")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = SPACE_8;
            dialog_title(ui, title);
            ui.add_space(SPACE_4);
            let room = (ui.ctx().content_rect().height() - 240.0).max(160.0);
            ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if busy != Busy::No {
                        ui.disable();
                    }
                    fields(ui, form, lang, &mut did);
                });
            let words = match busy {
                Busy::SigningIn => Some(lang.pick(
                    "Finish signing in in your browser.",
                    "Terminez la connexion dans votre navigateur.",
                    "Termina de iniciar sesión en tu navegador.",
                )),
                Busy::No if form.sign_in && form.problem.is_none() => Some(lang.pick(
                    "Sign in to use this server.",
                    "Connectez-vous pour utiliser ce serveur.",
                    "Inicia sesión para usar este servidor.",
                )),
                _ => None,
            };
            if let Some(words) = words {
                description(ui, words);
            }
            footer(ui, form, busy, lang, &mut did);
        });
    });
    // Escape closes this dialog rather than Settings underneath.
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if did.close || modal.should_close() {
        app.end_mcp_saving();
        view.form = None;
        return;
    }
    if (did.save || did.keep) && busy == Busy::No {
        let how = if did.keep {
            McpSave::Untested
        } else if form.signs_in() {
            McpSave::SignIn
        } else {
            McpSave::Tested
        };
        form.save(app, how);
        ui.ctx().request_repaint();
    }
}

fn authorization() -> McpDraftKey {
    McpDraftKey {
        name: AUTHORIZATION.to_owned(),
        ..McpDraftKey::default()
    }
}

fn fields(ui: &mut Ui, form: &mut Form, lang: Lang, did: &mut Did) {
    let palette = Palette::of(ui.ctx());
    if form.draft.id.is_none() {
        let was = form.draft.local;
        common::segmented(
            ui,
            &[
                (
                    false,
                    lang.pick("Web address", "Adresse Web", "Dirección web"),
                ),
                (
                    true,
                    lang.pick("On this computer", "Sur cet ordinateur", "En este equipo"),
                ),
            ],
            &mut form.draft.local,
        );
        if form.draft.local != was {
            form.problem = None;
            form.can_keep = false;
            form.sign_in = false;
            form.draft.keys.clear();
        }
        ui.add_space(SPACE_4);
    }
    let (label, hint) = if form.draft.local {
        (
            lang.pick("Command", "Commande", "Comando"),
            lang.pick(
                "Type a command or paste JSON",
                "Entrez une commande ou collez du JSON",
                "Escribe un comando o pega JSON",
            ),
        )
    } else {
        (
            lang.pick("Address", "Adresse", "Dirección"),
            lang.pick(
                "Paste an address or JSON",
                "Collez une adresse ou du JSON",
                "Pega una dirección o JSON",
            ),
        )
    };
    let text = if form.draft.local {
        &mut form.draft.command
    } else {
        &mut form.draft.address
    };
    let where_it_is = field(ui, "place", label, hint, text, false, did);
    if !form.focused {
        form.focused = true;
        where_it_is.request_focus();
    }
    if where_it_is.changed() {
        form.sign_in = false;
    }
    if where_it_is.changed()
        && let Some(Ok(mut drafts)) = McpDraft::from_json(text)
    {
        // The field's undo would keep the keys that the JSON holds.
        egui::text_edit::TextEditState::default().store(ui.ctx(), where_it_is.id);
        let mut first = drafts.remove(0);
        first.id = form.draft.id.take();
        form.draft = first;
        form.next = drafts;
        form.problem = None;
        form.can_keep = false;
    }
    if form.draft.local
        && let Some(parts) = form.draft.starts().filter(|parts| !parts.is_empty())
    {
        starts(ui, &parts, lang);
    }
    ui.add_space(SPACE_4);
    field(
        ui,
        "name",
        lang.pick("Name", "Nom", "Nombre"),
        "",
        &mut form.draft.name,
        false,
        did,
    );
    let mut dropped = None;
    for (index, key) in form.draft.keys.iter_mut().enumerate() {
        ui.add_space(SPACE_4);
        ui.push_id(("key", index), |ui| {
            if key_fields(ui, key, form.draft.local, lang, did) {
                dropped = Some(index);
            }
        });
    }
    if let Some(index) = dropped {
        form.draft.keys.remove(index);
    }
    if Btn::new(lang.pick("Add key", "Ajouter une clé", "Agregar clave"))
        .icon(icons::PLUS)
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .show(ui)
        .clicked()
    {
        let plain = !form.draft.local && form.draft.keys.is_empty();
        form.draft.keys.push(if plain {
            authorization()
        } else {
            McpDraftKey::default()
        });
    }
    if !form.waiting.1.is_empty() {
        let orbs = form.waiting.1.join(", ");
        let words = match lang {
            Lang::En => format!("Orbs that can use it right away: {orbs}."),
            Lang::Fr => format!("Orbs qui pourront l'utiliser immédiatement\u{a0}: {orbs}."),
            Lang::Es => format!("Orbs que podrán usarlo de inmediato: {orbs}."),
        };
        ui.label(
            RichText::new(words)
                .size(BODY_SIZE)
                .color(palette.foreground),
        );
    }
    if let Some(problem) = &form.problem {
        ui.add_space(SPACE_4);
        alert(ui, problem);
    }
}

/// The exact command Noura will run, one argument after the other with any
/// key's name in its value's place, and what a program can do.
fn starts(ui: &mut Ui, parts: &[String], lang: Lang) {
    let palette = Palette::of(ui.ctx());
    let label = lang.pick("Noura will run", "Noura exécutera", "Noura ejecutará");
    let command = parts
        .iter()
        .map(|part| {
            if part.is_empty() || part.contains(|ch: char| ch.is_whitespace() || ch == '"') {
                format!("{part:?}")
            } else {
                part.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .fill(palette.muted)
            .corner_radius(control_sm_radius())
            .inner_margin(margin(SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_4;
                ui.label(
                    RichText::new(label)
                        .size(SUPPORTING_SIZE)
                        .color(palette.muted_foreground),
                );
                ui.add(
                    Label::new(RichText::new(command).monospace().size(SUPPORTING_SIZE))
                        .selectable(true)
                        .wrap(),
                );
                ui.add_space(SPACE_4);
                ui.label(
                    RichText::new(lang.pick(
                        "This program can open and change any of your files.",
                        "Ce programme peut ouvrir et modifier tous vos fichiers.",
                        "Este programa puede abrir y cambiar cualquiera de tus archivos.",
                    ))
                    .size(SUPPORTING_SIZE),
                );
            });
    });
}

/// A labeled text field the width of the dialog. Enter saves.
fn field(
    ui: &mut Ui,
    id: &str,
    label: &str,
    hint: &str,
    text: &mut String,
    secret: bool,
    did: &mut Did,
) -> egui::Response {
    field_label(ui, label);
    let response = ui
        .add(
            TextEdit::singleline(text)
                .id_salt(id)
                .password(secret)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        )
        .accessible_name(label);
    did.save |= response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    response
}

/// One key: its value, and its name unless it's a remote server's usual
/// one. Returns whether you removed it.
fn key_fields(ui: &mut Ui, key: &mut McpDraftKey, local: bool, lang: Lang, did: &mut Did) -> bool {
    let usual = !local && key.name == AUTHORIZATION;
    let key_words = lang.pick("Key", "Clé", "Clave");
    let hint = if key.saved {
        lang.pick(
            "Saved in your keychain",
            "Enregistrée dans votre trousseau",
            "Guardada en tu llavero",
        )
    } else {
        ""
    };
    field_label(ui, key_words);
    let mut removed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let label = if usual {
            lang.pick("Remove key", "Retirer la clé", "Quitar clave")
                .to_owned()
        } else {
            match lang {
                Lang::En => format!("Remove key {}", key.name),
                Lang::Fr => format!("Retirer la clé {}", key.name),
                Lang::Es => format!("Quitar clave {}", key.name),
            }
        };
        let remove = Btn::icon_only(icons::CLOSE, label.trim_end()).variant(Variant::Ghost);
        let room = remove.room_before(ui);
        if !usual {
            let name = lang.pick("Key name", "Nom de la clé", "Nombre de la clave");
            ui.add(
                TextEdit::singleline(&mut key.name)
                    .id_salt("key-name")
                    .hint_text(if local { "API_KEY" } else { "X-Api-Key" })
                    .desired_width((room - SPACE_8) * 0.4),
            )
            .accessible_name(name);
        }
        let width = if usual { room } else { (room - SPACE_8) * 0.6 };
        let value = ui
            .add(
                TextEdit::singleline(&mut *key.value)
                    .id_salt("key-value")
                    .password(true)
                    .hint_text(hint)
                    .desired_width(width),
            )
            .accessible_name(key_words);
        did.save |= value.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        removed = remove.show(ui).clicked();
    });
    removed
}

fn footer(ui: &mut Ui, form: &Form, busy: Busy, lang: Lang, did: &mut Did) {
    let idle = busy == Busy::No;
    let save = if busy == Busy::Testing {
        lang.pick(
            "Connecting\u{2026}",
            "Connexion\u{2026}",
            "Conectando\u{2026}",
        )
    } else if busy == Busy::SigningIn || form.signs_in() {
        sign_in_words(lang)
    } else if form.draft.id.is_some() {
        lang.pick("Save", "Enregistrer", "Guardar")
    } else {
        lang.pick("Connect", "Connecter", "Conectar")
    };
    let place = if form.draft.local {
        &form.draft.command
    } else {
        &form.draft.address
    };
    let ready = idle && !place.trim().is_empty();
    let mut buttons = vec![Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))];
    let keep = form.can_keep && idle;
    if keep {
        buttons.push(Btn::new(lang.pick(
            "Save anyway",
            "Enregistrer quand même",
            "Guardar de todos modos",
        )));
    }
    buttons.push(Btn::new(save).variant(Variant::Default).enabled(ready));
    let pressed = dialog_footer(ui, buttons);
    did.close = pressed[0].clicked();
    did.keep = keep && pressed[1].clicked();
    did.save |= pressed.last().is_some_and(egui::Response::clicked);
    did.save &= ready;
}
