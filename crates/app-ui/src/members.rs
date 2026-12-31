//! The Members section of Settings (sync-v2.md §8, §11): the workspace's
//! people with their roles and actions, invitations, restricted folders,
//! and leaving the workspace. It draws separate cards matching the rest of
//! Settings and hands each choice to `app-core`.

use std::collections::HashMap;

use app_core::App;
use app_core::i18n::Lang;
use app_core::members::{
    FolderEntry, Id, Level, MemberEntry, MembersAction, MembersScreen, PERSON_NAME_MAX_CHARS, Role,
    role_name,
};
use egui::{
    Color32, RichText, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo, accesskit, vec2,
};

use crate::common::{self, Btn, NodeBounds, Size, Variant, description, dialog_title, field_label};
use crate::theme::{
    BODY_SIZE, CONTROL_HEIGHT, HAIRLINE, Palette, ROW_HEIGHT, SPACE_0, SPACE_4, SPACE_8, SPACE_12,
    SPACE_16, SPACE_24, SUPPORTING_SIZE, Weight, control_sm_radius, font, margin_xy,
};

fn role_label(role: Role, lang: Lang) -> &'static str {
    match lang {
        Lang::En => role_name(role),
        Lang::Fr => match role {
            Role::Owner => "Propriétaire",
            Role::Admin => "Administrateur",
            Role::Editor => "Éditeur",
            Role::Viewer => "Lecteur",
        },
        Lang::Es => match role {
            Role::Owner => "Propietario",
            Role::Admin => "Administrador",
            Role::Editor => lang.pick("Editor", "Éditeur", "Editor"),
            Role::Viewer => "Lector",
        },
    }
}

fn btn(ui: &mut Ui, label: &str, variant: Variant, enabled: bool) -> bool {
    Btn::new(label)
        .variant(variant)
        .size(Size::Sm)
        .enabled(enabled)
        .show(ui)
        .clicked()
}

/// A calm, subtle role badge with muted fill, hairline border, and rounded
/// control radius.
fn role_badge(ui: &mut Ui, text: &str) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        palette.muted_foreground,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + SPACE_16, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            control_sm_radius(),
            palette.muted,
            Stroke::new(HAIRLINE, palette.border),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            rect.center() - galley.size() / 2.0,
            galley,
            palette.muted_foreground,
        );
    }
    response
}

fn measure_role_badge(ui: &Ui, text: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    galley.size().x + SPACE_16
}

/// What the section remembers between frames.
#[derive(Default)]
pub(crate) struct MembersView {
    /// Whether the section asked for the list since it opened.
    pub(crate) refreshed: bool,
    /// Your name, as members and invitees see it.
    your_name: String,
    /// The name the field last took from the workspace.
    known_name: Option<String>,
    /// The name you last gave.
    sent_name: String,
    /// The role chosen in the Invitations picker.
    invite_role: Option<Role>,
    /// The folder you're about to restrict.
    new_folder: String,
    /// Candidate currently picked in "Add member" for each restricted folder.
    adding_to_folder: HashMap<[u8; 16], Id>,
    /// The change waiting for you to confirm.
    confirm: Option<Confirm>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Confirm {
    Remove(Id, String),
    Transfer(Id, String),
    Leave,
    TakeOff(Id, Id, String),
    HandOff(Id, Id, String),
    DeleteFolder(Id, String),
}

fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .accessibility_role(accesskit::Role::Group)
        .accessibility_label(title);
    ui.bounded_scope(builder, add);
}

fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// A standalone card holding one action button, matching Account's Sign out.
fn lone_button(ui: &mut Ui, label: &str, variant: Variant, enabled: bool) -> bool {
    let mut clicked = false;
    common::settings_list_card(ui, |ui| {
        common::settings_row(ui, |ui| {
            clicked = Btn::new(label)
                .variant(variant)
                .size(Size::Sm)
                .enabled(enabled)
                .show(ui)
                .clicked();
        });
    });
    ui.add_space(SPACE_24);
    clicked
}

/// Capitalize the first Unicode scalar of `text` for secondary metadata lines.
fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Splits a translated member label (`"You, owner, 1 device"`) into its
/// primary name (`"You"`) and optional secondary detail (`"1 device"`).
fn split_member_label(translated: &str) -> (String, Option<String>) {
    let mut parts = translated.split(", ");
    let Some(who) = parts.next() else {
        return (translated.to_owned(), None);
    };
    let Some(_role) = parts.next() else {
        return (translated.to_owned(), None);
    };
    let rest: Vec<&str> = parts.collect();
    let detail = (!rest.is_empty()).then(|| rest.join(", "));
    (who.to_owned(), detail)
}

/// Splits a translated invitation or grant label (`"Title, rest"`) on its
/// first comma into a primary title and sentence-cased supporting detail.
fn split_first_comma(translated: &str) -> (String, Option<String>) {
    match translated.split_once(", ") {
        Some((head, tail)) => (head.to_owned(), Some(sentence_case(tail))),
        None => (translated.to_owned(), None),
    }
}

