//! The Sync account section of Settings: signing in or creating an account
//! through your browser, another server's address, approving a new device,
//! your devices, removing one, the recovery kit and signing out
//! (docs/workspace-format/sync-v2.md §7, §10, §12). It draws what
//! `app-core`'s account screen holds and hands each choice to it.

use std::path::{Path, PathBuf};

use app_core::App;
use app_core::account::live::DEFAULT_SERVER;
use app_core::account::{
    AccountAction, AccountPhase, AccountScreen, InvitationStage, InvitationView, RecoveryView,
    SESSION_ENDED, SIGN_IN_AGAIN, SignedInView,
};
use app_core::i18n::Lang;
use app_core::sync::recovery::KIT_WARNING;
use egui::{RichText, TextEdit, Ui, UiBuilder, accesskit::Role};

use crate::common::{self, Btn, NodeBounds, Size, Variant, description, primary_button};
use crate::dialogs::{Dialogs, Purpose};
use crate::icons;
use crate::theme::{
    BODY_SIZE, LARGE_TITLE_SIZE, Palette, ROW_HEIGHT, SPACE_8, SPACE_12, SPACE_16, SPACE_24, margin,
};

/// What the section remembers between frames.
#[derive(Default)]
pub(crate) struct AccountView {
    /// The address being typed, once you start typing.
    server: Option<String>,
    /// Whether the server address shows; until you press Use another
    /// server, only for a server that isn't Noura's.
    other_server: Option<bool>,
    /// Whether recovering with a kit shows.
    recovery: bool,
    /// The recovery kit file you chose and its secret being typed.
    kit: Option<PathBuf>,
    kit_secret: String,
    /// The invitation link being pasted.
    invitation_link: String,
    /// When the sign-in link was copied, for brief button feedback.
    sign_in_link_copied_at: Option<f64>,
    /// Draft text while the inline rename editor on `this_device` is open.
    renaming_device: Option<String>,
    /// Focus the inline rename field on its first frame.
    focus_rename: bool,
}

impl AccountView {
    /// Recover with the kit in `file`, once its secret is typed.
    pub(crate) fn choose_kit(&mut self, file: PathBuf) {
        self.kit = Some(file);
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

fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_group(ui, title, add);
}

fn list_group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_list_group(ui, title, add);
}

fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// A code both screens show, large enough to compare at a glance.
fn code(ui: &mut Ui, code: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(code)
                .size(LARGE_TITLE_SIZE)
                .monospace()
                .strong(),
        )
        .selectable(true),
    );
}

/// A new file name for the kit in `folder`.
fn kit_file(folder: &Path) -> PathBuf {
    let first = folder.join("Noura recovery kit.noura-kit");
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| folder.join(format!("Noura recovery kit {n}.noura-kit")))
        .find(|path| !path.exists())
        .expect("a free name")
}

/// Save the recovery kit in `folder`, under a new name.
pub(crate) fn export_kit(app: &mut App, folder: &Path) {
    app.account_action(AccountAction::ExportKit(kit_file(folder)));
}

