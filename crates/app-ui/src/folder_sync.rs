//! The Sync section of Settings (docs/workspace-format/sync-v2.md §15,
//! §16): whether the open workspace syncs, whether sync runs or you paused
//! it, the changes waiting to upload, the conflicts waiting for you, the
//! last error and the last successful sync, with Pause and Resume. It draws
//! what `app-core`'s folder sync screen holds and hands each choice to it.

use app_core::App;
use app_core::folder_sync::{BranchEntry, FolderSyncAction, FolderSyncPhase, HeldChoice};
use app_core::i18n::Lang;
use egui::{Ui, UiBuilder, accesskit::Role};

use crate::common::{Btn, NodeBounds, Size, Variant, description, primary_button, section_card};
use crate::theme::{SPACE_8, SPACE_16, SPACE_24, margin};

fn btn(ui: &mut Ui, label: &str, variant: Variant, enabled: bool) -> bool {
    Btn::new(label)
        .variant(variant)
        .size(Size::Sm)
        .enabled(enabled)
        .show(ui)
        .clicked()
}

/// The button that leads to Settings' Account section, where you sign in.
/// Returns whether you pressed it.
pub(crate) fn sign_in_button(ui: &mut Ui, variant: Variant, lang: Lang) -> bool {
    let label = lang.pick("Sign in", "Se connecter", "Iniciar sesión");
    btn(ui, label, variant, true)
}

fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_group(ui, title, add);
}

fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// One version of a conflicted file: whose it is over what only it says,
/// and the button that chooses it at the row's end. Returns whether you
/// pressed it.
fn version_row(ui: &mut Ui, branch: &BranchEntry, lang: Lang) -> bool {
    let name = lang.message(&branch.name);
    let label = lang.message(&branch.label);
    let text = if branch.deletes {
        lang.pick("Delete", "Supprimer", "Eliminar")
    } else {
        lang.pick("Keep", "Garder", "Conservar")
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let button = Btn::new(text).named(&label).size(Size::Sm);
        let width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
        crate::common::row_text(ui, width, |ui| {
            ui.add(egui::Label::new(name.as_ref()).truncate());
            let deleted = lang.pick("Deleted", "Supprimé", "Eliminado");
            let deleted = branch.deletes.then_some(deleted);
            for line in deleted
                .into_iter()
                .chain(branch.only.iter().map(String::as_str))
            {
                ui.add(egui::Label::new(egui::RichText::new(line).weak()).truncate());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            button.show(ui).clicked()
        })
        .inner
    })
    .inner
}

/// How many changes wait, in words.
#[cfg(test)]
pub(crate) fn pending_text(pending: usize) -> String {
    pending_text_in(pending, Lang::En)
}

fn pending_text_in(pending: usize, lang: Lang) -> String {
    match (pending, lang) {
        (0, _) => lang.pick("Up to date", "À jour", "Al día").to_owned(),
        (1, Lang::En) => "1 change to upload".to_owned(),
        (1, Lang::Fr) => "1 modification à envoyer".to_owned(),
        (1, Lang::Es) => "1 cambio por subir".to_owned(),
        (n, Lang::En) => format!("{n} changes to upload"),
        (n, Lang::Fr) => format!("{n} modifications à envoyer"),
        (n, Lang::Es) => format!("{n} cambios por subir"),
    }
}

/// How many changes wait for space, in words.
#[cfg(test)]
pub(crate) fn waiting_text(waiting: usize) -> String {
    waiting_text_in(waiting, Lang::En)
}

fn waiting_text_in(waiting: usize, lang: Lang) -> String {
    match (waiting, lang) {
        (1, Lang::En) => "1 change waits for space".to_owned(),
        (1, Lang::Fr) => "1 modification attend de l'espace".to_owned(),
        (1, Lang::Es) => "1 cambio espera espacio".to_owned(),
        (n, Lang::En) => format!("{n} changes wait for space"),
        (n, Lang::Fr) => format!("{n} modifications attendent de l'espace"),
        (n, Lang::Es) => format!("{n} cambios esperan espacio"),
    }
}

