//! The Sync section of Settings (docs/workspace-format/sync-v2.md §15,
//! §16): whether the open workspace syncs, whether sync runs or you paused
//! it, the changes waiting to upload, the conflicts waiting for you, the
//! last error and the last successful sync, with Pause and Resume. It draws
//! what `app-core`'s folder sync screen holds and hands each choice to it.

use app_core::App;
use app_core::folder_sync::{FolderSyncAction, FolderSyncPhase, HeldChoice};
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

fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_group(ui, title, add);
}

fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// How many changes wait, in words.
pub(crate) fn pending_text(pending: usize) -> String {
    match pending {
        0 => "Up to date".to_owned(),
        1 => "1 change to upload".to_owned(),
        n => format!("{n} changes to upload"),
    }
}

/// How many changes wait for space, in words.
pub(crate) fn waiting_text(waiting: usize) -> String {
    match waiting {
        1 => "1 change waits for space".to_owned(),
        n => format!("{n} changes wait for space"),
    }
}

/// How many people, in words.
fn people_text(people: usize) -> String {
    match people {
        1 => "1 person in this workspace".to_owned(),
        n => format!("{n} people in this workspace"),
    }
}

/// The button that asks to set a workspace up again, for an owner of a
/// running workspace: a member's device may be the only one that found a
/// loss, so the owner's own device can start over without a stop of its
/// own (§14). Returns whether you pressed it.
fn set_up_again(ui: &mut Ui, busy: bool) -> bool {
    let mut asked = false;
    group(ui, "Start this workspace over", |ui| {
        ui.label(
            "If the server lost part of this workspace, start it over from this folder. You invite members again, and restricted folders, share links and history reset.",
        );
        asked = primary_button(ui, "Set up sync again", !busy).clicked();
    });
    asked
}