/// Draws the Sync account section.
pub(crate) fn section(ui: &mut Ui, app: &mut App, view: &mut AccountView, dialogs: &mut Dialogs) {
    let lang = app.lang();
    let screen = app.account();
    if !matches!(screen.phase, AccountPhase::SigningIn { .. }) {
        view.sign_in_link_copied_at = None;
    }
    if !matches!(screen.phase, AccountPhase::SignedIn(_)) {
        view.renaming_device = None;
        view.focus_rename = false;
    }
    let mut actions = Vec::new();
    let mut open_url: Option<String> = None;
    if let Some(problem) = &screen.problem
        && problem != SIGN_IN_AGAIN
    {
        alert(ui, problem);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(ui, lang.pick("Working…", "Traitement…", "Procesando…"));
        });
    }
    if let Some(invitation) = &screen.invitation {
        invitation_group(ui, &screen, invitation, &mut actions, dialogs, lang);
    }
    match &screen.phase {
        AccountPhase::SignedOut => signed_out(ui, &screen, view, &mut actions, lang),
        AccountPhase::SigningIn {
            user_code,
            verification_uri,
        } => {
            group(
                ui,
                lang.pick("Signing in", "Connexion", "Iniciando sesión"),
                |ui| {
                    ui.label(lang.pick(
                        "Sign in in your browser and enter this code:",
                        "Connectez-vous dans votre navigateur et saisissez ce code :",
                        "Inicia sesión en tu navegador e ingresa este código:",
                    ));
                    code(ui, user_code);
                    if !verification_uri.is_empty() {
                        let palette = Palette::of(ui.ctx());
                        ui.add(
                            egui::Label::new(
                                RichText::new(verification_uri)
                                    .size(BODY_SIZE)
                                    .color(palette.muted_foreground),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if !verification_uri.is_empty() {
                            if btn(
                                ui,
                                lang.pick(
                                    "Open browser",
                                    "Ouvrir le navigateur",
                                    "Abrir navegador",
                                ),
                                Variant::Default,
                                true,
                            ) {
                                open_url = Some(verification_uri.clone());
                            }
                            let now = ui.ctx().input(|input| input.time);
                            let remaining = view
                                .sign_in_link_copied_at
                                .map(|copied_at| 2.0 - (now - copied_at))
                                .filter(|left| *left > 0.0);
                            if let Some(left) = remaining {
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_secs_f64(
                                        left,
                                    ));
                            } else {
                                view.sign_in_link_copied_at = None;
                            }
                            let copy_label = if remaining.is_some() {
                                lang.pick("Copied", "Copié", "Copiado")
                            } else {
                                lang.pick("Copy link", "Copier le lien", "Copiar enlace")
                            };
                            if btn(ui, copy_label, Variant::Outline, true) {
                                ui.ctx().copy_text(verification_uri.clone());
                                view.sign_in_link_copied_at = Some(now);
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_secs(2));
                            }
                        }
                        if btn(
                            ui,
                            lang.pick("Cancel", "Annuler", "Cancelar"),
                            Variant::Ghost,
                            true,
                        ) {
                            actions.push(AccountAction::CancelSignIn);
                        }
                    });
                },
            );
        }
        AccountPhase::WaitingForApproval {
            code: shown,
            confirmed,
            ..
        } => {
            group(
                ui,
                lang.pick(
                    "Approve this computer",
                    "Approuver cet ordinateur",
                    "Aprobar este equipo",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "Approve this computer from another device, in Settings > Account.",
                        "Approuvez cet ordinateur depuis un autre appareil, dans Réglages > Compte.",
                        "Aprueba este equipo desde otro dispositivo, en Ajustes > Cuenta.",
                    ));
                    match shown {
                        None => {
                            description(
                                ui,
                                lang.pick(
                                    "Waiting for your other device.",
                                    "En attente de votre autre appareil.",
                                    "Esperando a tu otro dispositivo.",
                                ),
                            );
                        }
                        Some(shown) => {
                            ui.label(lang.pick(
                                "Compare with the code on your other device:",
                                "Comparez avec le code sur votre autre appareil :",
                                "Compara con el código de tu otro dispositivo:",
                            ));
                            code(ui, shown);
                            if *confirmed {
                                description(
                                    ui,
                                    lang.pick(
                                        "Waiting for your other device to finish.",
                                        "En attente de la fin sur votre autre appareil.",
                                        "Esperando a que termine tu otro dispositivo.",
                                    ),
                                );
                            } else if btn(
                                ui,
                                lang.pick(
                                    "Codes match",
                                    "Les codes correspondent",
                                    "Los códigos coinciden",
                                ),
                                Variant::Default,
                                true,
                            ) {
                                actions.push(AccountAction::ConfirmCode);
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if btn(
                            ui,
                            lang.pick("Cancel", "Annuler", "Cancelar"),
                            Variant::Outline,
                            true,
                        ) {
                            actions.push(AccountAction::CancelSignIn);
                        }
                    });
                    ui.separator();
                    description(
                        ui,
                        lang.pick(
                            "Lost every device and your recovery kit?",
                            "Vous avez perdu tous vos appareils et votre trousse de récupération ?",
                            "¿Perdiste todos tus dispositivos y tu kit de recuperación?",
                        ),
                    );
                    if btn(
                        ui,
                        lang.pick(
                            "Reset devices",
                            "Réinitialiser les appareils",
                            "Restablecer dispositivos",
                        ),
                        Variant::Destructive,
                        true,
                    ) {
                        actions.push(AccountAction::StartReset);
                    }
                },
            );
        }
        AccountPhase::ResetCode => {
            group(
                ui,
                lang.pick(
                    "Reset your devices",
                    "Réinitialiser vos appareils",
                    "Restablecer tus dispositivos",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "Enter the code we emailed you. It expires in 10 minutes.",
                        "Saisissez le code reçu par courriel. Il expire dans 10 minutes.",
                        "Ingresa el código que te enviamos por correo. Caduca en 10 minutos.",
                    ));
                    let id = ui.make_persistent_id("reset-code");
                    let mut typed: String =
                        ui.data_mut(|data| data.get_temp(id).unwrap_or_default());
                    let hint = lang.pick(
                        "Reset code",
                        "Code de réinitialisation",
                        "Código de restablecimiento",
                    );
                    ui.add(TextEdit::singleline(&mut typed).hint_text(hint))
                        .accessible_name(hint);
                    ui.data_mut(|data| data.insert_temp(id, typed.clone()));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        let ready = !typed.trim().is_empty();
                        if btn(
                            ui,
                            lang.pick(
                                "Reset devices",
                                "Réinitialiser les appareils",
                                "Restablecer dispositivos",
                            ),
                            Variant::Destructive,
                            ready,
                        ) {
                            actions.push(AccountAction::ConfirmReset(typed.clone()));
                        }
                        if btn(
                            ui,
                            lang.pick("Cancel", "Annuler", "Cancelar"),
                            Variant::Ghost,
                            true,
                        ) {
                            actions.push(AccountAction::CancelSignIn);
                        }
                    });
                },
            );
        }
        AccountPhase::KitLost => {
            group(
                ui,
                lang.pick(
                    "This kit can\u{2019}t recover your account",
                    "Cette trousse ne peut pas récupérer votre compte",
                    "Este kit no puede recuperar tu cuenta",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "The server backup doesn\u{2019}t include your kit\u{2019}s devices. Reset your devices to continue.",
                        "La sauvegarde du serveur n'inclut pas les appareils de votre trousse. Réinitialisez vos appareils pour continuer.",
                        "La copia del servidor no incluye los dispositivos de tu kit. Restablece tus dispositivos para continuar.",
                    ));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if btn(
                            ui,
                            lang.pick(
                                "Reset devices",
                                "Réinitialiser les appareils",
                                "Restablecer dispositivos",
                            ),
                            Variant::Default,
                            !screen.busy,
                        ) {
                            actions.push(AccountAction::StartReset);
                        }
                        if btn(
                            ui,
                            lang.pick("Cancel", "Annuler", "Cancelar"),
                            Variant::Ghost,
                            true,
                        ) {
                            actions.push(AccountAction::CancelSignIn);
                        }
                    });
                },
            );
        }
        AccountPhase::ChainStopped => {
            group(
                ui,
                lang.pick(
                    "Sync stopped for your account",
                    "Synchronisation arrêtée pour votre compte",
                    "Sincronización detenida para tu cuenta",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "The server\u{2019}s device list doesn\u{2019}t match this computer. Reset your devices to continue.",
                        "La liste d'appareils du serveur ne correspond pas à cet ordinateur. Réinitialisez vos appareils pour continuer.",
                        "La lista de dispositivos del servidor no coincide con este equipo. Restablece tus dispositivos para continuar.",
                    ));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if btn(
                            ui,
                            lang.pick(
                                "Reset devices",
                                "Réinitialiser les appareils",
                                "Restablecer dispositivos",
                            ),
                            Variant::Default,
                            !screen.busy,
                        ) {
                            actions.push(AccountAction::StartReset);
                        }
                        if btn(
                            ui,
                            lang.pick("Try again", "Réessayer", "Reintentar"),
                            Variant::Outline,
                            !screen.busy,
                        ) {
                            actions.push(AccountAction::Retry);
                        }
                    });
                },
            );
        }
        AccountPhase::Recovering(review) => recovering(ui, review, &mut actions, lang),
        AccountPhase::SignedIn(signed_in) => {
            workspaces_group(ui, &screen, signed_in, &mut actions, dialogs, lang);
            signed_in_section(ui, &screen, signed_in, view, &mut actions, dialogs, lang);
        }
        AccountPhase::Retired { .. } => {
            group(
                ui,
                lang.pick(
                    "Your account\u{2019}s devices were reset",
                    "Les appareils de votre compte ont été réinitialisés",
                    "Los dispositivos de tu cuenta se restablecieron",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "Someone with access to your email started a new device list, so this computer stopped syncing.",
                        "Une personne ayant accès à votre courriel a créé une nouvelle liste d'appareils ; cet ordinateur a arrêté de se synchroniser.",
                        "Alguien con acceso a tu correo creó una nueva lista de dispositivos, así que este equipo dejó de sincronizarse.",
                    ));
                    description(
                        ui,
                        lang.pick(
                            "If that was you, sign in as a new device. If not, secure your email first.",
                            "Si c'était vous, connectez-vous comme nouvel appareil. Sinon, sécurisez d'abord votre courriel.",
                            "Si fuiste tú, inicia sesión como dispositivo nuevo. Si no, protege primero tu correo.",
                        ),
                    );
                    if btn(
                        ui,
                        lang.pick(
                            "Sign in as a new device",
                            "Se connecter comme nouvel appareil",
                            "Iniciar sesión como dispositivo nuevo",
                        ),
                        Variant::Default,
                        !screen.busy,
                    ) {
                        actions.push(AccountAction::SignIn);
                    }
                },
            );
        }
        AccountPhase::Removed { .. } => {
            group(
                ui,
                lang.pick(
                    "This computer was removed",
                    "Cet ordinateur a été retiré",
                    "Se quitó este equipo",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "Another of your devices removed this computer. It stopped syncing.",
                        "Un autre de vos appareils a retiré cet ordinateur. Il a arrêté de se synchroniser.",
                        "Otro de tus dispositivos quitó este equipo. Dejó de sincronizarse.",
                    ));
                    description(
                        ui,
                        lang.pick(
                            "To sync again, sign in as a new device and approve it from another one.",
                            "Pour synchroniser à nouveau, connectez-vous comme nouvel appareil et approuvez-le depuis un autre.",
                            "Para sincronizar de nuevo, inicia sesión como dispositivo nuevo y apruébalo desde otro.",
                        ),
                    );
                    if btn(
                        ui,
                        lang.pick(
                            "Sign in as a new device",
                            "Se connecter comme nouvel appareil",
                            "Iniciar sesión como dispositivo nuevo",
                        ),
                        Variant::Default,
                        !screen.busy,
                    ) {
                        actions.push(AccountAction::SignIn);
                    }
                },
            );
        }
    }
    if screen.invitation.is_none()
        && matches!(
            screen.phase,
            AccountPhase::SignedOut | AccountPhase::SignedIn(_)
        )
    {
        paste_invitation(ui, &screen, view, &mut actions, lang);
    }
    if screen.phase == AccountPhase::SignedOut {
        recover_with_kit(ui, &screen, view, &mut actions, dialogs, lang);
    }
    if let Some(url) = open_url {
        app.open_link(&url);
    }
    for action in actions {
        app.account_action(action);
    }
}

