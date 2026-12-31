//! The Sync section of Settings (docs/workspace-format/sync-v2.md §15,
//! §16): whether the open workspace syncs, whether sync runs or you paused
//! it, where it stands in one line and the conflicts waiting for you, with
//! Pause and Resume. It draws what `app-core`'s folder sync screen holds and hands each choice to it.

use app_core::App;
use app_core::account::AccountPhase;
use app_core::folder_sync::{
    BranchEntry, FolderSyncAction, FolderSyncPhase, HeldChoice, Standing, SyncProgress,
};
use app_core::i18n::Lang;
use egui::{Sense, Ui, UiBuilder, WidgetInfo, accesskit::Role, vec2};

use crate::common::{
    Btn, NodeBounds, Size, Variant, description, paint_spinner_every, primary_button, section_card,
};
use crate::theme::{ICON_SMALL, Palette, SPACE_4, SPACE_8, SPACE_16, SPACE_24, margin};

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

fn list_group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_list_group(ui, title, add);
}

fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// One version of a conflicted file: whose it is over what only it says,
/// and the button that chooses it at the row's end. Returns whether you
/// pressed it.
fn version_row(ui: &mut Ui, branch: &BranchEntry, lang: Lang) -> bool {
    let name = branch.name_in(lang);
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

/// What starting over keeps and resets, in one place.
fn start_over_facts(lang: Lang) -> &'static str {
    lang.pick(
        "Starting over keeps your files and creates a new workspace. You invite members again, and share links, history and restricted folder choices reset.",
        "Repartir de zéro garde vos fichiers et crée un nouvel espace de travail. Vous réinvitez les membres, et les liens de partage, l'historique et les choix de dossiers restreints sont réinitialisés.",
        "Empezar de nuevo conserva tus archivos y crea un espacio de trabajo nuevo. Vuelves a invitar a los miembros y se restablecen los enlaces compartidos, el historial y las opciones de carpetas restringidas.",
    )
}

/// The confirmation for starting a workspace over, shared by Sync and
/// Account. `open` closes on Cancel, Escape or the background. Returns
/// whether Start over was pressed.
pub(crate) fn start_over_dialog(
    ui: &mut Ui,
    lang: Lang,
    id: egui::Id,
    was_open: bool,
    open: &mut bool,
    busy: bool,
) -> bool {
    let mut confirmed = false;
    let modal = crate::common::dialog(ui.ctx(), id).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(lang.pick("Start over", "Repartir de zéro", "Empezar de nuevo"));
        ui.bounded_scope(builder, |ui| {
            ui.set_width(380.0);
            crate::common::dialog_title(
                ui,
                lang.pick("Start over?", "Repartir de zéro ?", "¿Empezar de nuevo?"),
            );
            description(ui, start_over_facts(lang));
            ui.add_space(SPACE_8);
            description(
                ui,
                lang.pick(
                    "Closing the old workspace on the server can't be undone.",
                    "Fermer l'ancien espace de travail sur le serveur est irréversible.",
                    "Cerrar el espacio de trabajo anterior en el servidor no se puede deshacer.",
                ),
            );
            let pressed = crate::common::dialog_footer(
                ui,
                vec![
                    Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                    Btn::new(lang.pick("Start over", "Repartir de zéro", "Empezar de nuevo"))
                        .variant(Variant::Destructive)
                        .enabled(!busy),
                ],
            );
            if !was_open {
                pressed[0].request_focus();
            }
            if pressed[1].clicked() {
                confirmed = true;
                *open = false;
            }
            if pressed[0].clicked() {
                *open = false;
            }
        });
    });
    // Escape closes this question, not the Settings under it.
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    if modal.should_close() {
        *open = false;
    }
    confirmed
}

/// A card that holds one button, whose label says what a heading would.
/// Whether it was clicked.
fn lone_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let clicked = section_card(ui.ctx())
        .inner_margin(margin(SPACE_16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            primary_button(ui, label, enabled).clicked()
        })
        .inner;
    ui.add_space(SPACE_24);
    clicked
}

/// Compact spinner throttled to ~20 FPS so indeterminate sync states don't
/// re-render the window behind Settings at full display refresh rate.
fn throttled_spinner(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
    let color = Palette::of(ui.ctx()).muted_foreground;
    paint_spinner_every(ui, rect, color, std::time::Duration::from_millis(50));
}