/// Ask for the members the first time Settings shows the Sync page.
pub(crate) fn refresh_once(app: &mut App, view: &mut MembersView) {
    if !view.refreshed {
        view.refreshed = true;
        app.members_action(MembersAction::Refresh);
    }
}

/// Draws the Members cards, for a workspace that syncs.
pub(crate) fn section(ui: &mut Ui, app: &mut App, view: &mut MembersView) {
    let lang = app.lang();
    let screen = app.members();
    if let Some(link) = &screen.copy {
        ui.ctx().copy_text(link.0.to_string());
        app.members_action(MembersAction::Copied);
    }
    let mut actions = Vec::new();
    draw(ui, &screen, view, &mut actions, lang);
    for action in actions {
        app.members_action(action);
    }
}

/// Draws the files and folders that wait before more people can read them,
/// at the top of the Sync page.
pub(crate) fn waiting(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let screen = app.members();
    if screen.unavailable.is_some() || (screen.moves.is_empty() && screen.held.is_empty()) {
        return;
    }
    let idle = !screen.busy;
    let mut actions = Vec::new();
    let title = lang.pick(
        "Files waiting for you",
        "Fichiers en attente",
        "Archivos pendientes",
    );
    crate::settings::card_list_group(ui, title, |ui| {
        draw_waiting(ui, &screen, &mut actions, idle, lang);
    });
    for action in actions {
        app.members_action(action);
    }
}

fn draw_waiting(
    ui: &mut Ui,
    screen: &MembersScreen,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let mut first = true;
    for entry in &screen.moves {
        if !first {
            common::settings_divider(ui);
        }
        first = false;
        let label = move_line(lang, &entry.path, entry.people);
        group(ui, &label, |ui| {
            common::settings_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new(lang.pick("Move", "Déplacer", "Mover")).size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                common::row_text(ui, text_width, |ui| {
                    ui.add(egui::Label::new(&label).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button.enabled(idle).show(ui).clicked() {
                        actions.push(MembersAction::ConfirmMove {
                            rid: entry.rid,
                            shown: entry.shown.clone(),
                        });
                    }
                });
            });
        });
    }
    for entry in &screen.held {
        if !first {
            common::settings_divider(ui);
        }
        first = false;
        let label = lang.message(&entry.label);
        group(ui, &label, |ui| {
            common::settings_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new(lang.pick("Confirm", "Confirmer", "Confirmar"))
                    .variant(Variant::Default)
                    .size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                common::row_text(ui, text_width, |ui| {
                    ui.add(egui::Label::new(label.as_ref()).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button.enabled(idle).show(ui).clicked() {
                        actions.push(MembersAction::ConfirmHeld {
                            folder: entry.folder.clone(),
                            people: entry.people.clone(),
                        });
                    }
                });
            });
        });
    }
}

/// Draw the cards for People, Invitations, Restricted folders, and Leave.
fn draw(
    ui: &mut Ui,
    screen: &MembersScreen,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    lang: Lang,
) {
    let mut had_banner = false;
    if let Some(problem) = &screen.problem {
        alert(ui, problem);
        had_banner = true;
    }
    if let Some(notice) = &screen.notice {
        common::message_label(ui, notice);
        had_banner = true;
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(ui, lang.pick("Working…", "Traitement…", "Procesando…"));
        });
        had_banner = true;
    }
    if had_banner {
        ui.add_space(SPACE_8);
    }
    let idle = !screen.busy;

    confirm_dialog(ui, view, actions, idle, lang);
    people_card(ui, screen, view, actions, idle, lang);
    invitations_card(ui, screen, view, actions, idle, lang);
    restricted_card(ui, screen, view, actions, idle, lang);
    leave_card(ui, screen, view, idle, lang);
}