/// Draws the account's workspaces, each with the button that asks for the
/// folder to download it into.
fn workspaces_group(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &SignedInView,
    actions: &mut Vec<AccountAction>,
    dialogs: &mut Dialogs,
    lang: Lang,
) {
    if view.workspaces.is_empty() {
        return;
    }
    list_group(
        ui,
        lang.pick("Your workspaces", "Vos espaces", "Tus espacios"),
        |ui| {
            for (index, row) in view.workspaces.iter().enumerate() {
                if index > 0 {
                    common::settings_divider(ui);
                }
                common::settings_row(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let name = row.name_in(lang);
                    common::field_label(ui, name.as_ref());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if view.downloading == Some(row.workspace) {
                            if btn(
                                ui,
                                lang.pick("Cancel", "Annuler", "Cancelar"),
                                Variant::Ghost,
                                true,
                            ) {
                                actions.push(AccountAction::CancelDownload);
                            }
                            description(
                                ui,
                                lang.pick(
                                    "Downloading\u{2026}",
                                    "Téléchargement\u{2026}",
                                    "Descargando\u{2026}",
                                ),
                            );
                        } else if let Some(folder) = &row.folder {
                            let path = folder.display();
                            let line = match lang {
                                Lang::En => format!("In {path}"),
                                Lang::Fr => format!("Dans {path}"),
                                Lang::Es => format!("En {path}"),
                            };
                            description(ui, &line);
                        } else {
                            let dl = match lang {
                                Lang::En => format!("Download {name}"),
                                Lang::Fr => format!("Télécharger {name}"),
                                Lang::Es => format!("Descargar {name}"),
                            };
                            if btn(
                                ui,
                                &dl,
                                Variant::Outline,
                                !screen.busy && view.downloading.is_none(),
                            ) {
                                let title = lang.pick(
                                    "Choose an empty folder",
                                    "Choisir un dossier vide",
                                    "Elige una carpeta vacía",
                                );
                                let purpose = Purpose::DownloadWorkspace(row.workspace);
                                dialogs.ask(ui.ctx(), purpose, title);
                            }
                        }
                    });
                });
            }
        },
    );
}

fn paste_invitation(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
    lang: Lang,
) {
    group(
        ui,
        lang.pick(
            "Join a workspace",
            "Rejoindre un espace",
            "Unirse a un espacio",
        ),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let filled = !view.invitation_link.trim().is_empty();
                let button = Btn::new(lang.pick("Open link", "Ouvrir le lien", "Abrir enlace"))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .enabled(!screen.busy && filled);
                ui.add(
                    TextEdit::singleline(&mut view.invitation_link)
                        .hint_text("https://sync.noura.app/invite/...")
                        .desired_width(button.room_before(ui)),
                )
                .accessible_name(lang.pick(
                    "Invitation link",
                    "Lien d'invitation",
                    "Enlace de invitación",
                ));
                if button.show(ui).clicked() {
                    actions.push(AccountAction::OpenInvitation(std::mem::take(
                        &mut view.invitation_link,
                    )));
                }
            });
        },
    );
}

/// "a viewer" or "an editor".
fn with_article(role: &str) -> String {
    let article = if role.starts_with(['a', 'e']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {role}")
}

/// Draws the invitation you opened, and asks for the folder of the
/// workspace you joined.
fn invitation_group(
    ui: &mut Ui,
    screen: &AccountScreen,
    invitation: &InvitationView,
    actions: &mut Vec<AccountAction>,
    dialogs: &mut Dialogs,
    lang: Lang,
) {
    let inviter = &invitation.inviter;
    group(
        ui,
        lang.pick("Invitation", "Invitation", "Invitación"),
        |ui| {
            let line = match lang {
                Lang::En => format!(
                    "{inviter} invited you to {} as {}.",
                    invitation.workspace,
                    with_article(&invitation.role)
                ),
                Lang::Fr => format!(
                    "{inviter} vous a invité à {} en tant que {}.",
                    invitation.workspace,
                    lang.message(&invitation.role)
                ),
                Lang::Es => format!(
                    "{inviter} te invitó a {} como {}.",
                    invitation.workspace,
                    lang.message(&invitation.role)
                ),
            };
            ui.label(line);
            match &invitation.stage {
                InvitationStage::Opened => {
                    let signed_in = matches!(screen.phase, AccountPhase::SignedIn(_));
                    let accept = if signed_in {
                        lang.pick("Accept", "Accepter", "Aceptar")
                    } else {
                        lang.pick(
                            "Sign in and accept",
                            "Se connecter et accepter",
                            "Iniciar sesión y aceptar",
                        )
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        if btn(ui, accept, Variant::Default, !screen.busy) {
                            actions.push(AccountAction::AcceptInvitation);
                        }
                        if btn(
                            ui,
                            lang.pick("Dismiss", "Ignorer", "Descartar"),
                            Variant::Ghost,
                            true,
                        ) {
                            actions.push(AccountAction::CancelInvitation);
                        }
                    });
                }
                InvitationStage::Waiting {
                    code: shown,
                    confirmed,
                    ..
                } => {
                    match shown {
                        None => {
                            let wait = match lang {
                                Lang::En => {
                                    format!("Waiting for {inviter} to approve this computer.")
                                }
                                Lang::Fr => {
                                    format!("En attente que {inviter} approuve cet ordinateur.")
                                }
                                Lang::Es => {
                                    format!("Esperando a que {inviter} apruebe este equipo.")
                                }
                            };
                            description(ui, &wait);
                        }
                        Some(shown) => {
                            let compare = match lang {
                                Lang::En => format!("Compare this code with {inviter}:"),
                                Lang::Fr => {
                                    format!("Comparez ce code avec {inviter} :")
                                }
                                Lang::Es => format!("Compara este código con {inviter}:"),
                            };
                            ui.label(compare);
                            code(ui, shown);
                            if *confirmed {
                                let wait = match lang {
                                    Lang::En => {
                                        format!(
                                            "Waiting for {inviter}\u{2019}s computer to finish."
                                        )
                                    }
                                    Lang::Fr => format!(
                                        "En attente de la fin sur l'ordinateur de {inviter}."
                                    ),
                                    Lang::Es => {
                                        format!("Esperando a que termine el equipo de {inviter}.")
                                    }
                                };
                                description(ui, &wait);
                            } else if btn(
                                ui,
                                lang.pick(
                                    "Codes match",
                                    "Les codes correspondent",
                                    "Los códigos coinciden",
                                ),
                                Variant::Default,
                                true,
                            ) {
                                actions.push(AccountAction::ConfirmInvitationCode);
                            }
                        }
                    }
                    if btn(
                        ui,
                        lang.pick("Cancel", "Annuler", "Cancelar"),
                        Variant::Ghost,
                        true,
                    ) {
                        actions.push(AccountAction::CancelInvitation);
                    }
                }
                InvitationStage::Joined { downloading } => {
                    if *downloading {
                        description(
                            ui,
                            lang.pick(
                                "Downloading\u{2026}",
                                "Téléchargement\u{2026}",
                                "Descargando\u{2026}",
                            ),
                        );
                        if btn(
                            ui,
                            lang.pick("Cancel", "Annuler", "Cancelar"),
                            Variant::Ghost,
                            true,
                        ) {
                            actions.push(AccountAction::CancelDownload);
                        }
                    } else {
                        ui.label(lang.pick(
                            "You joined. Choose an empty folder, or the folder you synced before.",
                            "Vous avez rejoint l'espace. Choisissez un dossier vide ou celui synchronisé auparavant.",
                            "Te uniste. Elige una carpeta vacía o la que sincronizabas antes.",
                        ));
                        if btn(
                            ui,
                            lang.pick("Choose a folder", "Choisir un dossier", "Elegir carpeta"),
                            Variant::Default,
                            !screen.busy,
                        ) {
                            let title = lang.pick(
                                "Choose a folder for the workspace",
                                "Choisir un dossier pour l'espace",
                                "Elige una carpeta para el espacio",
                            );
                            dialogs.ask(ui.ctx(), Purpose::DownloadInvited, title);
                        }
                    }
                }
            }
        },
    );
}