/// How many people, in words.
fn people_text(people: usize, lang: Lang) -> String {
    match (people, lang) {
        (1, Lang::En) => "1 person in this workspace".to_owned(),
        (1, Lang::Fr) => "1 personne dans cet espace".to_owned(),
        (1, Lang::Es) => "1 persona en este espacio".to_owned(),
        (n, Lang::En) => format!("{n} people in this workspace"),
        (n, Lang::Fr) => format!("{n} personnes dans cet espace"),
        (n, Lang::Es) => format!("{n} personas en este espacio"),
    }
}

/// The button that asks to set a workspace up again, for an owner of a
/// running workspace: a member's device may be the only one that found a
/// loss, so the owner's own device can start over without a stop of its
/// own (§14). Returns whether you pressed it.
fn set_up_again(ui: &mut Ui, busy: bool, lang: Lang) -> bool {
    let mut asked = false;
    group(
        ui,
        lang.pick(
            "Start this workspace over",
            "Repartir de zéro pour cet espace",
            "Empezar este espacio de nuevo",
        ),
        |ui| {
            ui.label(lang.pick(
                "If the server lost part of this workspace, start it over from this folder. You invite members again, and restricted folders, share links and history reset.",
                "Si le serveur a perdu une partie de cet espace, repartez de ce dossier. Vous devrez réinviter les membres, et les dossiers restreints, liens de partage et l'historique seront réinitialisés.",
                "Si el servidor perdió parte de este espacio, empieza de nuevo desde esta carpeta. Volverás a invitar a los miembros y se restablecerán las carpetas restringidas, los enlaces compartidos y el historial.",
            ));
            asked = primary_button(
                ui,
                lang.pick(
                    "Set up sync again",
                    "Reconfigurer la synchronisation",
                    "Configurar la sincronización de nuevo",
                ),
                !busy,
            )
            .clicked();
        },
    );
    asked
}