fn confirm_dialog(
    ui: &mut Ui,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let confirm_open_id = egui::Id::unique("members-confirm-open");
    let Some(confirm) = view.confirm.clone() else {
        ui.data_mut(|data| data.remove::<bool>(confirm_open_id));
        return;
    };
    let was_open = ui.data(|data| data.get_temp::<bool>(confirm_open_id).unwrap_or(false));
    let (title, question, button, variant, action) = match &confirm {
        Confirm::Remove(account, who) => (
            lang.pick("Remove member?", "Retirer le membre ?", "¿Quitar miembro?"),
            match lang {
                Lang::En => format!("{who} stops syncing."),
                Lang::Fr => format!("La synchronisation s'arrête pour {who}."),
                Lang::Es => format!("{who} dejará de sincronizar."),
            },
            lang.pick("Remove", "Retirer", "Quitar"),
            Variant::Destructive,
            MembersAction::Remove(*account),
        ),
        Confirm::Transfer(account, who) => (
            lang.pick(
                "Transfer ownership?",
                "Transférer la propriété ?",
                "¿Transferir propiedad?",
            ),
            match lang {
                Lang::En => format!("Make {who} the owner? You become an admin."),
                Lang::Fr => {
                    format!("Nommer {who} propriétaire ? Vous deviendrez administrateur.")
                }
                Lang::Es => {
                    format!("¿Hacer propietario a {who}? Pasarás a ser administrador.")
                }
            },
            lang.pick("Make owner", "Nommer propriétaire", "Hacer propietario"),
            Variant::Default,
            MembersAction::TransferOwner(*account),
        ),
        Confirm::Leave => (
            lang.pick(
                "Leave workspace?",
                "Quitter l'espace de travail ?",
                "¿Salir del espacio de trabajo?",
            ),
            lang.pick(
                "Your devices stop syncing this workspace.",
                "Vos appareils arrêtent de synchroniser cet espace de travail.",
                "Tus dispositivos dejan de sincronizar este espacio de trabajo.",
            )
            .to_owned(),
            lang.pick("Leave", "Quitter", "Salir"),
            Variant::Destructive,
            MembersAction::Leave,
        ),
        Confirm::TakeOff(domain, account, who) => (
            lang.pick(
                "Remove folder access?",
                "Retirer l'accès au dossier ?",
                "¿Quitar acceso a la carpeta?",
            ),
            match lang {
                Lang::En => format!("{who} can\u{2019}t read new changes."),
                Lang::Fr => format!("{who} ne pourra plus lire les nouvelles modifications."),
                Lang::Es => format!("{who} no podrá leer los cambios nuevos."),
            },
            lang.pick("Remove access", "Retirer l'accès", "Quitar acceso"),
            Variant::Destructive,
            MembersAction::TakeOff {
                domain: *domain,
                account: *account,
            },
        ),
        Confirm::HandOff(domain, account, who) => (
            lang.pick(
                "Transfer folder?",
                "Transférer le dossier ?",
                "¿Transferir carpeta?",
            ),
            match lang {
                Lang::En => format!("{who} manages it and you lose access."),
                Lang::Fr => format!("{who} le gérera et vous perdrez l'accès."),
                Lang::Es => format!("{who} la administrará y perderás el acceso."),
            },
            lang.pick("Transfer", "Transférer", "Transferir"),
            Variant::Destructive,
            MembersAction::HandOff {
                domain: *domain,
                account: *account,
            },
        ),
        Confirm::DeleteFolder(domain, folder) => (
            lang.pick(
                "Delete restriction?",
                "Supprimer la restriction ?",
                "¿Eliminar restricción?",
            ),
            match lang {
                Lang::En => format!(
                    "Delete the restriction on {folder}? Devices hold its files until you confirm where they go."
                ),
                Lang::Fr => format!(
                    "Supprimer la restriction sur {folder} ? Les appareils gardent ses fichiers en attente jusqu'à confirmation."
                ),
                Lang::Es => format!(
                    "¿Eliminar la restricción en {folder}? Los dispositivos retienen sus archivos hasta que confirmes adónde van."
                ),
            },
            lang.pick(
                "Delete restriction",
                "Supprimer la restriction",
                "Eliminar restricción",
            ),
            Variant::Destructive,
            MembersAction::DeleteFolder(*domain),
        ),
    };
    let modal =
        common::dialog(ui.ctx(), egui::Id::unique("members-confirm")).show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            group(ui, lang.pick("Confirm", "Confirmer", "Confirmar"), |ui| {
                dialog_title(ui, title);
                description(ui, &question);
                let pressed = common::dialog_footer(
                    ui,
                    vec![
                        Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                        Btn::new(button).variant(variant).enabled(idle),
                    ],
                );
                if !was_open {
                    pressed[0].request_focus();
                }
                if pressed[1].clicked() {
                    actions.push(action);
                    view.confirm = None;
                }
                if pressed[0].clicked() {
                    view.confirm = None;
                }
            });
        });
    // Escape closes this question, not the Settings under it.
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if modal.should_close() {
        view.confirm = None;
    }
    if view.confirm.is_some() {
        ui.data_mut(|data| data.insert_temp(confirm_open_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(confirm_open_id));
    }
}

/// The People card: pending approvals, Your name, and the member list.
fn people_card(
    ui: &mut Ui,
    screen: &MembersScreen,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let has_approvals = !screen.requests.is_empty() || screen.approval.is_some();
    if !has_approvals && screen.your_name.is_none() && screen.members.is_empty() {
        return;
    }
    let title = lang.pick("People", "Membres", "Personas");
    crate::settings::card_list_group(ui, title, |ui| {
        let mut need_divider = false;
        if has_approvals {
            egui::Frame::new()
                .inner_margin(margin_xy(SPACE_16, SPACE_12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    approvals(ui, screen, actions, idle, lang);
                });
            need_divider = true;
        }
        if let Some(name) = &screen.your_name {
            if need_divider {
                common::settings_divider(ui);
            }
            your_name_row(ui, name, view, actions, lang);
            need_divider = true;
        }
        for (index, member) in screen.members.iter().enumerate() {
            if need_divider || index > 0 {
                common::settings_divider(ui);
            }
            member_row(ui, member, view, actions, idle, lang);
        }
    });
}