/// Draws the Sync section.
pub(crate) fn section(ui: &mut Ui, app: &mut App) {
    let screen = app.folder_sync();
    let mut actions = Vec::new();
    let confirm_id = ui.make_persistent_id("folder-sync-set-up-again");
    let was_confirming = ui.data(|data| data.get_temp::<bool>(confirm_id).unwrap_or(false));
    let mut confirm = was_confirming;
    let delete_confirm_id = ui.make_persistent_id("folder-sync-delete-synced-copy");
    let mut delete_confirm =
        ui.data(|data| data.get_temp::<bool>(delete_confirm_id).unwrap_or(false));
    let mut focus_delete_cancel = false;
    if let Some(error) = &screen.last_error {
        alert(ui, error);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(
                ui,
                if screen.deleting_synced_copy {
                    "Deleting synced copy…"
                } else {
                    "Working…"
                },
            );
        });
    }
    if let Some(notice) = &screen.restore {
        alert(ui, &notice.line);
        if !notice.written_again.is_empty() {
            group(ui, "Files this computer wrote again", |ui| {
                for path in &notice.written_again {
                    ui.label(path);
                }
            });
        }
        if !notice.to_review.is_empty() {
            group(ui, "Files to review after the restore", |ui| {
                for path in &notice.to_review {
                    ui.label(path);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            if notice.reset_devices && primary_button(ui, "Reset devices", !screen.busy).clicked() {
                actions.push(FolderSyncAction::ResetDevices);
            }
            if notice.set_up_again
                && primary_button(ui, "Set up sync again", !screen.busy).clicked()
            {
                confirm = true;
            }
            if !notice.reset_devices
                && !notice.set_up_again
                && btn(ui, "Dismiss", Variant::Outline, true)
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
                    ui.label("Sync is end-to-end encrypted. Sign in to turn it on.");
                });
            ui.add_space(SPACE_24);
        }
        FolderSyncPhase::Unreachable => {
            section_card(ui.ctx())
                .inner_margin(margin(SPACE_16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("Can\u{2019}t reach the sync server. Noura keeps trying.");
                });
            ui.add_space(SPACE_24);
        }
        FolderSyncPhase::Off => {
            if !screen.on_account.is_empty() {
                group(ui, "Download a workspace here", |ui| {
                    for (workspace, name) in &screen.on_account {
                        let button = format!("Download {name}");
                        if primary_button(ui, &button, !screen.busy).clicked() {
                            actions.push(FolderSyncAction::DownloadHere(*workspace));
                        }
                    }
                });
            }
            group(ui, "Status", |ui| {
                if screen.deleted {
                    ui.label("Synced copy deleted.");
                } else {
                    ui.label("This workspace doesn\u{2019}t sync.");
                }
                let turn_on = if screen.deleted || !screen.on_account.is_empty() {
                    "Start a new workspace"
                } else {
                    "Turn on sync"
                };
                if primary_button(ui, turn_on, !screen.busy).clicked() {
                    actions.push(FolderSyncAction::TurnOn);
                }
            });
            if screen.can_delete_remote && !screen.deleted {
                group(ui, "Synced copy", |ui| {
                    if btn(ui, "Delete synced copy", Variant::Destructive, !screen.busy) {
                        delete_confirm = true;
                        focus_delete_cancel = true;
                    }
                });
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
                    "A device left your account. Your changes wait until the workspace changes its key.",
                );
            }
            if screen.removal_over_limit {
                alert(
                    ui,
                    "A device left, but this workspace has 512 devices, its limit. That device reads new changes until someone leaves.",
                );
            }
            let syncing = !paused
                && screen.last_error.is_none()
                && (screen.last_success.is_none()
                    || (screen.pending > 0
                        && screen.waiting_for_space == 0
                        && screen.over_plan.is_none()));
            group(ui, "Status", |ui| {
                ui.label(if paused {
                    "Sync is paused"
                } else {
                    "Sync is on"
                });
                if syncing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        description(ui, "Syncing…");
                    });
                } else if let Some(when) = &screen.last_success {
                    ui.label(format!("Last synced {when}"));
                } else {
                    description(ui, "Not synced yet");
                }
                if screen.pending > 0 && screen.waiting_for_space == 0 {
                    ui.label(pending_text(screen.pending));
                }
                if screen.waiting_for_space > 0 {
                    ui.label(waiting_text(screen.waiting_for_space));
                }
                if screen.last_success.is_some()
                    && screen.pending == 0
                    && screen.waiting_for_space == 0
                {
                    ui.label(pending_text(0));
                }
                if let Some(usage) = &screen.usage {
                    ui.label(usage);
                }
                if screen.over_quota {
                    ui.label("Workspace full. New changes wait until you delete files.");
                }
                if let Some(line) = &screen.over_plan {
                    ui.label(line);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if paused {
                        if btn(ui, "Resume sync", Variant::Default, true) {
                            actions.push(FolderSyncAction::Resume);
                        }
                    } else if btn(ui, "Pause sync", Variant::Outline, true) {
                        actions.push(FolderSyncAction::Pause);
                    }
                    if btn(ui, "Turn off sync", Variant::Destructive, true) {
                        actions.push(FolderSyncAction::TurnOff);
                    }
                });
            });
            if !screen.conflicts.is_empty() {
                let title = match screen.conflicts.len() {
                    1 => "1 conflict".to_owned(),
                    n => format!("{n} conflicts"),
                };
                group(ui, &title, |ui| {
                    for (index, conflict) in screen.conflicts.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        ui.label(format!("{} has two versions. Keep:", conflict.path));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            for branch in &conflict.branches {
                                if btn(ui, &branch.label, Variant::Outline, true) {
                                    actions.push(FolderSyncAction::Choose {
                                        rid: conflict.rid,
                                        key: branch.key,
                                    });
                                }
                            }
                        });
                    }
                });
            }
            if !screen.stopped_notes.is_empty() {
                group(ui, "Notes waiting for you", |ui| {
                    for (index, note) in screen.stopped_notes.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        ui.label(if note.outside {
                            format!(
                                "A rename took {} outside its shared folder, so its file stays where it is.",
                                note.path
                            )
                        } else {
                            format!(
                                "A collaborator\u{2019}s edit stopped {} from merging on this computer.",
                                note.path
                            )
                        });
                        if btn(ui, "Keep good version", Variant::Outline, true) {
                            actions.push(FolderSyncAction::KeepLastGood(note.rid));
                        }
                    }
                });
            }
            if !screen.text_reviews.is_empty() {
                group(ui, "Edits left out of notes", |ui| {
                    for line in &screen.text_reviews {
                        ui.label(line);
                    }
                });
            }
            if !screen.held.is_empty() {
                group(ui, "Versions to check", |ui| {
                    for (index, held) in screen.held.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        ui.label(format!("{} differs from the synced version:", held.path));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            for (label, choice) in [
                                ("Keep synced", HeldChoice::KeepLive),
                                ("Keep local", HeldChoice::KeepMine),
                                ("Keep both", HeldChoice::KeepBoth),
                            ] {
                                if btn(ui, label, Variant::Outline, true) {
                                    actions.push(FolderSyncAction::KeepHeld {
                                        rid: held.rid,
                                        choice,
                                    });
                                }
                            }
                        });
                    }
                });
            }
            if !screen.held_roots.is_empty() {
                group(ui, "Folders waiting for you", |ui| {
                    for (index, root) in screen.held_roots.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        let folder = if root.folder.is_empty() {
                            "The workspace folder"
                        } else {
                            root.folder.as_str()
                        };
                        ui.label(format!(
                            "{folder} has a .noura-domain file. Syncing its files shows them to {}:",
                            people_text(root.people)
                        ));
                        for file in &root.files {
                            ui.label(file);
                        }
                        if btn(
                            ui,
                            &format!("Sync the files in {folder}"),
                            Variant::Default,
                            true,
                        ) {
                            actions.push(FolderSyncAction::ConfirmFolder(root.folder.clone()));
                        }
                        if let Some(domain) = root.restore
                            && btn(
                                ui,
                                &format!("Restore the .noura-domain file in {folder}"),
                                Variant::Outline,
                                true,
                            )
                        {
                            actions.push(FolderSyncAction::RestoreMarker(domain));
                        }
                    }
                });
            }
            if !screen.archived.is_empty() {
                group(ui, "Versions from an earlier sync", |ui| {
                    for (index, archived) in screen.archived.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        ui.label(&archived.path);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            if btn(ui, "Save copy", Variant::Outline, true) {
                                actions.push(FolderSyncAction::RestoreArchived(archived.index));
                            }
                            if btn(ui, "Discard", Variant::Ghost, true) {
                                actions.push(FolderSyncAction::DiscardArchived(archived.index));
                            }
                        });
                    }
                });
            }
            if !screen.deleted_away.is_empty() {
                group(
                    ui,
                    "Deleted on another device while this one was away",
                    |ui| {
                        for (index, path) in screen.deleted_away.iter().enumerate() {
                            if index > 0 {
                                ui.separator();
                            }
                            ui.label(path);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                if btn(ui, "Delete", Variant::Destructive, true) {
                                    actions
                                        .push(FolderSyncAction::ConfirmDeletedAway(path.clone()));
                                }
                                if btn(ui, "Keep", Variant::Outline, true) {
                                    actions.push(FolderSyncAction::KeepDeletedAway(path.clone()));
                                }
                            });
                        }
                    },
                );
            }
            if !screen.unreadable.is_empty() {
                group(ui, "Versions that couldn\u{2019}t be read", |ui| {
                    for line in &screen.unreadable {
                        ui.label(line);
                    }
                });
            }
            if !screen.skipped.is_empty() {
                group(ui, "Files sync leaves out", |ui| {
                    for line in &screen.skipped {
                        ui.label(line);
                    }
                });
            }
            if screen.can_delete_remote && !screen.deleted {
                group(ui, "Synced copy", |ui| {
                    if btn(ui, "Delete synced copy", Variant::Destructive, !screen.busy) {
                        delete_confirm = true;
                        focus_delete_cancel = true;
                    }
                });
            }
            if screen.can_set_up_again && set_up_again(ui, screen.busy) {
                confirm = true;
            }
        }
        // The restore notice above offers the way back.
        FolderSyncPhase::AccountLost => {}
        FolderSyncPhase::NotConnected => {
            group(ui, "Connect this folder", |ui| {
                ui.label(
                    "This folder copies a synced folder. Noura checks each file before it uploads anything.",
                );
                if primary_button(ui, "Connect this folder", !screen.busy).clicked() {
                    actions.push(FolderSyncAction::Connect);
                }
            });
        }
    }
    if confirm {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("sync-set-up-again")).show(
            ui.ctx(),
            |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label("Set up sync again");
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(ui, "Set up sync again?");
                    description(
                        ui,
                        "Closes sync on the server for all members. Their local files stay.",
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new("Cancel"),
                            Btn::new("Reset sync")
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
                    .accessibility_label("Delete synced copy");
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(ui, "Delete synced copy?");
                    description(
                        ui,
                        "This removes the workspace from Noura\u{2019}s servers and stops syncing it on every device. Files on your devices stay.",
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new("Cancel"),
                            Btn::new("Delete synced copy")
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
