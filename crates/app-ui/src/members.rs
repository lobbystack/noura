//! The Members section of Settings (sync-v2.md §8, §11): the workspace's
//! members with their roles and the buttons your role allows, the open
//! invitations with their role and status, Copy link and Revoke, the
//! Invite buttons, and Leave workspace. It draws what `app-core`'s members
//! screen holds and hands each choice to it.

use app_core::App;
use app_core::i18n::Lang;
use app_core::members::{
    FolderEntry, Id, Level, MembersAction, MembersScreen, PERSON_NAME_MAX_CHARS, Role, role_name,
};
use egui::{RichText, Sense, Stroke, TextEdit, Ui, UiBuilder, accesskit, vec2};

use crate::common::{Btn, NodeBounds, Size, Variant, description, dialog_title, field_label};
use crate::theme::{HAIRLINE, Palette, SPACE_8};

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

fn hairline(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HAIRLINE), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(HAIRLINE, palette.border),
    );
}

fn btn(ui: &mut Ui, label: &str, variant: Variant, enabled: bool) -> bool {
    Btn::new(label)
        .variant(variant)
        .size(Size::Sm)
        .enabled(enabled)
        .show(ui)
        .clicked()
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
    /// The folder you're about to restrict.
    new_folder: String,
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

/// The button that gives a member `role`.
fn make_text(role: Role, lang: Lang) -> String {
    let lower = role_label(role, lang).to_lowercase();
    match (role, lang) {
        (Role::Admin, Lang::En) => "Make admin".into(),
        (Role::Admin, Lang::Fr) => "Nommer administrateur".into(),
        (Role::Admin, Lang::Es) => "Hacer administrador".into(),
        (_, Lang::En) => format!("Make {lower}"),
        (_, Lang::Fr) => format!("Nommer {lower}"),
        (_, Lang::Es) => format!("Hacer {lower}"),
    }
}

fn invite_text(role: Role, lang: Lang) -> &'static str {
    match role {
        Role::Admin => lang.pick(
            "Invite admin",
            "Inviter un administrateur",
            "Invitar administrador",
        ),
        Role::Editor => lang.pick("Invite editor", "Inviter un éditeur", "Invitar editor"),
        _ => lang.pick("Invite viewer", "Inviter un lecteur", "Invitar lector"),
    }
}

/// Ask for the members the first time Settings shows the Sync page.
pub(crate) fn refresh_once(app: &mut App, view: &mut MembersView) {
    if !view.refreshed {
        view.refreshed = true;
        app.members_action(MembersAction::Refresh);
    }
}