fn your_name_row(
    ui: &mut Ui,
    name: &str,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    lang: Lang,
) {
    if view.known_name.as_deref() != Some(name) {
        view.known_name = Some(name.to_owned());
        view.your_name.clear();
        view.your_name.push_str(name);
        view.sent_name.clear();
        view.sent_name.push_str(name);
    }
    let label = lang.pick("Your name", "Votre nom", "Tu nombre");
    let hint = lang.pick("Add your name", "Ajouter votre nom", "Agrega tu nombre");
    common::settings_row(ui, |ui| {
        common::centered_row(ui, CONTROL_HEIGHT, |ui| {
            field_label(ui, label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let field = ui
                    .add(
                        TextEdit::singleline(&mut view.your_name)
                            .desired_width(220.0)
                            .hint_text(hint)
                            .char_limit(PERSON_NAME_MAX_CHARS),
                    )
                    .accessible_name(label);
                let commit = field.lost_focus()
                    || (field.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                if commit && view.your_name.trim() != view.sent_name {
                    view.sent_name = view.your_name.trim().to_owned();
                    actions.push(MembersAction::SetName(view.your_name.clone()));
                }
            });
        });
    });
}

fn member_row(
    ui: &mut Ui,
    member: &MemberEntry,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let palette = Palette::of(ui.ctx());
    let gap_tight = crate::theme::spacing(ui.ctx()).gap_tight;
    let member_label = member.label_in(lang);
    let (who, detail) = split_member_label(&member_label);
    let current_role = role_label(member.role, lang);
    let has_menu = !member.roles.is_empty() || member.transferable;
    let remove_only = !has_menu && member.removable;
    let remove_label = lang.pick("Remove", "Retirer", "Quitar");
    let make_owner_label = lang.pick("Make owner", "Nommer propriétaire", "Hacer propietario");
    let role_aria = lang.pick("Role", "Rôle", "Rol");

    ui.push_id(member.account.0, |ui| {
        group(ui, &member_label, |ui| {
            common::settings_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let right_width = if has_menu {
                    common::dropdown_width(ui, current_role) + SPACE_8
                } else if remove_only {
                    measure_role_badge(ui, current_role)
                        + Btn::new(remove_label)
                            .variant(Variant::Destructive)
                            .size(Size::Sm)
                            .measure(ui)
                        + SPACE_8 * 2.0
                } else {
                    measure_role_badge(ui, current_role) + SPACE_8
                };
                let text_width = (ui.available_width() - right_width).max(0.0);
                common::row_text(ui, text_width, |ui| {
                    ui.spacing_mut().item_spacing.y = gap_tight;
                    ui.add(
                        egui::Label::new(RichText::new(&who).font(font(
                            ui.ctx(),
                            BODY_SIZE,
                            Weight::Medium,
                        )))
                        .wrap(),
                    );
                    if let Some(detail) = &detail {
                        ui.add(
                            egui::Label::new(
                                RichText::new(detail)
                                    .size(SUPPORTING_SIZE)
                                    .color(palette.muted_foreground),
                            )
                            .wrap(),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if has_menu {
                        let popup_id =
                            ui.make_persistent_id(("member-role-popup", member.account.0));
                        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
                        let trigger = ui
                            .add_enabled_ui(idle, |ui| {
                                common::dropdown_open(ui, current_role, role_aria, open)
                            })
                            .inner;
                        egui::Popup::menu(&trigger)
                            .id(popup_id)
                            .width(210.0)
                            .frame(common::menu_frame(ui.ctx()))
                            .align(egui::RectAlign::BOTTOM_END)
                            .gap(SPACE_4)
                            .show(|ui| {
                                ui.set_width(202.0);
                                ui.spacing_mut().item_spacing.y = SPACE_0;
                                let mut drew_roles = false;
                                if !member.roles.is_empty() {
                                    for role in [Role::Admin, Role::Editor, Role::Viewer] {
                                        let is_current = member.role == role;
                                        if !is_current && !member.roles.contains(&role) {
                                            continue;
                                        }
                                        drew_roles = true;
                                        if common::menu_item(
                                            ui,
                                            None,
                                            role_label(role, lang),
                                            None,
                                            is_current,
                                            idle,
                                        )
                                        .clicked()
                                        {
                                            if !is_current {
                                                actions.push(MembersAction::SetRole {
                                                    account: member.account,
                                                    role,
                                                });
                                            }
                                            ui.close();
                                        }
                                    }
                                }
                                if member.transferable || member.removable {
                                    if drew_roles {
                                        common::menu_separator(ui);
                                    }
                                    if member.transferable
                                        && common::menu_item(
                                            ui,
                                            None,
                                            make_owner_label,
                                            None,
                                            false,
                                            idle,
                                        )
                                        .clicked()
                                    {
                                        view.confirm =
                                            Some(Confirm::Transfer(member.account, who.clone()));
                                        ui.close();
                                    }
                                    if member.removable
                                        && common::destructive_menu_item(ui, remove_label, idle)
                                            .clicked()
                                    {
                                        view.confirm =
                                            Some(Confirm::Remove(member.account, who.clone()));
                                        ui.close();
                                    }
                                }
                            });
                    } else if remove_only {
                        if btn(ui, remove_label, Variant::Destructive, idle) {
                            view.confirm = Some(Confirm::Remove(member.account, who.clone()));
                        }
                        role_badge(ui, current_role);
                    } else {
                        role_badge(ui, current_role);
                    }
                });
            });
        });
    });
}