/// Draws the Sync section.
pub(crate) fn section(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let screen = app.folder_sync();
    let mut actions = Vec::new();
    let confirm_id = ui.make_persistent_id("folder-sync-set-up-again");
    let was_confirming = ui.data(|data| data.get_temp::<bool>(confirm_id).unwrap_or(false));
    let mut confirm = was_confirming;
    let delete_confirm_id = ui.make_persistent_id("folder-sync-delete-synced-copy");
    let mut delete_confirm =
        ui.data(|data| data.get_temp::<bool>(delete_confirm_id).unwrap_or(false));
    let mut focus_delete_cancel = false;
    let mut sign_in = false;
    if let Some(error) = &screen.last_error {
        alert(ui, error);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(
                ui,
                if screen.deleting_synced_copy {
                    lang.pick(
                        "Deleting synced copy…",
                        "Suppression de la copie synchronisée…",
                        "Eliminando copia sincronizada…",
                    )
                } else {
                    lang.pick("Working…", "Traitement…", "Procesando…")
                },
            );
        });
    }
    if let Some(notice) = &screen.restore {
        alert(ui, &notice.line);
        if !notice.written_again.is_empty() {
            group(
                ui,
                lang.pick(
                    "Files this computer wrote again",
                    "Fichiers réécrits par cet ordinateur",
                    "Archivos que volvió a escribir este equipo",
                ),
                |ui| {
                    for path in &notice.written_again {
                        ui.label(path);
                    }
                },
            );
        }
        if !notice.to_review.is_empty() {
            group(
                ui,
                lang.pick(
                    "Files to review after the restore",
                    "Fichiers à vérifier après la restauration",
                    "Archivos por revisar tras la restauración",
                ),
                |ui| {
                    for path in &notice.to_review {
                        ui.label(path);
                    }
                },
            );
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            if notice.reset_devices
                && primary_button(
                    ui,
                    lang.pick(
                        "Reset devices",
                        "Réinitialiser les appareils",
                        "Restablecer dispositivos",
                    ),
                    !screen.busy,
                )
                .clicked()
            {
                actions.push(FolderSyncAction::ResetDevices);
            }
            if notice.set_up_again
                && primary_button(
                    ui,
                    lang.pick(
                        "Set up sync again",
                        "Reconfigurer la synchronisation",
                        "Configurar la sincronización de nuevo",
                    ),
                    !screen.busy,
                )
                .clicked()
            {
                confirm = true;
            }
            if !notice.reset_devices
                && !notice.set_up_again
                && btn(
                    ui,
                    lang.pick("Dismiss", "Ignorer", "Descartar"),
                    Variant::Outline,
                    true,
                )
            {
                actions.push(FolderSyncAction::DismissRestore);
            }
        });
    }
    match screen.phase {
        FolderSyncPhase::Unavailable => {
            section_card(ui.ctx())
                .inner_margin(margin(SPACE_16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(lang.pick(
                        "Sync is end-to-end encrypted. Sign in to turn it on.",
                        "La synchronisation est chiffrée de bout en bout. Connectez-vous pour l'activer.",
                        "La sincronización está cifrada de extremo a extremo. Inicia sesión para activarla.",
                    ));
                    ui.add_space(SPACE_8);
                    sign_in = sign_in_button(ui, Variant::Default, lang);
                });
            ui.add_space(SPACE_24);
        }
        FolderSyncPhase::Unreachable => {
            section_card(ui.ctx())
                .inner_margin(margin(SPACE_16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(lang.pick(
                        "Can\u{2019}t reach the sync server. Noura keeps trying.",
                        "Impossible de joindre le serveur de synchronisation. Noura réessaie.",
                        "No se puede conectar con el servidor de sincronización. Noura sigue intentando.",
                    ));
                });
            ui.add_space(SPACE_24);
        }
        FolderSyncPhase::Off => {
            if !screen.on_account.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Download a workspace here",
                        "Télécharger un espace ici",
                        "Descargar un espacio aquí",
                    ),
                    |ui| {
                        for (workspace, name) in &screen.on_account {
                            let button = match lang {
                                Lang::En => format!("Download {name}"),
                                Lang::Fr => format!("Télécharger {name}"),
                                Lang::Es => format!("Descargar {name}"),
                            };
                            if primary_button(ui, &button, !screen.busy).clicked() {
                                actions.push(FolderSyncAction::DownloadHere(*workspace));
                            }
                        }
                    },
                );
            }
            group(ui, lang.pick("Status", "État", "Estado"), |ui| {
                if screen.deleted {
                    ui.label(lang.pick(
                        "Synced copy deleted.",
                        "Copie synchronisée supprimée.",
                        "Copia sincronizada eliminada.",
                    ));
                } else {
                    ui.label(lang.pick(
                        "This workspace doesn\u{2019}t sync.",
                        "Cet espace n'est pas synchronisé.",
                        "Este espacio no se sincroniza.",
                    ));
                }
                let turn_on = if screen.deleted || !screen.on_account.is_empty() {
                    lang.pick(
                        "Start a new workspace",
                        "Créer un nouvel espace",
                        "Crear un espacio nuevo",
                    )
                } else {
                    lang.pick(
                        "Turn on sync",
                        "Activer la synchronisation",
                        "Activar sincronización",
                    )
                };
                if primary_button(ui, turn_on, !screen.busy).clicked() {
                    actions.push(FolderSyncAction::TurnOn);
                }
            });
            if screen.can_delete_remote && !screen.deleted {
                group(
                    ui,
                    lang.pick("Synced copy", "Copie synchronisée", "Copia sincronizada"),
                    |ui| {
                        if btn(
                            ui,
                            lang.pick(
                                "Delete synced copy",
                                "Supprimer la copie synchronisée",
                                "Eliminar copia sincronizada",
                            ),
                            Variant::Destructive,
                            !screen.busy,
                        ) {
                            delete_confirm = true;
                            focus_delete_cancel = true;
                        }
                    },
                );
            }
        }
        FolderSyncPhase::On | FolderSyncPhase::Paused if screen.ended.is_some() => {
            alert(ui, screen.ended.as_deref().unwrap_or_default());
        }
        FolderSyncPhase::On | FolderSyncPhase::Paused => {
            let paused = screen.phase == FolderSyncPhase::Paused;
            if screen.removal_hold {
                alert(
                    ui,
                    lang.pick(
                        "A device left your account. Your changes wait until the workspace changes its key.",
                        "Un appareil a quitté votre compte. Vos modifications attendent le renouvellement de la clé de l'espace.",
                        "Un dispositivo salió de tu cuenta. Tus cambios esperan hasta que el espacio cambie su clave.",
                    ),
                );
            }
            if screen.removal_over_limit {
                alert(
                    ui,
                    lang.pick(
                        "A device left, but this workspace has 512 devices, its limit. That device reads new changes until someone leaves.",
                        "Un appareil a quitté, mais cet espace atteint sa limite de 512 appareils. Il peut lire les nouveaux changements jusqu'à ce que quelqu'un parte.",
                        "Un dispositivo salió, pero este espacio alcanzó su límite de 512 dispositivos. Ese dispositivo leerá los cambios nuevos hasta que alguien salga.",
                    ),
                );
            }
            // What waits for you comes first, so it never sits below the fold.
            if !screen.conflicts.is_empty() {
                let title = match (screen.conflicts.len(), lang) {
                    (1, Lang::En) => "1 conflict".to_owned(),
                    (1, Lang::Fr) => "1 conflit".to_owned(),
                    (1, Lang::Es) => "1 conflicto".to_owned(),
                    (n, Lang::En) => format!("{n} conflicts"),
                    (n, Lang::Fr) => format!("{n} conflits"),
                    (n, Lang::Es) => format!("{n} conflictos"),
                };
                group(ui, &title, |ui| {
                    for (index, conflict) in screen.conflicts.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        let line = match lang {
                            Lang::En => format!("{} has two versions.", conflict.path),
                            Lang::Fr => format!("{} a deux versions.", conflict.path),
                            Lang::Es => {
                                format!("{} tiene dos versiones.", conflict.path)
                            }
                        };
                        ui.label(line);
                        for branch in &conflict.branches {
                            ui.separator();
                            if version_row(ui, branch, lang) {
                                actions.push(FolderSyncAction::Choose {
                                    rid: conflict.rid,
                                    key: branch.key,
                                });
                            }
                        }
                    }
                });
            }
            if !screen.stopped_notes.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Notes waiting for you",
                        "Notes en attente",
                        "Notas pendientes",
                    ),
                    |ui| {
                        for (index, note) in screen.stopped_notes.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            ui.label(if note.outside {
                                match lang {
                                    Lang::En => format!(
                                        "A rename took {} outside its shared folder, so its file stays where it is.",
                                        note.path
                                    ),
                                    Lang::Fr => format!(
                                        "Un renommage a déplacé {} hors de son dossier partagé ; le fichier reste en place.",
                                        note.path
                                    ),
                                    Lang::Es => format!(
                                        "Un cambio de nombre sacó {} de su carpeta compartida, así que el archivo se queda donde está.",
                                        note.path
                                    ),
                                }
                            } else {
                                match lang {
                                    Lang::En => format!(
                                        "A collaborator\u{2019}s edit stopped {} from merging on this computer.",
                                        note.path
                                    ),
                                    Lang::Fr => format!(
                                        "La modification d'un collaborateur empêche la fusion de {} sur cet ordinateur.",
                                        note.path
                                    ),
                                    Lang::Es => format!(
                                        "La edición de un colaborador impidió fusionar {} en este equipo.",
                                        note.path
                                    ),
                                }
                            });
                            if btn(
                                ui,
                                lang.pick(
                                    "Keep good version",
                                    "Garder la bonne version",
                                    "Conservar la versión válida",
                                ),
                                Variant::Outline,
                                true,
                            ) {
                                actions.push(FolderSyncAction::KeepLastGood(note.rid));
                            }
                        }
                    },
                );
            }
            if !screen.held.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Versions to check",
                        "Versions à vérifier",
                        "Versiones por revisar",
                    ),
                    |ui| {
                        for (index, held) in screen.held.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            let line = match lang {
                                Lang::En if held.copy => format!(
                                    "{} may contain something from a restricted folder. If it syncs, people outside that folder can read it.",
                                    held.path
                                ),
                                Lang::Fr if held.copy => format!(
                                    "{} contient peut-être des éléments d\u{2019}un dossier restreint. Si vous synchronisez ce fichier, des personnes sans accès à ce dossier pourront le lire.",
                                    held.path
                                ),
                                Lang::Es if held.copy => format!(
                                    "{} puede tener contenido de una carpeta restringida. Si lo sincronizas, podrán leerlo personas sin acceso a esa carpeta.",
                                    held.path
                                ),
                                Lang::En => {
                                    format!("{} differs from the synced version:", held.path)
                                }
                                Lang::Fr => {
                                    format!("{} diffère de la version synchronisée :", held.path)
                                }
                                Lang::Es => {
                                    format!("{} difiere de la versión sincronizada:", held.path)
                                }
                            };
                            ui.label(line);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                let copy = [
                                    (
                                        lang.pick(
                                            "Move to Trash",
                                            "Mettre à la corbeille",
                                            "Mover a la papelera",
                                        ),
                                        HeldChoice::KeepLive,
                                    ),
                                    (
                                        lang.pick(
                                            "Sync anyway",
                                            "Synchroniser quand même",
                                            "Sincronizar de todos modos",
                                        ),
                                        HeldChoice::KeepMine,
                                    ),
                                ];
                                let version = [
                                    (
                                        lang.pick(
                                            "Keep synced",
                                            "Garder synchronisée",
                                            "Conservar sincronizada",
                                        ),
                                        HeldChoice::KeepLive,
                                    ),
                                    (
                                        lang.pick("Keep local", "Garder locale", "Conservar local"),
                                        HeldChoice::KeepMine,
                                    ),
                                    (
                                        lang.pick(
                                            "Keep both",
                                            "Garder les deux",
                                            "Conservar ambas",
                                        ),
                                        HeldChoice::KeepBoth,
                                    ),
                                ];
                                let choices: &[_] = if held.copy { &copy } else { &version };
                                for &(label, choice) in choices {
                                    if btn(ui, label, Variant::Outline, true) {
                                        actions.push(FolderSyncAction::KeepHeld {
                                            rid: held.rid,
                                            choice,
                                        });
                                    }
                                }
                            });
                        }
                    },
                );
            }
            if !screen.held_roots.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Folders waiting for you",
                        "Dossiers en attente",
                        "Carpetas pendientes",
                    ),
                    |ui| {
                        for (index, root) in screen.held_roots.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            let folder = if root.folder.is_empty() {
                                lang.pick(
                                    "The workspace folder",
                                    "Le dossier de l'espace",
                                    "La carpeta del espacio",
                                )
                            } else {
                                root.folder.as_str()
                            };
                            let people = people_text(root.people, lang);
                            let line = match lang {
                                Lang::En => format!(
                                    "{folder} has a .noura-domain file. Syncing its files shows them to {people}:"
                                ),
                                Lang::Fr => format!(
                                    "{folder} contient un fichier .noura-domain. Synchroniser ses fichiers les rend visibles pour {people} :"
                                ),
                                Lang::Es => format!(
                                    "{folder} tiene un archivo .noura-domain. Sincronizar sus archivos los muestra a {people}:"
                                ),
                            };
                            ui.label(line);
                            for file in &root.files {
                                ui.label(file);
                            }
                            let sync_label = match lang {
                                Lang::En => format!("Sync the files in {folder}"),
                                Lang::Fr => format!("Synchroniser les fichiers dans {folder}"),
                                Lang::Es => format!("Sincronizar los archivos en {folder}"),
                            };
                            if btn(ui, &sync_label, Variant::Default, true) {
                                actions.push(FolderSyncAction::ConfirmFolder(root.folder.clone()));
                            }
                            if let Some(domain) = root.restore {
                                let restore_label = match lang {
                                    Lang::En => {
                                        format!("Restore the .noura-domain file in {folder}")
                                    }
                                    Lang::Fr => {
                                        format!("Restaurer le fichier .noura-domain dans {folder}")
                                    }
                                    Lang::Es => {
                                        format!("Restaurar el archivo .noura-domain en {folder}")
                                    }
                                };
                                if btn(ui, &restore_label, Variant::Outline, true) {
                                    actions.push(FolderSyncAction::RestoreMarker(domain));
                                }
                            }
                        }
                    },
                );
            }
            if !screen.archived.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Versions from an earlier sync",
                        "Versions d'une synchronisation précédente",
                        "Versiones de una sincronización anterior",
                    ),
                    |ui| {
                        for (index, archived) in screen.archived.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            ui.label(&archived.path);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                if btn(
                                    ui,
                                    lang.pick(
                                        "Save copy",
                                        "Enregistrer une copie",
                                        "Guardar copia",
                                    ),
                                    Variant::Outline,
                                    true,
                                ) {
                                    actions.push(FolderSyncAction::RestoreArchived(archived.index));
                                }
                                if btn(
                                    ui,
                                    lang.pick("Discard", "Supprimer", "Descartar"),
                                    Variant::Ghost,
                                    true,
                                ) {
                                    actions.push(FolderSyncAction::DiscardArchived(archived.index));
                                }
                            });
                        }
                    },
                );
            }
            if !screen.deleted_away.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Deleted on another device while this one was away",
                        "Supprimés sur un autre appareil pendant votre absence",
                        "Eliminados en otro dispositivo mientras este no estaba",
                    ),
                    |ui| {
                        for (index, path) in screen.deleted_away.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            ui.label(path);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                if btn(
                                    ui,
                                    lang.pick("Delete", "Supprimer", "Eliminar"),
                                    Variant::Destructive,
                                    true,
                                ) {
                                    actions
                                        .push(FolderSyncAction::ConfirmDeletedAway(path.clone()));
                                }
                                if btn(
                                    ui,
                                    lang.pick("Keep", "Garder", "Conservar"),
                                    Variant::Outline,
                                    true,
                                ) {
                                    actions.push(FolderSyncAction::KeepDeletedAway(path.clone()));
                                }
                            });
                        }
                    },
                );
            }
            let syncing = !paused
                && screen.last_error.is_none()
                && (screen.last_success.is_none()
                    || (screen.pending > 0
                        && screen.waiting_for_space == 0
                        && screen.over_plan.is_none()));
            group(ui, lang.pick("Status", "État", "Estado"), |ui| {
                ui.label(if paused {
                    lang.pick(
                        "Sync is paused",
                        "Synchronisation en pause",
                        "Sincronización en pausa",
                    )
                } else {
                    lang.pick(
                        "Sync is on",
                        "Synchronisation active",
                        "Sincronización activada",
                    )
                });
                if syncing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        description(
                            ui,
                            lang.pick("Syncing…", "Synchronisation…", "Sincronizando…"),
                        );
                    });
                } else if let Some(when) = &screen.last_success {
                    let line = match lang {
                        Lang::En => format!("Last synced {when}"),
                        Lang::Fr => format!("Dernière synchronisation : {when}"),
                        Lang::Es => format!("Última sincronización: {when}"),
                    };
                    ui.label(line);
                } else {
                    description(
                        ui,
                        lang.pick(
                            "Not synced yet",
                            "Pas encore synchronisé",
                            "Aún sin sincronizar",
                        ),
                    );
                }
                if screen.pending > 0 && screen.waiting_for_space == 0 {
                    ui.label(pending_text_in(screen.pending, lang));
                }
                if screen.waiting_for_space > 0 {
                    ui.label(waiting_text_in(screen.waiting_for_space, lang));
                }
                let asks = !screen.conflicts.is_empty()
                    || !screen.stopped_notes.is_empty()
                    || !screen.held.is_empty()
                    || !screen.held_roots.is_empty()
                    || !screen.deleted_away.is_empty()
                    || !screen.waiting.is_empty();
                if asks {
                    ui.label(lang.pick("Waiting for you", "En attente", "Esperando tu respuesta"));
                } else if screen.last_success.is_some()
                    && screen.pending == 0
                    && screen.waiting_for_space == 0
                    && screen.chats_here.is_empty()
                {
                    ui.label(pending_text_in(0, lang));
                }
                if let Some(usage) = &screen.usage {
                    ui.label(usage);
                }
                if screen.over_quota {
                    ui.label(lang.pick(
                        "Workspace full. New changes wait until you delete files.",
                        "Espace plein. Les nouveaux changements attendent que vous supprimiez des fichiers.",
                        "Espacio lleno. Los cambios nuevos esperan hasta que elimines archivos.",
                    ));
                }
                if let Some(line) = &screen.over_plan {
                    crate::common::message_label(ui, line);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if paused {
                        if btn(
                            ui,
                            lang.pick("Resume sync", "Reprendre", "Reanudar"),
                            Variant::Default,
                            true,
                        ) {
                            actions.push(FolderSyncAction::Resume);
                        }
                    } else if btn(
                        ui,
                        lang.pick("Pause sync", "Mettre en pause", "Pausar"),
                        Variant::Outline,
                        true,
                    ) {
                        actions.push(FolderSyncAction::Pause);
                    }
                    if btn(
                        ui,
                        lang.pick("Turn off sync", "Désactiver", "Desactivar"),
                        Variant::Destructive,
                        true,
                    ) {
                        actions.push(FolderSyncAction::TurnOff);
                    }
                });
            });
            if !screen.text_reviews.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Edits left out of notes",
                        "Modifications exclues des notes",
                        "Ediciones excluidas de las notas",
                    ),
                    |ui| {
                        for line in &screen.text_reviews {
                            crate::common::message_label(ui, line);
                        }
                    },
                );
            }
            if !screen.chats_here.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Only on this computer",
                        "Seulement sur cet ordinateur",
                        "Solo en este equipo",
                    ),
                    |ui| {
                        ui.label(lang.pick(
                            "These chats may quote a restricted folder. If one syncs, people outside that folder can read it.",
                            "Ces conversations citent peut-être un dossier restreint. Si vous en synchronisez une, des personnes sans accès à ce dossier pourront la lire.",
                            "Estos chats pueden citar una carpeta restringida. Si sincronizas uno, podrán leerlo personas sin acceso a esa carpeta.",
                        ));
                        for (folder, title) in &screen.chats_here {
                            ui.separator();
                            ui.push_id(folder, |ui| {
                                ui.label(title);
                                if btn(
                                    ui,
                                    lang.pick(
                                        "Sync anyway",
                                        "Synchroniser quand même",
                                        "Sincronizar de todos modos",
                                    ),
                                    Variant::Outline,
                                    true,
                                ) {
                                    actions.push(FolderSyncAction::SyncChat(folder.clone()));
                                }
                            });
                        }
                    },
                );
            }
            if !screen.unreadable.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Versions that couldn\u{2019}t be read",
                        "Versions illisibles",
                        "Versiones ilegibles",
                    ),
                    |ui| {
                        for line in &screen.unreadable {
                            crate::common::message_label(ui, line);
                        }
                    },
                );
            }
            if !screen.skipped.is_empty() {
                group(
                    ui,
                    lang.pick(
                        "Files sync leaves out",
                        "Fichiers exclus de la synchronisation",
                        "Archivos excluidos de la sincronización",
                    ),
                    |ui| {
                        for line in &screen.skipped {
                            crate::common::message_label(ui, line);
                        }
                    },
                );
            }
            if screen.can_delete_remote && !screen.deleted {
                group(
                    ui,
                    lang.pick("Synced copy", "Copie synchronisée", "Copia sincronizada"),
                    |ui| {
                        if btn(
                            ui,
                            lang.pick(
                                "Delete synced copy",
                                "Supprimer la copie synchronisée",
                                "Eliminar copia sincronizada",
                            ),
                            Variant::Destructive,
                            !screen.busy,
                        ) {
                            delete_confirm = true;
                            focus_delete_cancel = true;
                        }
                    },
                );
            }
            if screen.can_set_up_again && set_up_again(ui, screen.busy, lang) {
                confirm = true;
            }
        }
        // The restore notice above offers the way back.
        FolderSyncPhase::AccountLost => {}
        FolderSyncPhase::NotConnected => {
            group(
                ui,
                lang.pick(
                    "Connect this folder",
                    "Connecter ce dossier",
                    "Conectar esta carpeta",
                ),
                |ui| {
                    ui.label(lang.pick(
                        "This folder copies a synced folder. Noura checks each file before it uploads anything.",
                        "Ce dossier est une copie d'un dossier synchronisé. Noura vérifie chaque fichier avant d'envoyer quoi que ce soit.",
                        "Esta carpeta copia una carpeta sincronizada. Noura revisa cada archivo antes de subir nada.",
                    ));
                    if primary_button(
                        ui,
                        lang.pick(
                            "Connect this folder",
                            "Connecter ce dossier",
                            "Conectar esta carpeta",
                        ),
                        !screen.busy,
                    )
                    .clicked()
                    {
                        actions.push(FolderSyncAction::Connect);
                    }
                },
            );
        }
    }
    if confirm {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("sync-set-up-again")).show(
            ui.ctx(),
            |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(lang.pick(
                        "Set up sync again",
                        "Reconfigurer la synchronisation",
                        "Configurar la sincronización de nuevo",
                    ));
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(
                        ui,
                        lang.pick(
                            "Set up sync again?",
                            "Reconfigurer la synchronisation ?",
                            "¿Configurar la sincronización de nuevo?",
                        ),
                    );
                    description(
                        ui,
                        lang.pick(
                            "Closes sync on the server for all members. Their local files stay.",
                            "Ferme la synchronisation sur le serveur pour tous les membres. Leurs fichiers locaux restent.",
                            "Cierra la sincronización en el servidor para todos los miembros. Sus archivos locales se conservan.",
                        ),
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            Btn::new(lang.pick(
                                "Reset sync",
                                "Réinitialiser la synchronisation",
                                "Restablecer sincronización",
                            ))
                            .variant(Variant::Destructive)
                            .enabled(!screen.busy),
                        ],
                    );
                    if !was_confirming {
                        pressed[0].request_focus();
                    }
                    if pressed[1].clicked() {
                        actions.push(FolderSyncAction::SetUpAgain);
                        confirm = false;
                    }
                    if pressed[0].clicked() {
                        confirm = false;
                    }
                });
            },
        );
        // Escape closes this question, not the Settings under it.
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            confirm = false;
        }
    }
    if delete_confirm {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("sync-delete-synced-copy"))
            .show(ui.ctx(), |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(lang.pick(
                        "Delete synced copy",
                        "Supprimer la copie synchronisée",
                        "Eliminar copia sincronizada",
                    ));
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(
                        ui,
                        lang.pick(
                            "Delete synced copy?",
                            "Supprimer la copie synchronisée ?",
                            "¿Eliminar la copia sincronizada?",
                        ),
                    );
                    description(
                        ui,
                        lang.pick(
                            "This removes the workspace from Noura\u{2019}s servers and stops syncing it on every device. Files on your devices stay.",
                            "Cela supprime l'espace des serveurs de Noura et arrête sa synchronisation sur tous les appareils. Les fichiers sur vos appareils restent.",
                            "Esto elimina el espacio de los servidores de Noura y detiene su sincronización en todos los dispositivos. Los archivos en tus dispositivos se conservan.",
                        ),
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            Btn::new(lang.pick(
                                "Delete synced copy",
                                "Supprimer la copie synchronisée",
                                "Eliminar copia sincronizada",
                            ))
                            .variant(Variant::Destructive)
                            .enabled(!screen.busy),
                        ],
                    );
                    if focus_delete_cancel {
                        pressed[0].request_focus();
                    }
                    if pressed[1].clicked() {
                        actions.push(FolderSyncAction::DeleteSyncedCopy);
                        delete_confirm = false;
                    }
                    if pressed[0].clicked() {
                        delete_confirm = false;
                    }
                });
            });
        // Escape closes this question, not the Settings under it.
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            delete_confirm = false;
        }
    }
    if confirm {
        ui.data_mut(|data| data.insert_temp(confirm_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(confirm_id));
    }
    if delete_confirm {
        ui.data_mut(|data| data.insert_temp(delete_confirm_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(delete_confirm_id));
    }
    for action in actions {
        app.folder_sync_action(action);
    }
    if sign_in {
        app.open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pending_count_reads_as_words() {
        assert_eq!(pending_text(0), "Up to date");
        assert_eq!(pending_text(1), "1 change to upload");
        assert_eq!(pending_text(3), "3 changes to upload");
        assert_eq!(waiting_text(1), "1 change waits for space");
    }
}