/// Sign in from another page: open the browser, and the Account section,
/// which shows the code to confirm there. When this computer can't start
/// signing in, as with a server address that doesn't work, only the section.
pub(crate) fn start_sign_in(app: &mut App) {
    let screen = app.account();
    if screen.phase == AccountPhase::SignedOut && can_sign_in(&screen) {
        app.account_action(AccountAction::SignIn);
    }
    app.open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
}

fn can_sign_in(screen: &AccountScreen) -> bool {
    !screen.busy && screen.server_problem.is_none()
}

/// A quiet button that shows or hides what comes under it.
fn disclosure(ui: &mut Ui, label: &str, open: &mut bool) {
    let caret = if *open {
        icons::CARET_DOWN
    } else {
        icons::CARET_RIGHT
    };
    let response = Btn::new(label)
        .icon(caret)
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .quiet()
        .show(ui);
    let shown = *open;
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(shown));
    if response.clicked() {
        *open = !*open;
    }
}

fn signed_out(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
    lang: Lang,
) {
    let title = lang.pick(
        "Sign in or create an account",
        "Connectez-vous ou créez un compte",
        "Inicia sesión o crea una cuenta",
    );
    group(ui, title, |ui| {
        if screen.problem.as_deref() == Some(SIGN_IN_AGAIN) {
            ui.label(lang.pick(
                SIGN_IN_AGAIN,
                "Reconnectez-vous pour synchroniser cet ordinateur.",
                "Vuelve a iniciar sesión para sincronizar este equipo.",
            ));
        }
        let browser = lang.pick(
            "Continue in your browser",
            "Continuer dans le navigateur",
            "Continuar en el navegador",
        );
        if primary_button(ui, browser, can_sign_in(screen)).clicked() {
            actions.push(AccountAction::SignIn);
        }
        // A server you chose stays in view: it's where you sign in.
        let open = view
            .other_server
            .get_or_insert_with(|| ![DEFAULT_SERVER, ""].contains(&screen.server.trim()));
        *open |= screen.server_problem.is_some();
        disclosure(
            ui,
            lang.pick(
                "Use another server",
                "Utiliser un autre serveur",
                "Usar otro servidor",
            ),
            open,
        );
        if *open {
            let server = view.server.get_or_insert_with(|| screen.server.clone());
            let response = ui
                .add(
                    TextEdit::singleline(server)
                        .hint_text(DEFAULT_SERVER)
                        .desired_width(320.0),
                )
                .accessible_name(lang.pick(
                    "Server address",
                    "Adresse du serveur",
                    "Dirección del servidor",
                ));
            if response.changed() {
                actions.push(AccountAction::SetServer(server.clone()));
            }
            if let Some(problem) = &screen.server_problem {
                alert(ui, problem);
            }
        }
    });
    if screen.can_retry && screen.problem.as_deref() != Some(SESSION_ENDED) {
        group(
            ui,
            lang.pick("Connect again", "Se reconnecter", "Conectar de nuevo"),
            |ui| {
                description(
                    ui,
                    if screen.reconnecting {
                        lang.pick(
                            "Noura keeps trying the server.",
                            "Noura réessaie de joindre le serveur.",
                            "Noura sigue intentando conectar con el servidor.",
                        )
                    } else {
                        lang.pick(
                            "This computer couldn\u{2019}t connect.",
                            "Cet ordinateur n'a pas pu se connecter.",
                            "Este equipo no pudo conectarse.",
                        )
                    },
                );
                if btn(
                    ui,
                    lang.pick("Try again", "Réessayer", "Reintentar"),
                    Variant::Outline,
                    !screen.busy,
                ) {
                    actions.push(AccountAction::Retry);
                }
            },
        );
    }
}

/// Recovering an account whose devices are lost, closed until you ask for
/// it: the kit's file, its secret and Recover.
fn recover_with_kit(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
    dialogs: &mut Dialogs,
    lang: Lang,
) {
    disclosure(
        ui,
        lang.pick(
            "Recover with a kit",
            "Récupérer avec une trousse",
            "Recuperar con un kit",
        ),
        &mut view.recovery,
    );
    if !view.recovery {
        return;
    }
    crate::common::section_card(ui.ctx())
        .inner_margin(margin(SPACE_16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_8;
            let choose = lang.pick(
                "Choose kit file",
                "Choisir le fichier de trousse",
                "Elegir archivo del kit",
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                if btn(ui, choose, Variant::Outline, true) {
                    dialogs.ask(ui.ctx(), Purpose::RecoveryKit, choose);
                }
                if let Some(name) = view.kit.as_ref().and_then(|kit| kit.file_name()) {
                    ui.add(egui::Label::new(name.to_string_lossy()).truncate());
                }
            });
            ui.add(
                TextEdit::singleline(&mut view.kit_secret)
                    .password(true)
                    .hint_text(lang.pick("Kit secret", "Secret de la trousse", "Secreto del kit"))
                    .desired_width(320.0),
            )
            .accessible_name(lang.pick(
                "Kit secret",
                "Secret de la trousse",
                "Secreto del kit",
            ));
            let ready = !screen.busy && !view.kit_secret.trim().is_empty();
            if btn(
                ui,
                lang.pick("Recover", "Récupérer", "Recuperar"),
                Variant::Default,
                ready && view.kit.is_some(),
            ) && let Some(path) = view.kit.clone()
            {
                actions.push(AccountAction::Recover {
                    path,
                    secret: std::mem::take(&mut view.kit_secret),
                });
            }
        });
}