/// The Invitations card: single role picker + Invite button, followed by open
/// invitations separated by hairline dividers.
fn invitations_card(
    ui: &mut Ui,
    screen: &MembersScreen,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    if screen.invite_roles.is_empty() {
        return;
    }
    let palette = Palette::of(ui.ctx());
    let gap_tight = crate::theme::spacing(ui.ctx()).gap_tight;
    let selected_role = view
        .invite_role
        .filter(|role| screen.invite_roles.contains(role))
        .unwrap_or_else(|| {
            if screen.invite_roles.contains(&Role::Editor) {
                Role::Editor
            } else {
                screen.invite_roles[0]
            }
        });
    view.invite_role = Some(selected_role);

    let title = lang.pick("Invitations", "Invitations", "Invitaciones");
    let role_aria = lang.pick(
        "Invite role",
        "Rôle de l'invitation",
        "Rol de la invitación",
    );
    let invite_label = lang.pick("Invite", "Inviter", "Invitar");
    let expiry_note = lang.pick(
        "Links expire in 7 days.",
        "Les liens expirent dans 7 jours.",
        "Los enlaces caducan en 7 días.",
    );

    crate::settings::card_list_group(ui, title, |ui| {
        common::settings_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            let invite_btn = Btn::new(invite_label)
                .variant(Variant::Default)
                .size(Size::Sm);
            let left_width = (ui.available_width() - invite_btn.measure(ui) - SPACE_8).max(0.0);
            common::row_text(ui, left_width, |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_4;
                let choice = role_label(selected_role, lang);
                let trigger = ui
                    .add_enabled_ui(idle, |ui| common::dropdown_outlined(ui, choice, role_aria))
                    .inner;
                egui::Popup::menu(&trigger)
                    .width(180.0)
                    .frame(common::menu_frame(ui.ctx()))
                    .align(egui::RectAlign::BOTTOM_START)
                    .gap(SPACE_4)
                    .show(|ui| {
                        ui.set_width(172.0);
                        ui.spacing_mut().item_spacing.y = SPACE_0;
                        for role in &screen.invite_roles {
                            let checked = *role == selected_role;
                            if common::menu_item(
                                ui,
                                None,
                                role_label(*role, lang),
                                None,
                                checked,
                                idle,
                            )
                            .clicked()
                            {
                                view.invite_role = Some(*role);
                                ui.close();
                            }
                        }
                    });
                ui.add(
                    egui::Label::new(
                        RichText::new(expiry_note)
                            .size(SUPPORTING_SIZE)
                            .color(palette.muted_foreground),
                    )
                    .wrap(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if invite_btn.enabled(idle).show(ui).clicked() {
                    actions.push(MembersAction::Invite {
                        role: selected_role,
                        your_name: view.your_name.clone(),
                    });
                }
            });
        });

        if !screen.invitations.is_empty() {
            let revoke_label = lang.pick("Revoke", "Révoquer", "Revocar");
            let copy_link_label = lang.pick("Copy link", "Copier le lien", "Copiar enlace");
            for invitation in &screen.invitations {
                common::settings_divider(ui);
                let translated = lang.message(&invitation.label);
                let (headline, detail) = split_first_comma(&translated);
                ui.push_id(invitation.invitation.0, |ui| {
                    group(ui, &translated, |ui| {
                        egui::Frame::new()
                            .inner_margin(margin_xy(SPACE_16, SPACE_12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = SPACE_8;
                                common::centered_row(ui, ROW_HEIGHT, |ui| {
                                    ui.spacing_mut().item_spacing.x = SPACE_8;
                                    let action_width = Btn::new(revoke_label)
                                        .variant(Variant::Destructive)
                                        .size(Size::Sm)
                                        .measure(ui)
                                        + SPACE_8
                                        + if invitation.sent_here {
                                            Btn::new(copy_link_label).size(Size::Sm).measure(ui)
                                                + SPACE_8
                                        } else {
                                            0.0
                                        };
                                    let text_width = (ui.available_width() - action_width).max(0.0);
                                    common::row_text(ui, text_width, |ui| {
                                        ui.spacing_mut().item_spacing.y = gap_tight;
                                        ui.add(
                                            egui::Label::new(RichText::new(&headline).font(font(
                                                ui.ctx(),
                                                BODY_SIZE,
                                                Weight::Medium,
                                            )))
                                            .wrap(),
                                        );
                                        if let Some(detail) = &detail {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(detail)
                                                        .size(SUPPORTING_SIZE)
                                                        .color(palette.muted_foreground),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = SPACE_8;
                                            if btn(ui, revoke_label, Variant::Destructive, idle) {
                                                actions.push(MembersAction::Revoke(
                                                    invitation.invitation,
                                                ));
                                            }
                                            if invitation.sent_here
                                                && btn(ui, copy_link_label, Variant::Outline, idle)
                                            {
                                                actions.push(MembersAction::CopyLink(
                                                    invitation.invitation,
                                                ));
                                            }
                                        },
                                    );
                                });
                                if !invitation.sent_here {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(lang.pick(
                                                "Only the computer that sent it can approve.",
                                                "Seul l'ordinateur qui l'a envoyée peut approuver.",
                                                "Solo el equipo que la envió puede aprobarla.",
                                            ))
                                            .size(SUPPORTING_SIZE)
                                            .color(palette.muted_foreground),
                                        )
                                        .wrap(),
                                    );
                                }
                                if let Some(warning) = &invitation.returning {
                                    alert(ui, warning);
                                }
                            });
                    });
                });
            }
        }
    });
}