/// A thin full-width bar filled as far as the current sync burst came.
fn sync_progress_bar(ui: &mut Ui, fraction: f32, label: &str) {
    let palette = Palette::of(ui.ctx());
    let share = fraction.clamp(0.0, 1.0);
    let (bar, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), SPACE_4), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_numeric_value(f64::from(share * 100.0).round());
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
    });
    let radius = SPACE_4 / 2.0;
    ui.painter().rect_filled(bar, radius, palette.border);
    let filled = egui::Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height()));
    if filled.width() > 0.0 {
        ui.painter().rect_filled(filled, radius, palette.primary);
    }
}

/// Draws the Sync section.
pub(crate) fn section(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let screen = app.folder_sync();
    let mut actions = Vec::new();
    let confirm_id = ui.make_persistent_id("folder-sync-set-up-again");
    let was_confirming = ui.data(|data| data.get_temp::<bool>(confirm_id).unwrap_or(false));
    let mut confirm = was_confirming;
    let turn_off_id = ui.make_persistent_id("folder-sync-turn-off");
    let was_turn_off = ui.data(|data| data.get_temp::<bool>(turn_off_id).unwrap_or(false));
    let mut turn_off = was_turn_off;
    let mut sign_in = false;
    let storage_in_account = screen.can_set_up_again
        && matches!(app.account().phase, AccountPhase::SignedIn(view) if view.plan.is_some());
    let last_synced = app.last_synced(&screen);
    // While sync runs or is paused, its status line says what went wrong.
    let has_status = matches!(screen.phase, FolderSyncPhase::On | FolderSyncPhase::Paused)
        && screen.ended.is_none();
    if let Some(error) = &screen.last_error
        && !has_status
    {
        alert(ui, error);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            throttled_spinner(ui);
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
                && Btn::new(lang.pick("Start over", "Repartir de zéro", "Empezar de nuevo"))
                    .variant(Variant::Destructive)
                    .enabled(!screen.busy)
                    .show(ui)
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
                        "Sign in to turn on sync.",
                        "Connectez-vous pour activer la synchronisation.",
                        "Inicia sesión para activar la sincronización.",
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
            let mut turned_on = false;
            if screen.deleted {
                group(ui, lang.pick("Status", "État", "Estado"), |ui| {
                    ui.label(lang.pick(
                        "Synced copy deleted.",
                        "Copie synchronisée supprimée.",
                        "Copia sincronizada eliminada.",
                    ));
                    turned_on = primary_button(ui, turn_on, !screen.busy).clicked();
                });
            } else {
                turned_on = lone_button(ui, turn_on, !screen.busy);
            }
            if turned_on {
                actions.push(FolderSyncAction::TurnOn);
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
                list_group(ui, &title, |ui| {
                    for (index, conflict) in screen.conflicts.iter().enumerate() {
                        if index > 0 {
                            crate::common::settings_divider(ui);
                        }
                        let line = match lang {
                            Lang::En => format!("{} has two versions.", conflict.path),
                            Lang::Fr => format!("{} a deux versions.", conflict.path),
                            Lang::Es => {
                                format!("{} tiene dos versiones.", conflict.path)
                            }
                        };
                        crate::common::settings_row(ui, |ui| {
                            ui.label(line);
                        });
                        for branch in &conflict.branches {
                            crate::common::settings_divider(ui);
                            crate::common::settings_row(ui, |ui| {
                                if version_row(ui, branch, lang) {
                                    actions.push(FolderSyncAction::Choose {
                                        rid: conflict.rid,
                                        key: branch.key,
                                    });
                                }
                            });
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
                                            shown: held.shown.clone(),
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
                    lang.pick("Other versions", "Autres versions", "Otras versiones"),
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
            // Account shows your plan's storage. Someone without a plan there,
            // as a member or on your own server, sees the workspace's here.
            let usage = screen.usage.filter(|_| !storage_in_account);
            group(ui, lang.pick("Status", "État", "Estado"), |ui| {
                let line = screen.standing_in(lang);
                match screen.standing() {
                    Standing::Problem => {
                        ui.label(
                            egui::RichText::new(&line).color(Palette::of(ui.ctx()).destructive),
                        );
                    }
                    Standing::Syncing => {
                        let fraction = screen.progress.as_ref().and_then(SyncProgress::fraction);
                        if let Some(fraction) = fraction {
                            ui.label(&line);
                            sync_progress_bar(ui, fraction, &line);
                        } else {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                throttled_spinner(ui);
                                ui.label(&line);
                            });
                        }
                        if let Some(detail) =
                            screen.progress.as_ref().and_then(|p| p.detail_in(lang))
                        {
                            description(ui, &detail);
                        }
                    }
                    Standing::Paused | Standing::Waiting | Standing::UpToDate => {
                        ui.label(line);
                    }
                }
                if let Some(last) = &last_synced {
                    description(ui, last);
                }
                if let Some(usage) = usage {
                    ui.label(usage.line_in(lang));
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
                        turn_off = true;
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
        }
        // The restore notice above offers the way back.
        FolderSyncPhase::AccountLost => {}
        FolderSyncPhase::NotConnected => {
            let connect = lang.pick(
                "Connect this folder",
                "Connecter ce dossier",
                "Conectar esta carpeta",
            );
            if lone_button(ui, connect, !screen.busy) {
                actions.push(FolderSyncAction::Connect);
            }
        }
    }
    if confirm
        && start_over_dialog(
            ui,
            lang,
            egui::Id::unique("sync-set-up-again"),
            was_confirming,
            &mut confirm,
            screen.busy,
        )
    {
        actions.push(FolderSyncAction::SetUpAgain);
    }
    if turn_off {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("sync-turn-off"))
            .show(ui.ctx(), |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(lang.pick(
                        "Turn off sync",
                        "Désactiver la synchronisation",
                        "Desactivar la sincronización",
                    ));
                ui.bounded_scope(builder, |ui| {
                    let delete = screen.can_delete_remote && !screen.deleted;
                    ui.set_width(if delete { 520.0 } else { 380.0 });
                    crate::common::dialog_title(
                        ui,
                        lang.pick(
                            "Turn off sync?",
                            "Désactiver la synchronisation ?",
                            "¿Desactivar la sincronización?",
                        ),
                    );
                    ui.add_space(SPACE_16);
                    let this_computer = lang.pick(
                        "This computer only",
                        "Cet ordinateur uniquement",
                        "Solo este equipo",
                    );
                    let this_computer_help = lang.pick(
                        "Stops syncing here. The server copy stays.",
                        "Arrête la synchronisation ici. La copie sur le serveur reste.",
                        "Detiene la sincronización aquí. La copia del servidor se queda.",
                    );
                    let delete_label = lang.pick(
                        "Delete synced copy",
                        "Supprimer la copie synchronisée",
                        "Eliminar copia sincronizada",
                    );
                    let delete_help = lang.pick(
                        "Stops syncing on every device. Your files stay. This can't be undone.",
                        "Arrête la synchronisation sur tous les appareils. Vos fichiers restent. Cette action est irréversible.",
                        "Detiene la sincronización en todos los dispositivos. Tus archivos se conservan. No se puede deshacer.",
                    );
                    let option = |ui: &mut Ui, label: &str, help: &str, variant: Variant| -> bool {
                        let width = ui.available_width();
                        let clicked = Btn::new(label)
                            .variant(variant)
                            .width(width)
                            .centered()
                            .enabled(!screen.busy)
                            .show(ui)
                            .clicked();
                        description(ui, help);
                        clicked
                    };
                    let mut chosen = None;
                    if delete {
                        ui.columns(2, |columns| {
                            if option(
                                &mut columns[0],
                                this_computer,
                                this_computer_help,
                                Variant::Outline,
                            ) {
                                chosen = Some(FolderSyncAction::TurnOff);
                            }
                            if option(
                                &mut columns[1],
                                delete_label,
                                delete_help,
                                Variant::Destructive,
                            ) {
                                chosen = Some(FolderSyncAction::DeleteSyncedCopy);
                            }
                        });
                    } else if option(ui, this_computer, this_computer_help, Variant::Outline) {
                        chosen = Some(FolderSyncAction::TurnOff);
                    }
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))],
                    );
                    if !was_turn_off {
                        pressed[0].request_focus();
                    }
                    if pressed[0].clicked() {
                        turn_off = false;
                    }
                    if let Some(action) = chosen {
                        actions.push(action);
                        turn_off = false;
                    }
                });
            });
        // Escape closes this question, not the Settings under it.
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            turn_off = false;
        }
    }
    if confirm {
        ui.data_mut(|data| data.insert_temp(confirm_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(confirm_id));
    }
    if turn_off {
        ui.data_mut(|data| data.insert_temp(turn_off_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(turn_off_id));
    }
    for action in actions {
        app.folder_sync_action(action);
    }
    if sign_in {
        crate::account::start_sign_in(app);
    }
}