fn recovering(ui: &mut Ui, review: &RecoveryView, actions: &mut Vec<AccountAction>, lang: Lang) {
    group(
        ui,
        lang.pick(
            "Review your account",
            "Vérifier votre compte",
            "Revisa tu cuenta",
        ),
        |ui| {
            ui.label(lang.pick(
                "These changed since you exported the kit. Recover only if you recognize them.",
                "Ces éléments ont changé depuis l'exportation de la trousse. Récupérez uniquement si vous les reconnaissez.",
                "Estos cambios ocurrieron desde que exportaste el kit. Recupera solo si los reconoces.",
            ));
            if review.changes.is_empty() {
                description(
                    ui,
                    lang.pick("Nothing changed.", "Rien n'a changé.", "No hay cambios."),
                );
            }
            for change in &review.changes {
                crate::common::message_label(ui, change);
            }
        },
    );
    if !review.members.is_empty() {
        group(
            ui,
            lang.pick(
                "Workspaces your kit doesn\u{2019}t list",
                "Espaces absents de votre trousse",
                "Espacios que no aparecen en tu kit",
            ),
            |ui| {
                ui.label(lang.pick(
                    "Recover only if you know every member:",
                    "Récupérez uniquement si vous connaissez chaque membre :",
                    "Recupera solo si conoces a todos los miembros:",
                ));
                for line in &review.members {
                    crate::common::message_label(ui, line);
                }
            },
        );
    }
    if !review.unverified.is_empty() {
        group(
            ui,
            lang.pick(
                "Workspaces Noura couldn\u{2019}t check",
                "Espaces que Noura n'a pas pu vérifier",
                "Espacios que Noura no pudo comprobar",
            ),
            |ui| {
                for line in &review.unverified {
                    alert(ui, line);
                }
            },
        );
    }
    group(
        ui,
        lang.pick(
            "Your other devices",
            "Vos autres appareils",
            "Tus otros dispositivos",
        ),
        |ui| {
            ui.label(lang.pick(
                "Recovering removes these devices. Keep the ones you still hold.",
                "La récupération retire ces appareils. Gardez ceux que vous possédez encore.",
                "La recuperación quita estos dispositivos. Conserva los que todavía tengas.",
            ));
            for (device, label) in &review.devices {
                let mut keep = review.keep.contains(device);
                let text = match lang {
                    Lang::En => format!("Keep {label}"),
                    Lang::Fr => format!("Garder {label}"),
                    Lang::Es => format!("Conservar {label}"),
                };
                if crate::plugin_view::checkbox(ui, &mut keep, &text).changed() {
                    actions.push(AccountAction::ToggleKeep(*device));
                }
            }
            if primary_button(ui, lang.pick("Recover", "Récupérer", "Recuperar"), true).clicked()
            {
                actions.push(AccountAction::ConfirmRecovery);
            }
        },
    );
}

/// What a reset asks of you: each workspace that has to accept it, and the
/// resets you can accept here (§7).
fn reset_groups(
    ui: &mut Ui,
    view: &SignedInView,
    busy: bool,
    actions: &mut Vec<AccountAction>,
    lang: Lang,
) {
    if view.reset_fingerprint.is_some() {
        group(
            ui,
            lang.pick(
                "You reset your devices",
                "Vous avez réinitialisé vos appareils",
                "Restableciste tus dispositivos",
            ),
            |ui| {
                ui.label(lang.pick(
                    "Approve your other devices again and export a new kit.",
                    "Approuvez de nouveau vos autres appareils et exportez une nouvelle trousse.",
                    "Aprueba de nuevo tus otros dispositivos y exporta un kit nuevo.",
                ));
            },
        );
    }
    if !view.reset_waits.is_empty() {
        group(
            ui,
            lang.pick(
                "Workspaces that have to accept the reset",
                "Espaces devant accepter la réinitialisation",
                "Espacios que deben aceptar el restablecimiento",
            ),
            |ui| {
                ui.label(lang.pick(
                    "An owner or admin of each one accepts it after comparing a code with you.",
                    "Un propriétaire ou un administrateur de chacun l'accepte après avoir comparé un code avec vous.",
                    "Un propietario o administrador de cada uno lo acepta tras comparar un código contigo.",
                ));
                for (index, wait) in view.reset_waits.iter().enumerate() {
                    let ws = &wait.workspace;
                    let ws_line = match lang {
                        Lang::En => format!("Workspace {ws}"),
                        Lang::Fr => format!("Espace {ws}"),
                        Lang::Es => format!("Espacio {ws}"),
                    };
                    ui.label(ws_line);
                    match &wait.code {
                        None => {
                            description(
                                ui,
                                lang.pick(
                                    "Waiting for an owner or admin.",
                                    "En attente d'un propriétaire ou d'un administrateur.",
                                    "Esperando a un propietario o administrador.",
                                ),
                            );
                        }
                        Some(shown) => {
                            code(ui, shown);
                            if wait.confirmed {
                                description(
                                    ui,
                                    lang.pick(
                                        "Waiting for them to finish.",
                                        "En attente de leur confirmation.",
                                        "Esperando a que terminen.",
                                    ),
                                );
                            } else if btn(
                                ui,
                                lang.pick(
                                    "Codes match",
                                    "Les codes correspondent",
                                    "Los códigos coinciden",
                                ),
                                Variant::Default,
                                true,
                            ) {
                                actions.push(AccountAction::ConfirmResetWait(index));
                            }
                        }
                    }
                    if wait.set_up_again {
                        let confirm_id = ui.make_persistent_id(("account-start-over", index));
                        let was_confirming =
                            ui.data(|data| data.get_temp::<bool>(confirm_id).unwrap_or(false));
                        let mut confirm = was_confirming;
                        if btn(
                            ui,
                            lang.pick("Start over", "Repartir de zéro", "Empezar de nuevo"),
                            Variant::Destructive,
                            !busy,
                        ) {
                            confirm = true;
                        }
                        if confirm
                            && crate::folder_sync::start_over_dialog(
                                ui,
                                lang,
                                egui::Id::unique(("account-set-up-again", index)),
                                was_confirming,
                                &mut confirm,
                                busy,
                            )
                        {
                            actions.push(AccountAction::SetUpAfterReset(index));
                        }
                        if confirm {
                            ui.data_mut(|data| data.insert_temp(confirm_id, true));
                        } else {
                            ui.data_mut(|data| data.remove::<bool>(confirm_id));
                        }
                    }
                }
            },
        );
    }
    if let Some(approval) = &view.reset_approval {
        group(
            ui,
            lang.pick(
                "Accept this reset",
                "Accepter cette réinitialisation",
                "Aceptar este restablecimiento",
            ),
            |ui| {
                let label = approval.label_in(lang);
                let line = match lang {
                    Lang::En => format!("Approving {label}."),
                    Lang::Fr => format!("Approbation de {label}."),
                    Lang::Es => format!("Aprobando {label}."),
                };
                ui.label(line);
                match &approval.code {
                    None => {
                        description(
                            ui,
                            lang.pick(
                                "Waiting for their device.",
                                "En attente de son appareil.",
                                "Esperando a su dispositivo.",
                            ),
                        );
                    }
                    Some(shown) => {
                        ui.label(lang.pick(
                            "Compare this code with theirs:",
                            "Comparez ce code avec le sien :",
                            "Compara este código con el suyo:",
                        ));
                        code(ui, shown);
                        if btn(
                            ui,
                            lang.pick(
                                "Codes match",
                                "Les codes correspondent",
                                "Los códigos coinciden",
                            ),
                            Variant::Default,
                            true,
                        ) {
                            actions.push(AccountAction::ConfirmAcceptReset);
                        }
                    }
                }
                if btn(
                    ui,
                    lang.pick("Cancel", "Annuler", "Cancelar"),
                    Variant::Ghost,
                    true,
                ) {
                    actions.push(AccountAction::CancelAcceptReset);
                }
            },
        );
    } else if !view.reset_requests.is_empty() {
        group(
            ui,
            lang.pick(
                "Resets to accept",
                "Réinitialisations à accepter",
                "Restablecimientos por aceptar",
            ),
            |ui| {
                for (index, request) in view.reset_requests.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        ui.label(request.label_in(lang));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(
                                ui,
                                lang.pick("Accept", "Accepter", "Aceptar"),
                                Variant::Outline,
                                true,
                            ) {
                                actions.push(AccountAction::AcceptReset(index));
                            }
                        });
                    });
                }
            },
        );
    }
}