/// The invited devices that wait for this computer, and the approval in
/// progress with the code both people compare (§10).
fn approvals(
    ui: &mut Ui,
    screen: &MembersScreen,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    field_label(
        ui,
        lang.pick("New members", "Nouveaux membres", "Nuevos miembros"),
    );
    let Some(approval) = &screen.approval else {
        for (index, request) in screen.requests.iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            group(ui, &lang.message(&request.label), |ui| {
                common::centered_row(ui, ROW_HEIGHT, |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let approve = Btn::new(lang.pick("Approve", "Approuver", "Aprobar"))
                        .variant(Variant::Default)
                        .size(Size::Sm);
                    let text_width =
                        (ui.available_width() - approve.measure(ui) - SPACE_8).max(0.0);
                    common::row_text(ui, text_width, |ui| {
                        ui.add(egui::Label::new(lang.message(&request.label).as_ref()).wrap());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if approve.enabled(idle).show(ui).clicked() {
                            actions.push(MembersAction::Approve(request.commit));
                        }
                    });
                });
                if let Some(warning) = &request.returning {
                    alert(ui, warning);
                }
            });
        }
        return;
    };
    group(
        ui,
        lang.pick(
            "Approving a new member",
            "Approbation d'un nouveau membre",
            "Aprobando a un nuevo miembro",
        ),
        |ui| {
            if let Some(warning) = &approval.returning {
                alert(ui, warning);
            }
            match &approval.code {
                None => {
                    ui.label(lang.pick(
                        "Waiting for their code\u{2026}",
                        "En attente de son code\u{2026}",
                        "Esperando su código\u{2026}",
                    ));
                }
                Some(code) => {
                    ui.label(lang.pick(
                        "Compare this code with theirs:",
                        "Comparez ce code avec le sien :",
                        "Compara este código con el suyo:",
                    ));
                    ui.add(
                        egui::Label::new(RichText::new(code).size(24.0).monospace().strong())
                            .selectable(true),
                    );
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                if approval.code.is_some()
                    && btn(
                        ui,
                        lang.pick(
                            "Codes match",
                            "Les codes correspondent",
                            "Los códigos coinciden",
                        ),
                        Variant::Default,
                        idle,
                    )
                {
                    actions.push(MembersAction::ConfirmApproval);
                }
                if btn(
                    ui,
                    lang.pick("Cancel", "Annuler", "Cancelar"),
                    Variant::Ghost,
                    idle,
                ) {
                    actions.push(MembersAction::CancelApproval);
                }
            });
        },
    );
}

/// The Restricted folders card: moved-in warning, folder rows, and restrict input.
fn restricted_card(
    ui: &mut Ui,
    screen: &MembersScreen,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    if !screen.may_restrict && screen.folders.is_empty() && screen.moved_in.is_none() {
        return;
    }
    let title = lang.pick(
        "Restricted folders",
        "Dossiers restreints",
        "Carpetas restringidas",
    );
    crate::settings::card_list_group(ui, title, |ui| {
        let mut need_divider = false;
        if let Some(warning) = &screen.moved_in {
            egui::Frame::new()
                .inner_margin(margin_xy(SPACE_16, SPACE_12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    alert(ui, warning);
                    if btn(
                        ui,
                        lang.pick("Dismiss", "Ignorer", "Descartar"),
                        Variant::Outline,
                        true,
                    ) {
                        actions.push(MembersAction::DismissMovedIn);
                    }
                });
            need_divider = true;
        }
        for (index, folder) in screen.folders.iter().enumerate() {
            if need_divider || index > 0 {
                common::settings_divider(ui);
            }
            egui::Frame::new()
                .inner_margin(margin_xy(SPACE_16, SPACE_12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    folder_row(ui, folder, view, actions, idle, lang);
                });
            need_divider = true;
        }
        if screen.may_restrict {
            if need_divider {
                common::settings_divider(ui);
            }
            let folder_aria = lang.pick(
                "Folder to restrict",
                "Dossier à restreindre",
                "Carpeta por restringir",
            );
            let filled = !view.new_folder.trim().is_empty();
            common::settings_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let restrict_btn = Btn::new(lang.pick("Restrict", "Restreindre", "Restringir"))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .enabled(idle && filled);
                let field = ui
                    .add(
                        TextEdit::singleline(&mut view.new_folder)
                            .desired_width(restrict_btn.room_before(ui))
                            .hint_text(lang.pick(
                                "Path in the workspace",
                                "Chemin dans l'espace",
                                "Ruta en el espacio",
                            )),
                    )
                    .accessible_name(folder_aria);
                let submit = restrict_btn.show(ui).clicked()
                    || (field.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        && idle
                        && filled);
                if submit {
                    actions.push(MembersAction::Restrict(std::mem::take(
                        &mut view.new_folder,
                    )));
                }
            });
        }
    });
}