/// Draws the Members section, for a workspace that syncs.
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
    crate::settings::card_group(ui, title, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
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
    for entry in &screen.moves {
        let label = move_line(lang, &entry.path, entry.people);
        group(ui, &label, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new(lang.pick("Move", "Déplacer", "Mover")).size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                crate::common::row_text(ui, text_width, |ui| {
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
        let label = lang.message(&entry.label);
        group(ui, &label, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new(lang.pick("Confirm", "Confirmer", "Confirmar"))
                    .variant(Variant::Default)
                    .size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                crate::common::row_text(ui, text_width, |ui| {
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

/// Draw the section.
fn draw(
    ui: &mut Ui,
    screen: &MembersScreen,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    lang: Lang,
) {
    ui.spacing_mut().item_spacing.y = SPACE_8;
    if let Some(problem) = &screen.problem {
        alert(ui, problem);
    }
    if let Some(notice) = &screen.notice {
        crate::common::message_label(ui, notice);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(ui, lang.pick("Working…", "Traitement…", "Procesando…"));
        });
    }
    let idle = !screen.busy;
    if let Some(you) = screen.you {
        let role = role_label(you, lang).to_lowercase();
        let line = match lang {
            Lang::En => format!("Your role: {role}"),
            Lang::Fr => format!("Votre rôle : {role}"),
            Lang::Es => format!("Tu rol: {role}"),
        };
        ui.label(line);
    }
    if let Some(name) = &screen.your_name {
        if view.known_name.as_ref() != Some(name) {
            view.known_name = Some(name.clone());
            view.your_name.clone_from(name);
            view.sent_name.clone_from(name);
        }
        let label = lang.pick("Your name", "Votre nom", "Tu nombre");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            ui.label(label);
            let field = ui
                .add(
                    TextEdit::singleline(&mut view.your_name)
                        .desired_width(200.0)
                        .char_limit(PERSON_NAME_MAX_CHARS),
                )
                .accessible_name(label);
            if field.lost_focus() && view.your_name.trim() != view.sent_name {
                view.sent_name = view.your_name.trim().to_owned();
                actions.push(MembersAction::SetName(view.your_name.clone()));
            }
        });
    }
    if let Some(confirm) = view.confirm.clone() {
        let confirm_open_id = egui::Id::unique("members-confirm-open");
        let was_open = ui.data(|data| data.get_temp::<bool>(confirm_open_id).unwrap_or(false));
        let (title, question, button, variant, action) = match &confirm {
            Confirm::Remove(account, who) => (
                lang.pick("Remove member?", "Retirer le membre ?", "¿Quitar miembro?"),
                match lang {
                    Lang::En => format!(
                        "Remove {who}? They stop syncing and Noura changes the key. They keep files they already have."
                    ),
                    Lang::Fr => format!(
                        "Retirer {who} ? La synchronisation s'arrêtera et Noura renouvellera la clé. Les fichiers déjà présents restent sur son appareil."
                    ),
                    Lang::Es => format!(
                        "¿Quitar a {who}? Dejará de sincronizarse y Noura cambiará la clave. Conservará los archivos que ya tiene."
                    ),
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
                    "Your devices stop syncing this workspace. Its files stay on this computer.",
                    "Vos appareils arrêtent de synchroniser cet espace. Ses fichiers restent sur cet ordinateur.",
                    "Tus dispositivos dejarán de sincronizar este espacio. Sus archivos se quedan en este equipo.",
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
                    Lang::En => format!(
                        "Remove {who} from this folder? Noura changes its key, so they can\u{2019}t read new changes. They keep copies they have."
                    ),
                    Lang::Fr => format!(
                        "Retirer {who} de ce dossier ? Noura renouvelle sa clé pour bloquer l'accès aux nouvelles modifications. Les copies existantes restent."
                    ),
                    Lang::Es => format!(
                        "¿Quitar a {who} de esta carpeta? Noura cambia su clave para que no pueda leer cambios nuevos. Conserva las copias que ya tiene."
                    ),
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
                    Lang::En => format!(
                        "Transfer this folder to {who}? They manage it and you lose access. You keep copies you have."
                    ),
                    Lang::Fr => format!(
                        "Transférer ce dossier à {who} ? Cette personne le gérera et vous perdrez l'accès. Vous gardez vos copies."
                    ),
                    Lang::Es => format!(
                        "¿Transferir esta carpeta a {who}? La administrará y perderás el acceso. Conservas las copias que ya tienes."
                    ),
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
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("members-confirm")).show(
            ui.ctx(),
            |ui| {
                ui.set_width(380.0);
                group(ui, lang.pick("Confirm", "Confirmer", "Confirmar"), |ui| {
                    dialog_title(ui, title);
                    description(ui, &question);
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            crate::common::Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            crate::common::Btn::new(button)
                                .variant(variant)
                                .enabled(idle),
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
            },
        );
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
    } else {
        ui.data_mut(|data| data.remove::<bool>(egui::Id::unique("members-confirm-open")));
    }
    approvals(ui, screen, actions, idle, lang);
    ui.add_space(SPACE_8);
    ui.label(RichText::new(lang.pick("Members", "Membres", "Miembros")).strong());
    let make_owner_label = lang.pick("Make owner", "Nommer propriétaire", "Hacer propietario");
    let remove_label = lang.pick("Remove", "Retirer", "Quitar");
    for (index, member) in screen.members.iter().enumerate() {
        if index > 0 {
            hairline(ui);
        }
        group(ui, &lang.message(&member.label), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let who = lang
                    .message(&member.label)
                    .split(',')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let mut buttons = Vec::new();
                for role in &member.roles {
                    buttons.push((
                        make_text(*role, lang),
                        Variant::Outline,
                        MembersAction::SetRole {
                            account: member.account,
                            role: *role,
                        },
                    ));
                }
                let action_width: f32 = buttons
                    .iter()
                    .map(|(text, variant, _)| {
                        Btn::new(text).variant(*variant).size(Size::Sm).measure(ui) + SPACE_8
                    })
                    .sum::<f32>()
                    + if member.transferable {
                        Btn::new(make_owner_label).size(Size::Sm).measure(ui) + SPACE_8
                    } else {
                        0.0
                    }
                    + if member.removable {
                        Btn::new(remove_label)
                            .variant(Variant::Destructive)
                            .size(Size::Sm)
                            .measure(ui)
                            + SPACE_8
                    } else {
                        0.0
                    };
                let text_width = (ui.available_width() - action_width).max(0.0);
                crate::common::row_text(ui, text_width, |ui| {
                    ui.add(egui::Label::new(lang.message(&member.label).as_ref()).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if member.removable && btn(ui, remove_label, Variant::Destructive, idle) {
                        view.confirm = Some(Confirm::Remove(member.account, who.clone()));
                    }
                    if member.transferable && btn(ui, make_owner_label, Variant::Outline, idle) {
                        view.confirm = Some(Confirm::Transfer(member.account, who));
                    }
                    for (text, variant, action) in buttons.into_iter().rev() {
                        if btn(ui, &text, variant, idle) {
                            actions.push(action);
                        }
                    }
                });
            });
        });
    }
    if !screen.invite_roles.is_empty() {
        ui.add_space(SPACE_8);
        ui.label(RichText::new(lang.pick("Invitations", "Invitations", "Invitaciones")).strong());
        description(
            ui,
            lang.pick(
                "Links expire in 7 days. Send them over a channel you trust.",
                "Les liens expirent dans 7 jours. Envoyez-les par un canal sûr.",
                "Los enlaces caducan en 7 días. Envíalos por un canal seguro.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            for role in &screen.invite_roles {
                if btn(ui, invite_text(*role, lang), Variant::Outline, idle) {
                    actions.push(MembersAction::Invite {
                        role: *role,
                        your_name: view.your_name.clone(),
                    });
                }
            }
        });
        if screen.invitations.is_empty() {
            description(
                ui,
                lang.pick(
                    "No open invitations.",
                    "Aucune invitation en attente.",
                    "No hay invitaciones pendientes.",
                ),
            );
        } else {
            let revoke_label = lang.pick("Revoke", "Révoquer", "Revocar");
            let copy_link_label = lang.pick("Copy link", "Copier le lien", "Copiar enlace");
            for (index, invitation) in screen.invitations.iter().enumerate() {
                if index > 0 {
                    hairline(ui);
                }
                group(ui, &lang.message(&invitation.label), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        let action_width = Btn::new(revoke_label)
                            .variant(Variant::Destructive)
                            .size(Size::Sm)
                            .measure(ui)
                            + SPACE_8
                            + if invitation.sent_here {
                                Btn::new(copy_link_label).size(Size::Sm).measure(ui) + SPACE_8
                            } else {
                                0.0
                            };
                        let text_width = (ui.available_width() - action_width).max(0.0);
                        crate::common::row_text(ui, text_width, |ui| {
                            ui.add(
                                egui::Label::new(lang.message(&invitation.label).as_ref()).wrap(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            if btn(ui, revoke_label, Variant::Destructive, idle) {
                                actions.push(MembersAction::Revoke(invitation.invitation));
                            }
                            if invitation.sent_here
                                && btn(ui, copy_link_label, Variant::Outline, idle)
                            {
                                actions.push(MembersAction::CopyLink(invitation.invitation));
                            }
                        });
                    });
                    if !invitation.sent_here {
                        description(
                            ui,
                            lang.pick(
                                "Only the computer that sent it can approve.",
                                "Seul l'ordinateur qui l'a envoyée peut approuver.",
                                "Solo el equipo que la envió puede aprobarla.",
                            ),
                        );
                    }
                    if let Some(warning) = &invitation.returning {
                        alert(ui, warning);
                    }
                });
            }
        }
    }
    restricted(ui, screen, view, actions, idle, lang);
    let leave_label = lang.pick("Leave workspace", "Quitter l'espace", "Salir del espacio");
    if screen.may_leave {
        ui.add_space(SPACE_8);
        if btn(ui, leave_label, Variant::Destructive, idle) {
            view.confirm = Some(Confirm::Leave);
        }
    } else if screen.you == Some(Role::Owner) {
        ui.add_space(SPACE_8);
        field_label(ui, leave_label);
        description(
            ui,
            lang.pick(
                "Make another member the owner first.",
                "Nommez d'abord un autre membre propriétaire.",
                "Primero haz propietario a otro miembro.",
            ),
        );
    }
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
    if screen.requests.is_empty() && screen.approval.is_none() {
        return;
    }
    ui.add_space(SPACE_8);
    ui.label(
        RichText::new(lang.pick("New members", "Nouveaux membres", "Nuevos miembros")).strong(),
    );
    let Some(approval) = &screen.approval else {
        description(
            ui,
            lang.pick(
                "Check with the person you invited before you approve.",
                "Vérifiez auprès de la personne invitée avant d'approuver.",
                "Confirma con la persona que invitaste antes de aprobar.",
            ),
        );
        for (index, request) in screen.requests.iter().enumerate() {
            if index > 0 {
                hairline(ui);
            }
            group(ui, &lang.message(&request.label), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let approve = Btn::new(lang.pick("Approve", "Approuver", "Aprobar"))
                        .variant(Variant::Default)
                        .size(Size::Sm);
                    let text_width =
                        (ui.available_width() - approve.measure(ui) - SPACE_8).max(0.0);
                    crate::common::row_text(ui, text_width, |ui| {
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
                        "Compare this code with theirs over a channel you trust:",
                        "Comparez ce code avec le sien par un canal sûr :",
                        "Compara este código con el suyo por un canal seguro:",
                    ));
                    ui.add(
                        egui::Label::new(RichText::new(code).size(24.0).monospace().strong())
                            .selectable(true),
                    );
                    if btn(
                        ui,
                        lang.pick(
                            "Codes match",
                            "Les codes correspondent",
                            "Los códigos coinciden",
                        ),
                        Variant::Default,
                        idle,
                    ) {
                        actions.push(MembersAction::ConfirmApproval);
                    }
                }
            }
            if btn(
                ui,
                lang.pick("Cancel", "Annuler", "Cancelar"),
                Variant::Ghost,
                idle,
            ) {
                actions.push(MembersAction::CancelApproval);
            }
        },
    );
}

fn restricted(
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
    ui.add_space(SPACE_8);
    ui.label(
        RichText::new(lang.pick(
            "Restricted folders",
            "Dossiers restreints",
            "Carpetas restringidas",
        ))
        .strong(),
    );
    if let Some(warning) = &screen.moved_in {
        alert(ui, warning);
        if btn(
            ui,
            lang.pick("Dismiss", "Ignorer", "Descartar"),
            Variant::Outline,
            true,
        ) {
            actions.push(MembersAction::DismissMovedIn);
        }
    }
    for (index, folder) in screen.folders.iter().enumerate() {
        if index > 0 {
            hairline(ui);
        }
        folder_row(ui, folder, view, actions, idle, lang);
    }
    if screen.may_restrict {
        let folder_label = lang.pick(
            "Folder to restrict",
            "Dossier à restreindre",
            "Carpeta por restringir",
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            ui.label(folder_label);
            ui.add(
                TextEdit::singleline(&mut view.new_folder)
                    .desired_width(200.0)
                    .hint_text(lang.pick(
                        "Path in the workspace",
                        "Chemin dans l'espace",
                        "Ruta en el espacio",
                    )),
            )
            .accessible_name(folder_label);
            let filled = !view.new_folder.trim().is_empty();
            if btn(
                ui,
                lang.pick("Restrict", "Restreindre", "Restringir"),
                Variant::Outline,
                idle && filled,
            ) {
                actions.push(MembersAction::Restrict(std::mem::take(
                    &mut view.new_folder,
                )));
            }
        });
    }
}

fn folder_row(
    ui: &mut Ui,
    folder: &FolderEntry,
    view: &mut MembersView,
    actions: &mut Vec<MembersAction>,
    idle: bool,
    lang: Lang,
) {
    let remove_access_label = lang.pick("Remove access", "Retirer l'accès", "Quitar acceso");
    let transfer_label = lang.pick("Transfer", "Transférer", "Transferir");
    let can_view_label = lang.pick("Can view", "Lecture", "Puede ver");
    let can_edit_label = lang.pick("Can edit", "Modification", "Puede editar");
    let delete_restriction_label = lang.pick(
        "Delete restriction",
        "Supprimer la restriction",
        "Eliminar restricción",
    );
    group(ui, &lang.message(&folder.label), |ui| {
        ui.label(lang.message(&folder.label).as_ref());
        for grant in &folder.grants {
            let who = lang
                .message(&grant.label)
                .split(',')
                .next()
                .unwrap_or_default()
                .to_owned();
            ui.horizontal(|ui| {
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
                crate::common::row_text(ui, text_width, |ui| {
                    ui.add(egui::Label::new(lang.message(&grant.label).as_ref()).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if grant.may_hand_off && btn(ui, transfer_label, Variant::Outline, idle) {
                        view.confirm =
                            Some(Confirm::HandOff(folder.domain, grant.account, who.clone()));
                    }
                    if grant.removable && btn(ui, remove_access_label, Variant::Destructive, idle) {
                        view.confirm = Some(Confirm::TakeOff(folder.domain, grant.account, who));
                    }
                });
            });
        }
        for candidate in &folder.candidates {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let action_width = Btn::new(can_view_label).size(Size::Sm).measure(ui)
                    + Btn::new(can_edit_label).size(Size::Sm).measure(ui)
                    + SPACE_8 * 2.0;
                let text_width = (ui.available_width() - action_width).max(0.0);
                crate::common::row_text(ui, text_width, |ui| {
                    ui.add(egui::Label::new(lang.message(&candidate.label).as_ref()).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    for (text, level) in [
                        (can_edit_label, Level::Write),
                        (can_view_label, Level::Read),
                    ] {
                        if btn(ui, text, Variant::Outline, idle) {
                            actions.push(MembersAction::Grant {
                                domain: folder.domain,
                                account: candidate.account,
                                level,
                            });
                        }
                    }
                });
            });
            if let Some(warning) = &candidate.returning {
                alert(ui, warning);
            }
        }
        if folder.deletable && btn(ui, delete_restriction_label, Variant::Destructive, idle) {
            view.confirm = Some(Confirm::DeleteFolder(
                folder.domain,
                lang.message(&folder.label).into_owned(),
            ));
        }
    });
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