/// Your plan, on a server that sells plans (§20): its name, storage, a
/// failed payment, the workspaces over it, and the browser pages that
/// change it.
fn plan_group(
    ui: &mut Ui,
    plan: &app_core::account::PlanView,
    actions: &mut Vec<AccountAction>,
    lang: Lang,
) {
    group(ui, lang.pick("Plan", "Forfait", "Plan"), |ui| {
        ui.label(RichText::new(plan.name_in(lang)).strong());
        ui.label(plan.usage_in(lang));
        if plan.past_due {
            alert(
                ui,
                lang.pick(
                    "Your last payment failed. Update your payment method in Manage billing.",
                    "Votre dernier paiement a échoué. Mettez à jour votre moyen de paiement dans Gérer la facturation.",
                    "Tu último pago falló. Actualiza tu método de pago en Administrar facturación.",
                ),
            );
        }
        for over in &plan.over_plan {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new(lang.pick(
                    "Keep synced",
                    "Garder synchronisé",
                    "Mantener sincronizado",
                ))
                .variant(Variant::Outline)
                .size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let name = over.name_in(lang);
                        let closes = over.closes_in(lang);
                        let line = match lang {
                            Lang::En => {
                                format!("{} is read-only. Its synced copy closes {}.", name, closes)
                            }
                            Lang::Fr => format!(
                                "{} est en lecture seule. Sa copie synchronisée se ferme le {}.",
                                name, closes
                            ),
                            Lang::Es => format!(
                                "{} es de solo lectura. Su copia sincronizada cierra el {}.",
                                name, closes
                            ),
                        };
                        ui.add(egui::Label::new(line).wrap());
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button.show(ui).clicked() {
                        actions.push(AccountAction::KeepSynced(over.workspace));
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            if !plan.paid
                && primary_button(
                    ui,
                    lang.pick("Upgrade", "Mettre à niveau", "Mejorar plan"),
                    true,
                )
                .clicked()
            {
                actions.push(AccountAction::Upgrade);
            }
            if plan.paid
                && btn(
                    ui,
                    lang.pick(
                        "Manage billing",
                        "Gérer la facturation",
                        "Administrar facturación",
                    ),
                    Variant::Outline,
                    true,
                )
            {
                actions.push(AccountAction::ManageBilling);
            }
        });
    });
}