fn folder_row(
    ui: &mut Ui,
    folder: &FolderEntry,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let palette = Palette::of(ui.ctx());
    let gap_tight = crate::theme::spacing(ui.ctx()).gap_tight;
    let remove_access_label = lang.pick("Remove access", "Retirer l'accès", "Quitar acceso");
    let transfer_label = lang.pick("Transfer", "Transférer", "Transferir");
    let can_view_label = lang.pick("Can view", "Lecture", "Puede ver");
    let can_edit_label = lang.pick("Can edit", "Modification", "Puede editar");
    let add_member_label = lang.pick("Add member", "Ajouter un membre", "Agregar miembro");
    let cancel_label = lang.pick("Cancel", "Annuler", "Cancelar");
    let delete_restriction_label = lang.pick(
        "Delete restriction",
        "Supprimer la restriction",
        "Eliminar restricción",
    );
    let folder_title = folder.label_in(lang);

    ui.push_id(folder.domain.0, |ui| {
        group(ui, folder_title.as_ref(), |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_8;
            common::centered_row(ui, ROW_HEIGHT, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let delete_btn = Btn::new(delete_restriction_label)
                    .variant(Variant::Destructive)
                    .size(Size::Sm);
                let action_width = if folder.deletable {
                    delete_btn.measure(ui) + SPACE_8
                } else {
                    0.0
                };
                let text_width = (ui.available_width() - action_width).max(0.0);
                common::row_text(ui, text_width, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(folder_title.as_ref()).font(font(
                            ui.ctx(),
                            BODY_SIZE,
                            Weight::Medium,
                        )))
                        .wrap(),
                    );
                });
                if folder.deletable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if delete_btn.enabled(idle).show(ui).clicked() {
                            view.confirm = Some(Confirm::DeleteFolder(
                                folder.domain,
                                folder_title.as_ref().to_owned(),
                            ));
                        }
                    });
                }
            });

            for grant in &folder.grants {
                let grant_label = grant.label_in(lang);
                let (who, level) = split_first_comma(&grant_label);
                common::centered_row(ui, ROW_HEIGHT, |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let action_width = if grant.removable {
                        Btn::new(remove_access_label)
                            .variant(Variant::Destructive)
                            .size(Size::Sm)
                            .measure(ui)
                            + SPACE_8
                    } else {
                        0.0
                    } + if grant.may_hand_off {
                        Btn::new(transfer_label).size(Size::Sm).measure(ui) + SPACE_8
                    } else {
                        0.0
                    };
                    let text_width = (ui.available_width() - action_width).max(0.0);
                    common::row_text(ui, text_width, |ui| {
                        ui.spacing_mut().item_spacing.y = gap_tight;
                        ui.add(egui::Label::new(&who).wrap());
                        if let Some(level) = &level {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(level)
                                        .size(SUPPORTING_SIZE)
                                        .color(palette.muted_foreground),
                                )
                                .wrap(),
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if grant.removable
                            && btn(ui, remove_access_label, Variant::Destructive, idle)
                        {
                            view.confirm =
                                Some(Confirm::TakeOff(folder.domain, grant.account, who.clone()));
                        }
                        if grant.may_hand_off && btn(ui, transfer_label, Variant::Outline, idle) {
                            view.confirm =
                                Some(Confirm::HandOff(folder.domain, grant.account, who));
                        }
                    });
                });
            }

            if !folder.candidates.is_empty() {
                let selected = view
                    .adding_to_folder
                    .get(&folder.domain.0)
                    .copied()
                    .and_then(|account| {
                        folder
                            .candidates
                            .iter()
                            .find(|candidate| candidate.account == account)
                    });
                if let Some(candidate) = selected {
                    let candidate_name = candidate.label_in(lang);
                    if let Some(warning) = &candidate.returning {
                        alert(ui, warning);
                    }
                    common::centered_row(ui, ROW_HEIGHT, |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        let action_width = Btn::new(can_view_label).size(Size::Sm).measure(ui)
                            + Btn::new(can_edit_label)
                                .variant(Variant::Default)
                                .size(Size::Sm)
                                .measure(ui)
                            + Btn::new(cancel_label)
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .measure(ui)
                            + SPACE_8 * 3.0;
                        let text_width = (ui.available_width() - action_width).max(0.0);
                        common::row_text(ui, text_width, |ui| {
                            ui.add(egui::Label::new(candidate_name.as_str()).wrap());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            if btn(ui, cancel_label, Variant::Ghost, true) {
                                view.adding_to_folder.remove(&folder.domain.0);
                            }
                            if btn(ui, can_edit_label, Variant::Default, idle) {
                                actions.push(MembersAction::Grant {
                                    domain: folder.domain,
                                    account: candidate.account,
                                    level: Level::Write,
                                });
                                view.adding_to_folder.remove(&folder.domain.0);
                            }
                            if btn(ui, can_view_label, Variant::Outline, idle) {
                                actions.push(MembersAction::Grant {
                                    domain: folder.domain,
                                    account: candidate.account,
                                    level: Level::Read,
                                });
                                view.adding_to_folder.remove(&folder.domain.0);
                            }
                        });
                    });
                } else {
                    view.adding_to_folder.remove(&folder.domain.0);
                    let trigger = Btn::new(add_member_label)
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .enabled(idle)
                        .show(ui);
                    ui.ctx().accesskit_node_builder(trigger.id, |node| {
                        node.set_has_popup(accesskit::HasPopup::Menu);
                    });
                    egui::Popup::menu(&trigger)
                        .width(240.0)
                        .frame(common::menu_frame(ui.ctx()))
                        .align(egui::RectAlign::BOTTOM_START)
                        .gap(SPACE_4)
                        .show(|ui| {
                            ui.set_width(232.0);
                            ui.spacing_mut().item_spacing.y = SPACE_0;
                            egui::ScrollArea::vertical()
                                .max_height(240.0)
                                .show(ui, |ui| {
                                    for candidate in &folder.candidates {
                                        let name = candidate.label_in(lang);
                                        if common::menu_item(
                                            ui,
                                            None,
                                            name.as_str(),
                                            None,
                                            false,
                                            idle,
                                        )
                                        .clicked()
                                        {
                                            view.adding_to_folder
                                                .insert(folder.domain.0, candidate.account);
                                            ui.close();
                                        }
                                    }
                                });
                        });
                }
            } else {
                view.adding_to_folder.remove(&folder.domain.0);
            }
        });
    });
}

/// Standalone Leave workspace card at the bottom of Sync settings.
/// Hidden for the sole owner of a personal workspace.
fn leave_card(ui: &mut Ui, screen: &MembersScreen, view: &mut MembersView, idle: bool, lang: Lang) {
    let leave_label = lang.pick("Leave workspace", "Quitter l'espace", "Salir del espacio");
    if screen.may_leave {
        if lone_button(ui, leave_label, Variant::Destructive, idle) {
            view.confirm = Some(Confirm::Leave);
        }
    } else if screen.you == Some(Role::Owner) && screen.members.len() > 1 {
        group(ui, leave_label, |ui| {
            common::section_card(ui.ctx())
                .inner_margin(crate::theme::margin(SPACE_16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_4;
                    field_label(ui, leave_label);
                    description(
                        ui,
                        lang.pick(
                            "Make another member the owner first.",
                            "Nommez d'abord un autre membre propriétaire.",
                            "Primero haz propietario a otro miembro.",
                        ),
                    );
                });
        });
        ui.add_space(SPACE_24);
    }
}

/// What the row of a file says that waits before it reaches more people.
fn move_line(lang: Lang, path: &str, people: usize) -> String {
    match (lang, people) {
        (Lang::En, 0) => format!(
            "{path} seems to come from a restricted folder. Moving it may show it to more people."
        ),
        (Lang::Fr, 0) => format!(
            "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, plus de personnes pourraient le voir."
        ),
        (Lang::Es, 0) => format!(
            "{path} parece venir de una carpeta restringida. Si lo mueves, es posible que lo vean más personas."
        ),
        (Lang::En, 1) => format!(
            "{path} seems to come from a restricted folder. Moving it shows it to 1 more person."
        ),
        (Lang::En, n) => format!(
            "{path} seems to come from a restricted folder. Moving it shows it to {n} more people."
        ),
        (Lang::Fr, 1) => format!(
            "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, 1 personne de plus le verra."
        ),
        (Lang::Fr, n) => format!(
            "{path} semble venir d\u{2019}un dossier restreint. Si vous le déplacez, {n} personnes de plus le verront."
        ),
        (Lang::Es, 1) => format!(
            "{path} parece venir de una carpeta restringida. Si lo mueves, lo verá 1 persona más."
        ),
        (Lang::Es, n) => format!(
            "{path} parece venir de una carpeta restringida. Si lo mueves, lo verán {n} personas más."
        ),
    }
}