fn signed_in_section(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &SignedInView,
    account_view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
    dialogs: &mut Dialogs,
    lang: Lang,
) {
    if ![DEFAULT_SERVER, ""].contains(&screen.server.trim()) {
        group(ui, lang.pick("Server", "Serveur", "Servidor"), |ui| {
            ui.add(egui::Label::new(&screen.server).selectable(true));
        });
    }
    if let Some(plan) = &view.plan {
        plan_group(ui, plan, actions, lang);
    }
    reset_groups(ui, view, screen.busy, actions, lang);
    for warning in &view.alerts {
        alert(ui, &warning.text);
        if let Some(device) = warning.end_sessions
            && btn(
                ui,
                lang.pick("Sign out", "Se déconnecter", "Cerrar sesión"),
                Variant::Destructive,
                true,
            )
        {
            actions.push(AccountAction::EndSessions(device));
        }
        if let Some(account) = warning.check_again
            && btn(
                ui,
                lang.pick("Check again", "Vérifier à nouveau", "Comprobar de nuevo"),
                Variant::Outline,
                true,
            )
        {
            actions.push(AccountAction::CheckChainAgain(account));
        }
    }
    if !view.requests.is_empty() || view.approval.is_some() {
        group(
            ui,
            lang.pick("New devices", "Nouveaux appareils", "Nuevos dispositivos"),
            |ui| match &view.approval {
                Some(approval) => {
                    let label = approval.label_in(lang);
                    let line = match lang {
                        Lang::En => format!("Approving {label}."),
                        Lang::Fr => format!("Approbation de {label}."),
                        Lang::Es => format!("Aprobando {label}."),
                    };
                    ui.label(line);
                    match &approval.code {
                        None => {
                            description(
                                ui,
                                lang.pick(
                                    "Waiting for the new device\u{2019}s code\u{2026}",
                                    "En attente du code du nouvel appareil\u{2026}",
                                    "Esperando el código del nuevo dispositivo\u{2026}",
                                ),
                            );
                        }
                        Some(shown) => {
                            ui.label(lang.pick(
                                "Compare with the code on the new device:",
                                "Comparez avec le code sur le nouvel appareil :",
                                "Compara con el código del nuevo dispositivo:",
                            ));
                            code(ui, shown);
                            if btn(
                                ui,
                                lang.pick(
                                    "Codes match",
                                    "Les codes correspondent",
                                    "Los códigos coinciden",
                                ),
                                Variant::Default,
                                true,
                            ) {
                                actions.push(AccountAction::ConfirmApproval);
                            }
                        }
                    }
                    if btn(
                        ui,
                        lang.pick("Cancel", "Annuler", "Cancelar"),
                        Variant::Ghost,
                        true,
                    ) {
                        actions.push(AccountAction::CancelApproval);
                    }
                }
                None => {
                    ui.label(lang.pick(
                        "Approve only a device you\u{2019}re signing in yourself.",
                        "Approuvez uniquement un appareil que vous connectez vous-même.",
                        "Aprueba solo un dispositivo en el que estés iniciando sesión tú.",
                    ));
                    for (index, request) in view.requests.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            ui.label(request.label_in(lang));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if btn(
                                        ui,
                                        lang.pick("Approve", "Approuver", "Aprobar"),
                                        Variant::Default,
                                        true,
                                    ) {
                                        actions.push(AccountAction::Approve(index));
                                    }
                                },
                            );
                        });
                    }
                }
            },
        );
    }
    list_group(
        ui,
        lang.pick("Devices", "Appareils", "Dispositivos"),
        |ui| {
            let devices: Vec<_> = view
                .devices
                .iter()
                .filter(|device| !device.removed)
                .collect();
            for (index, device) in devices.into_iter().enumerate() {
                if index > 0 {
                    common::settings_divider(ui);
                }
                if device.this_device {
                    let mut close_rename = false;
                    if let Some(draft) = account_view.renaming_device.as_mut() {
                        common::settings_row(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            let save_btn = Btn::new(lang.pick("Save", "Enregistrer", "Guardar"))
                                .variant(Variant::Default)
                                .size(Size::Sm)
                                .enabled(!screen.busy);
                            let cancel_btn = Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))
                                .variant(Variant::Ghost)
                                .size(Size::Sm);
                            let buttons_room =
                                save_btn.measure(ui) + cancel_btn.measure(ui) + SPACE_8 * 2.0;
                            let field_width = (ui.available_width() - buttons_room).max(120.0);
                            let hint = lang.pick(
                                "Device name",
                                "Nom de l'appareil",
                                "Nombre del dispositivo",
                            );
                            let response = ui
                                .add(
                                    TextEdit::singleline(draft)
                                        .hint_text(hint)
                                        .desired_width(field_width),
                                )
                                .accessible_name(hint);
                            if account_view.focus_rename {
                                response.request_focus();
                                account_view.focus_rename = false;
                            }
                            crate::escape::keep(ui.ctx(), ui.layer_id());
                            if response.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                            {
                                actions.push(AccountAction::RenameDevice(draft.clone()));
                                close_rename = true;
                            } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                                close_rename = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = SPACE_8;
                                    if cancel_btn.show(ui).clicked() {
                                        close_rename = true;
                                    }
                                    if save_btn.show(ui).clicked() {
                                        actions.push(AccountAction::RenameDevice(draft.clone()));
                                        close_rename = true;
                                    }
                                },
                            );
                        });
                    } else {
                        common::settings_row(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            let button = Btn::new(lang.pick("Rename", "Renommer", "Renombrar"))
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .enabled(!screen.busy);
                            let action_room = button.measure(ui) + SPACE_8;
                            let text_width = (ui.available_width() - action_room).max(0.0);
                            crate::common::row_text(ui, text_width, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = SPACE_8;
                                    ui.label(RichText::new(device.name_in(lang)).strong());
                                    if let Some(subtitle) = device.subtitle_in(lang) {
                                        description(ui, subtitle);
                                    }
                                });
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if button.show(ui).clicked() {
                                        account_view.renaming_device =
                                            Some(device.display_name.clone().unwrap_or_default());
                                        account_view.focus_rename = true;
                                    }
                                },
                            );
                        });
                    }
                    if close_rename {
                        account_view.renaming_device = None;
                        account_view.focus_rename = false;
                    }
                    continue;
                }
                common::settings_row(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let label = if device.recovery {
                        lang.pick("Revoke", "Révoquer", "Revocar")
                    } else {
                        lang.pick("Remove", "Retirer", "Quitar")
                    };
                    let button = Btn::new(label).variant(Variant::Destructive).size(Size::Sm);
                    let action_room = button.measure(ui) + SPACE_8;
                    let text_width = (ui.available_width() - action_room).max(0.0);
                    crate::common::row_text(ui, text_width, |ui| {
                        ui.label(RichText::new(device.name_in(lang)).strong());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button.show(ui).clicked() {
                            actions.push(AccountAction::Remove(device.device));
                        }
                    });
                });
            }
        },
    );
    let device_label_for = |id: app_core::account::Id, fallback: &str| {
        view.devices
            .iter()
            .find(|device| device.device == id)
            .map(|device| device.name_in(lang))
            .unwrap_or_else(|| fallback.to_owned())
    };
    if let Some(removal) = &view.removal {
        group(
            ui,
            lang.pick(
                "Remove a device",
                "Retirer un appareil",
                "Quitar un dispositivo",
            ),
            |ui| {
                ui.label(RichText::new(device_label_for(removal.target, &removal.label)).strong());
                if !removal.with_it.is_empty() {
                    ui.label(lang.pick(
                        "Devices it approved go too. Keep any you recognize:",
                        "Les appareils qu'il a approuvés seront aussi retirés. Gardez ceux que vous reconnaissez :",
                        "Los dispositivos que aprobó también se quitarán. Conserva los que reconozcas:",
                    ));
                    for (device, label, keepable) in &removal.with_it {
                        let mut keep = removal.keep.contains(device);
                        let shown = device_label_for(*device, label);
                        let text = match lang {
                            Lang::En => format!("Keep {shown}"),
                            Lang::Fr => format!("Garder {shown}"),
                            Lang::Es => format!("Conservar {shown}"),
                        };
                        if ui
                            .add_enabled(*keepable, egui::Checkbox::new(&mut keep, text))
                            .changed()
                        {
                            actions.push(AccountAction::ToggleKeep(*device));
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(
                        ui,
                        lang.pick("Remove", "Retirer", "Quitar"),
                        Variant::Destructive,
                        true,
                    ) {
                        actions.push(AccountAction::ConfirmRemove);
                    }
                    if btn(
                        ui,
                        lang.pick("Cancel", "Annuler", "Cancelar"),
                        Variant::Ghost,
                        true,
                    ) {
                        actions.push(AccountAction::CancelRemove);
                    }
                });
            },
        );
    }
    if !view.removed_changes.is_empty() {
        group(
            ui,
            lang.pick(
                "Changes your removed devices made",
                "Modifications de vos appareils retirés",
                "Cambios hechos por dispositivos quitados",
            ),
            |ui| {
                ui.label(lang.pick(
                    "Their workspace changes stay. Check each one:",
                    "Leurs modifications restent dans l'espace. Vérifiez chacune :",
                    "Sus cambios en el espacio se conservan. Revisa cada uno:",
                ));
                for change in &view.removed_changes {
                    crate::common::message_label(ui, change);
                }
            },
        );
    }
    if !view.added_members.is_empty() {
        group(
            ui,
            lang.pick(
                "Members added since your kit",
                "Membres ajoutés depuis votre trousse",
                "Miembros agregados desde tu kit",
            ),
            |ui| {
                ui.label(lang.pick(
                    "These joined after you exported the kit. Check that you know each one:",
                    "Ces personnes ont rejoint l'espace après l'exportation de la trousse. Vérifiez que vous les connaissez :",
                    "Se unieron después de exportar el kit. Comprueba que conoces a cada uno:",
                ));
                for line in &view.added_members {
                    crate::common::message_label(ui, line);
                }
            },
        );
    }
    if let Some(replacement) = &view.kit_replacement {
        group(
            ui,
            lang.pick(
                "Replace your recovery kit",
                "Remplacer votre trousse de récupération",
                "Reemplazar tu kit de recuperación",
            ),
            |ui| {
                ui.label(lang.pick(
                    "Your kit recovered these devices. A new kit removes them unless you keep them:",
                    "Votre trousse a récupéré ces appareils. Une nouvelle trousse les retirera sauf si vous les gardez :",
                    "Tu kit recuperó estos dispositivos. Un kit nuevo los quitará a menos que los conserves:",
                ));
                for (device, label) in &replacement.devices {
                    let mut keep = replacement.keep.contains(device);
                    let shown = device_label_for(*device, label);
                    let text = match lang {
                        Lang::En => format!("Keep {shown}"),
                        Lang::Fr => format!("Garder {shown}"),
                        Lang::Es => format!("Conservar {shown}"),
                    };
                    if crate::plugin_view::checkbox(ui, &mut keep, &text).changed() {
                        actions.push(AccountAction::ToggleKeep(*device));
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(
                        ui,
                        lang.pick(
                            "Export new kit",
                            "Exporter une nouvelle trousse",
                            "Exportar kit nuevo",
                        ),
                        Variant::Default,
                        !screen.busy,
                    ) {
                        actions.push(AccountAction::ConfirmExportKit);
                    }
                    if btn(
                        ui,
                        lang.pick(
                            "Keep current kit",
                            "Garder la trousse actuelle",
                            "Conservar kit actual",
                        ),
                        Variant::Ghost,
                        true,
                    ) {
                        actions.push(AccountAction::CancelExportKit);
                    }
                });
            },
        );
    }
    group(
        ui,
        lang.pick(
            "Recovery kit",
            "Trousse de récupération",
            "Kit de recuperación",
        ),
        |ui| match &view.kit {
            Some(kit) => {
                let path = kit.path.display();
                let line = match lang {
                    Lang::En => format!("Saved your kit to {path}."),
                    Lang::Fr => format!("Trousse enregistrée dans {path}."),
                    Lang::Es => format!("Kit guardado en {path}."),
                };
                ui.label(line);
                ui.label(lang.pick(
                    "Write this secret down now. Noura won\u{2019}t show it again:",
                    "Notez ce secret maintenant. Noura ne l'affichera plus :",
                    "Anota este secreto ahora. Noura no volverá a mostrarlo:",
                ));
                code(ui, kit.secret.as_str());
                if btn(
                    ui,
                    lang.pick("I wrote it down", "Je l'ai noté", "Lo anoté"),
                    Variant::Default,
                    true,
                ) {
                    actions.push(AccountAction::DismissKit);
                }
            }
            None => {
                crate::common::message_label(ui, KIT_WARNING);
                if view.offer_kit {
                    description(
                        ui,
                        lang.pick(
                            "Your devices changed. Export a new kit.",
                            "Vos appareils ont changé. Exportez une nouvelle trousse.",
                            "Tus dispositivos cambiaron. Exporta un kit nuevo.",
                        ),
                    );
                }
                if btn(
                    ui,
                    lang.pick(
                        "Export recovery kit",
                        "Exporter la trousse de récupération",
                        "Exportar kit de recuperación",
                    ),
                    Variant::Outline,
                    true,
                ) {
                    let title = lang.pick(
                        "Choose where to save the recovery kit",
                        "Choisir où enregistrer la trousse de récupération",
                        "Elige dónde guardar el kit de recuperación",
                    );
                    dialogs.ask(ui.ctx(), Purpose::ExportKit, title);
                }
            }
        },
    );
    let sign_out_label = lang.pick("Sign out", "Se déconnecter", "Cerrar sesión");
    let delete_confirm_id = ui.make_persistent_id("account-delete-account-confirm");
    let was_confirming = ui.data(|data| data.get_temp::<bool>(delete_confirm_id).unwrap_or(false));
    let mut delete_confirm = was_confirming;
    let delete_label = lang.pick("Delete account", "Supprimer le compte", "Eliminar cuenta");
    common::settings_list_card(ui, |ui| {
        match &view.sign_out {
            Some(confirm) => {
                egui::Frame::new()
                    .inner_margin(crate::theme::margin_xy(SPACE_16, SPACE_12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = SPACE_8;
                        if confirm.last_device {
                            alert(
                                ui,
                                lang.pick(
                                    "This is your last device. After you sign out, you need your recovery kit or a device reset to read synced data.",
                                    "C'est votre dernier appareil. Après la déconnexion, il vous faudra votre trousse de récupération ou une réinitialisation pour lire les données synchronisées.",
                                    "Este es tu último dispositivo. Después de cerrar sesión, necesitarás tu kit de recuperación o restablecer el dispositivo para leer los datos sincronizados.",
                                ),
                            );
                        }
                        common::centered_row(ui, ROW_HEIGHT, |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            if btn(ui, sign_out_label, Variant::Destructive, true) {
                                actions.push(AccountAction::ConfirmSignOut);
                            }
                            if btn(
                                ui,
                                lang.pick("Cancel", "Annuler", "Cancelar"),
                                Variant::Ghost,
                                true,
                            ) {
                                actions.push(AccountAction::CancelSignOut);
                            }
                        });
                    });
            }
            None => {
                common::settings_row(ui, |ui| {
                    if btn(ui, sign_out_label, Variant::Destructive, true) {
                        actions.push(AccountAction::SignOut);
                    }
                });
            }
        }
        common::settings_divider(ui);
        common::settings_row(ui, |ui| {
            if btn(ui, delete_label, Variant::Destructive, !screen.busy) {
                delete_confirm = true;
            }
        });
    });
    ui.add_space(SPACE_24);
    if delete_confirm {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("account-delete-account"))
            .show(ui.ctx(), |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(delete_label);
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(
                        ui,
                        lang.pick(
                            "Delete account?",
                            "Supprimer le compte ?",
                            "¿Eliminar cuenta?",
                        ),
                    );
                    description(
                        ui,
                        lang.pick(
                            "This permanently deletes your cloud account and synced copies, while files on this computer stay intact.",
                            "Cela supprime définitivement votre compte infonuagique et les copies synchronisées. Les fichiers sur cet ordinateur restent intacts.",
                            "Esto elimina permanentemente tu cuenta en la nube y las copias sincronizadas. Los archivos en este equipo permanecen intactos.",
                        ),
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            Btn::new(delete_label)
                                .variant(Variant::Destructive)
                                .enabled(!screen.busy),
                        ],
                    );
                    if !was_confirming {
                        pressed[0].request_focus();
                    }
                    if pressed[1].clicked() {
                        actions.push(AccountAction::DeleteAccount);
                        delete_confirm = false;
                    }
                    if pressed[0].clicked() {
                        delete_confirm = false;
                    }
                });
            });
        // Escape closes this dialog rather than the Settings window behind it.
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            delete_confirm = false;
        }
    }
    if delete_confirm {
        ui.data_mut(|data| data.insert_temp(delete_confirm_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(delete_confirm_id));
    }
}
