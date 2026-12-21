//! The Sync account section of Settings: the server address, signing in
//! through your browser, approving a new device, your devices, removing
//! one, the recovery kit and signing out (docs/workspace-format/sync-v2.md
//! §7, §10, §12). It draws what `app-core`'s account screen holds and hands
//! each choice to it.

use std::path::{Path, PathBuf};

use app_core::App;
use app_core::account::{
    AccountAction, AccountPhase, AccountScreen, Id, InvitationStage, InvitationView, RecoveryView,
    SIGN_IN_AGAIN, SignedInView,
};
use app_core::sync::recovery::KIT_WARNING;
use egui::{RichText, TextEdit, Ui, UiBuilder, accesskit::Role};

use crate::FolderPicker;
use crate::common::{Btn, NodeBounds, Size, Variant, description, field_label, primary_button};
use crate::theme::LARGE_TITLE_SIZE;
use crate::theme::SPACE_8;

/// What the section remembers between frames.
#[derive(Default)]
pub(crate) struct AccountView {
    /// The address being typed, once you start typing.
    server: Option<String>,
    /// The recovery kit file and secret being typed.
    kit_path: String,
    kit_secret: String,
    /// The invitation link being pasted.
    invitation_link: String,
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

/// Draws the Sync account section.
pub(crate) fn section(
    ui: &mut Ui,
    app: &mut App,
    view: &mut AccountView,
    picker: &mut dyn FolderPicker,
) {
    let screen = app.account();
    let mut actions = Vec::new();
    if let Some(problem) = &screen.problem
        && problem != SIGN_IN_AGAIN
    {
        alert(ui, problem);
    }
    if screen.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            description(ui, "Working…");
        });
    }
    let mut download = None;
    let mut download_listed = None;
    if let Some(invitation) = &screen.invitation {
        download = invitation_group(ui, &screen, invitation, &mut actions, picker);
    }
    match &screen.phase {
        AccountPhase::SignedOut => signed_out(ui, &screen, view, &mut actions),
        AccountPhase::SigningIn { user_code } => {
            group(ui, "Signing in", |ui| {
                ui.label("Confirm this code in your browser:");
                code(ui, user_code);
                if btn(ui, "Cancel", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelSignIn);
                }
            });
        }
        AccountPhase::WaitingForApproval {
            code: shown,
            confirmed,
            ..
        } => {
            group(ui, "Approve this computer", |ui| {
                ui.label("Approve this computer from another device, in Settings > Account.");
                match shown {
                    None => {
                        description(ui, "Waiting for your other device.");
                    }
                    Some(shown) => {
                        ui.label("Compare with the code on your other device:");
                        code(ui, shown);
                        if *confirmed {
                            description(ui, "Waiting for your other device to finish.");
                        } else if btn(ui, "Codes match", Variant::Default, true) {
                            actions.push(AccountAction::ConfirmCode);
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(ui, "Cancel", Variant::Outline, true) {
                        actions.push(AccountAction::CancelSignIn);
                    }
                });
                ui.separator();
                description(ui, "Lost every device and your recovery kit?");
                if btn(ui, "Reset devices", Variant::Destructive, true) {
                    actions.push(AccountAction::StartReset);
                }
            });
        }
        AccountPhase::ResetCode => {
            group(ui, "Reset your devices", |ui| {
                ui.label("Enter the code we emailed you. It expires in 10 minutes.");
                let id = ui.make_persistent_id("reset-code");
                let mut typed: String = ui.data_mut(|data| data.get_temp(id).unwrap_or_default());
                ui.add(TextEdit::singleline(&mut typed).hint_text("Reset code"))
                    .accessible_name("Reset code");
                ui.data_mut(|data| data.insert_temp(id, typed.clone()));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let ready = !typed.trim().is_empty();
                    if btn(ui, "Reset devices", Variant::Destructive, ready) {
                        actions.push(AccountAction::ConfirmReset(typed.clone()));
                    }
                    if btn(ui, "Cancel", Variant::Ghost, true) {
                        actions.push(AccountAction::CancelSignIn);
                    }
                });
            });
        }
        AccountPhase::KitLost => {
            group(ui, "This kit can\u{2019}t recover your account", |ui| {
                ui.label("The server backup doesn\u{2019}t include your kit\u{2019}s devices. Reset your devices to continue.");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(ui, "Reset devices", Variant::Default, !screen.busy) {
                        actions.push(AccountAction::StartReset);
                    }
                    if btn(ui, "Cancel", Variant::Ghost, true) {
                        actions.push(AccountAction::CancelSignIn);
                    }
                });
            });
        }
        AccountPhase::ChainStopped => {
            group(ui, "Sync stopped for your account", |ui| {
                ui.label("The server\u{2019}s device list doesn\u{2019}t match this computer. Reset your devices to continue.");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(ui, "Reset devices", Variant::Default, !screen.busy) {
                        actions.push(AccountAction::StartReset);
                    }
                    if btn(ui, "Try again", Variant::Outline, !screen.busy) {
                        actions.push(AccountAction::Retry);
                    }
                });
            });
        }
        AccountPhase::Recovering(review) => recovering(ui, review, &mut actions),
        AccountPhase::SignedIn(signed_in) => {
            download_listed = workspaces_group(ui, &screen, signed_in, &mut actions, picker);
            signed_in_section(ui, &screen, signed_in, &mut actions, picker);
        }
        AccountPhase::Retired { .. } => {
            group(ui, "Your account\u{2019}s devices were reset", |ui| {
                ui.label("Someone with access to your email started a new device list, so this computer stopped syncing.");
                description(
                    ui,
                    "If that was you, sign in as a new device. If not, secure your email first.",
                );
                if btn(
                    ui,
                    "Sign in as a new device",
                    Variant::Default,
                    !screen.busy,
                ) {
                    actions.push(AccountAction::SignIn);
                }
            });
        }
        AccountPhase::Removed { .. } => {
            group(ui, "This computer was removed", |ui| {
                ui.label("Another of your devices removed this computer. It stopped syncing.");
                description(
                    ui,
                    "To sync again, sign in as a new device and approve it from another one.",
                );
                if btn(
                    ui,
                    "Sign in as a new device",
                    Variant::Default,
                    !screen.busy,
                ) {
                    actions.push(AccountAction::SignIn);
                }
            });
        }
    }
    if screen.invitation.is_none()
        && matches!(
            screen.phase,
            AccountPhase::SignedOut | AccountPhase::SignedIn(_)
        )
    {
        paste_invitation(ui, &screen, view, &mut actions);
    }
    for action in actions {
        app.account_action(action);
    }
    if let (Some(folder), Some(_)) = (download, &screen.invitation) {
        app.download_invited(folder);
    }
    if let Some((workspace, folder)) = download_listed {
        app.download_workspace(workspace, folder);
    }
}

/// Draws the account's workspaces. Returns the one you chose to download,
/// with its folder.
fn workspaces_group(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &SignedInView,
    actions: &mut Vec<AccountAction>,
    picker: &mut dyn FolderPicker,
) -> Option<(Id, PathBuf)> {
    if view.workspaces.is_empty() {
        return None;
    }
    let mut chosen = None;
    group(ui, "Your workspaces", |ui| {
        for (index, row) in view.workspaces.iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                ui.label(&row.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if view.downloading == Some(row.workspace) {
                        if btn(ui, "Cancel", Variant::Ghost, true) {
                            actions.push(AccountAction::CancelDownload);
                        }
                        description(ui, "Downloading\u{2026}");
                    } else if let Some(folder) = &row.folder {
                        description(ui, &format!("In {}", folder.display()));
                    } else if btn(
                        ui,
                        &format!("Download {}", row.name),
                        Variant::Outline,
                        !screen.busy && view.downloading.is_none(),
                    ) && let Some(folder) = picker.pick_folder("Choose an empty folder")
                    {
                        chosen = Some((row.workspace, folder));
                    }
                });
            });
        }
    });
    chosen
}

fn paste_invitation(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
) {
    group(ui, "Join a workspace", |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            let filled = !view.invitation_link.trim().is_empty();
            let button = Btn::new("Open link")
                .variant(Variant::Outline)
                .size(Size::Sm)
                .enabled(!screen.busy && filled);
            ui.add(
                TextEdit::singleline(&mut view.invitation_link)
                    .hint_text("https://sync.noura.app/invite/...")
                    .desired_width(button.room_before(ui)),
            )
            .accessible_name("Invitation link");
            if button.show(ui).clicked() {
                actions.push(AccountAction::OpenInvitation(std::mem::take(
                    &mut view.invitation_link,
                )));
            }
        });
    });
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

/// Draws the invitation you opened. Returns the folder you chose for the
/// workspace you joined.
fn invitation_group(
    ui: &mut Ui,
    screen: &AccountScreen,
    invitation: &InvitationView,
    actions: &mut Vec<AccountAction>,
    picker: &mut dyn FolderPicker,
) -> Option<PathBuf> {
    let mut chosen = None;
    let inviter = &invitation.inviter;
    group(ui, "Invitation", |ui| {
        ui.label(format!(
            "{inviter} invited you to {} as {}.",
            invitation.workspace,
            with_article(&invitation.role)
        ));
        match &invitation.stage {
            InvitationStage::Opened => {
                let signed_in = matches!(screen.phase, AccountPhase::SignedIn(_));
                let accept = if signed_in {
                    "Accept"
                } else {
                    "Sign in and accept"
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if btn(ui, accept, Variant::Default, !screen.busy) {
                        actions.push(AccountAction::AcceptInvitation);
                    }
                    if btn(ui, "Dismiss", Variant::Ghost, true) {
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
                        description(
                            ui,
                            &format!("Waiting for {inviter} to approve this computer."),
                        );
                    }
                    Some(shown) => {
                        ui.label(format!(
                            "Compare this code with {inviter} over a channel you trust:"
                        ));
                        code(ui, shown);
                        if *confirmed {
                            description(
                                ui,
                                &format!("Waiting for {inviter}\u{2019}s computer to finish."),
                            );
                        } else if btn(ui, "Codes match", Variant::Default, true) {
                            actions.push(AccountAction::ConfirmInvitationCode);
                        }
                    }
                }
                if btn(ui, "Cancel", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelInvitation);
                }
            }
            InvitationStage::Joined { downloading } => {
                if *downloading {
                    description(ui, "Downloading\u{2026}");
                    if btn(ui, "Cancel", Variant::Ghost, true) {
                        actions.push(AccountAction::CancelDownload);
                    }
                } else {
                    ui.label(
                        "You joined. Choose an empty folder, or the folder you synced before.",
                    );
                    if btn(ui, "Choose a folder", Variant::Default, !screen.busy) {
                        chosen = picker.pick_folder("Choose a folder for the workspace");
                    }
                }
            }
        }
    });
    chosen
}

fn signed_out(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &mut AccountView,
    actions: &mut Vec<AccountAction>,
) {
    group(ui, "Sign in", |ui| {
        field_label(ui, "Server address");
        let server = view.server.get_or_insert_with(|| screen.server.clone());
        let response = ui
            .add(
                TextEdit::singleline(server)
                    .hint_text("https://sync.noura.app")
                    .desired_width(320.0),
            )
            .accessible_name("Server address");
        if response.changed() {
            actions.push(AccountAction::SetServer(server.clone()));
        }
        if let Some(problem) = &screen.server_problem {
            alert(ui, problem);
        }
        if screen.problem.as_deref() == Some(SIGN_IN_AGAIN) {
            ui.label(SIGN_IN_AGAIN);
        }
        let ready = screen.server_problem.is_none() && !screen.server.trim().is_empty();
        if primary_button(ui, "Sign in with your browser", ready && !screen.busy).clicked() {
            actions.push(AccountAction::SignIn);
        }
    });
    if screen.can_retry {
        group(ui, "Connect again", |ui| {
            description(
                ui,
                if screen.reconnecting {
                    "Noura keeps trying the server."
                } else {
                    "This computer couldn\u{2019}t connect."
                },
            );
            if btn(ui, "Try again", Variant::Outline, !screen.busy) {
                actions.push(AccountAction::Retry);
            }
        });
    }
    group(ui, "Recover with a kit", |ui| {
        ui.add(
            TextEdit::singleline(&mut view.kit_path)
                .hint_text("Kit file path")
                .desired_width(320.0),
        )
        .accessible_name("Kit file");
        ui.add(
            TextEdit::singleline(&mut view.kit_secret)
                .password(true)
                .hint_text("Secret")
                .desired_width(320.0),
        )
        .accessible_name("Kit secret");
        let ready = !view.kit_path.trim().is_empty() && !view.kit_secret.trim().is_empty();
        if btn(ui, "Recover", Variant::Outline, ready && !screen.busy) {
            actions.push(AccountAction::Recover {
                path: PathBuf::from(view.kit_path.trim()),
                secret: std::mem::take(&mut view.kit_secret),
            });
        }
    });
}

fn recovering(ui: &mut Ui, review: &RecoveryView, actions: &mut Vec<AccountAction>) {
    group(ui, "Review your account", |ui| {
        ui.label("These changed since you exported the kit. Recover only if you recognize them.");
        if review.changes.is_empty() {
            description(ui, "Nothing changed.");
        }
        for change in &review.changes {
            ui.label(change);
        }
    });
    if !review.members.is_empty() {
        group(ui, "Workspaces your kit doesn\u{2019}t list", |ui| {
            ui.label("Recover only if you know every member:");
            for line in &review.members {
                ui.label(line);
            }
        });
    }
    if !review.unverified.is_empty() {
        group(ui, "Workspaces Noura couldn\u{2019}t check", |ui| {
            for line in &review.unverified {
                alert(ui, line);
            }
        });
    }
    group(ui, "Your other devices", |ui| {
        ui.label("Recovering removes these devices. Keep the ones you still hold.");
        for (device, label) in &review.devices {
            let mut keep = review.keep.contains(device);
            if ui.checkbox(&mut keep, format!("Keep {label}")).changed() {
                actions.push(AccountAction::ToggleKeep(*device));
            }
        }
        if primary_button(ui, "Recover", true).clicked() {
            actions.push(AccountAction::ConfirmRecovery);
        }
    });
}

/// What a reset asks of you: each workspace that has to accept it, and the
/// resets you can accept here (§7).
fn reset_groups(ui: &mut Ui, view: &SignedInView, actions: &mut Vec<AccountAction>) {
    if view.reset_fingerprint.is_some() {
        group(ui, "You reset your devices", |ui| {
            ui.label("Approve your other devices again and export a new kit.");
        });
    }
    if !view.reset_waits.is_empty() {
        group(ui, "Workspaces that have to accept the reset", |ui| {
            ui.label("An owner or admin of each one accepts it after comparing a code with you.");
            for (index, wait) in view.reset_waits.iter().enumerate() {
                ui.label(format!("Workspace {}", wait.workspace));
                match &wait.code {
                    None => {
                        description(ui, "Waiting for an owner or admin.");
                    }
                    Some(shown) => {
                        code(ui, shown);
                        if wait.confirmed {
                            description(ui, "Waiting for them to finish.");
                        } else if btn(ui, "Codes match", Variant::Default, true) {
                            actions.push(AccountAction::ConfirmResetWait(index));
                        }
                    }
                }
                if wait.set_up_again {
                    description(
                        ui,
                        "No other owner or admin? Start the workspace over from this folder. Members keep their files, and you invite them again.",
                    );
                    if btn(ui, "Set up sync again", Variant::Outline, true) {
                        actions.push(AccountAction::SetUpAfterReset(index));
                    }
                }
            }
        });
    }
    if let Some(approval) = &view.reset_approval {
        group(ui, "Accept this reset", |ui| {
            ui.label(format!("Approving {}.", approval.label()));
            match &approval.code {
                None => {
                    description(ui, "Waiting for their device.");
                }
                Some(shown) => {
                    ui.label("Compare this code with theirs over a channel you trust:");
                    code(ui, shown);
                    if btn(ui, "Codes match", Variant::Default, true) {
                        actions.push(AccountAction::ConfirmAcceptReset);
                    }
                }
            }
            if btn(ui, "Cancel", Variant::Ghost, true) {
                actions.push(AccountAction::CancelAcceptReset);
            }
        });
    } else if !view.reset_requests.is_empty() {
        group(ui, "Resets to accept", |ui| {
            for (index, request) in view.reset_requests.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    ui.label(request.label());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if btn(ui, "Accept", Variant::Outline, true) {
                            actions.push(AccountAction::AcceptReset(index));
                        }
                    });
                });
            }
        });
    }
}

/// Your plan, on a server that sells plans (§20): its name, storage, a
/// failed payment, the workspaces over it, and the browser pages that
/// change it.
fn plan_group(ui: &mut Ui, plan: &app_core::account::PlanView, actions: &mut Vec<AccountAction>) {
    group(ui, "Plan", |ui| {
        ui.label(RichText::new(&plan.name).strong());
        ui.label(&plan.usage);
        if plan.past_due {
            alert(
                ui,
                "Your last payment failed. Update your payment method in Manage billing.",
            );
        }
        for over in &plan.over_plan {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let button = Btn::new("Keep synced")
                    .variant(Variant::Outline)
                    .size(Size::Sm);
                let text_width = (ui.available_width() - button.measure(ui) - SPACE_8).max(0.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.add(
                            egui::Label::new(format!(
                                "{} is read-only. Its synced copy closes {}.",
                                over.name, over.closes
                            ))
                            .wrap(),
                        );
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
            if !plan.paid && primary_button(ui, "Upgrade", true).clicked() {
                actions.push(AccountAction::Upgrade);
            }
            if plan.paid && btn(ui, "Manage billing", Variant::Outline, true) {
                actions.push(AccountAction::ManageBilling);
            }
        });
    });
}

fn signed_in_section(
    ui: &mut Ui,
    screen: &AccountScreen,
    view: &SignedInView,
    actions: &mut Vec<AccountAction>,
    picker: &mut dyn FolderPicker,
) {
    group(ui, "Server", |ui| {
        ui.add(egui::Label::new(&screen.server).selectable(true));
    });
    if let Some(plan) = &view.plan {
        plan_group(ui, plan, actions);
    }
    reset_groups(ui, view, actions);
    for warning in &view.alerts {
        alert(ui, &warning.text);
        if let Some(device) = warning.end_sessions
            && btn(ui, "Sign out", Variant::Destructive, true)
        {
            actions.push(AccountAction::EndSessions(device));
        }
        if let Some(account) = warning.check_again
            && btn(ui, "Check again", Variant::Outline, true)
        {
            actions.push(AccountAction::CheckChainAgain(account));
        }
    }
    if !view.requests.is_empty() || view.approval.is_some() {
        group(ui, "New devices", |ui| match &view.approval {
            Some(approval) => {
                ui.label(format!("Approving {}.", approval.label()));
                match &approval.code {
                    None => {
                        description(ui, "Waiting for the new device\u{2019}s code\u{2026}");
                    }
                    Some(shown) => {
                        ui.label("Compare with the code on the new device:");
                        code(ui, shown);
                        if btn(ui, "Codes match", Variant::Default, true) {
                            actions.push(AccountAction::ConfirmApproval);
                        }
                    }
                }
                if btn(ui, "Cancel", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelApproval);
                }
            }
            None => {
                ui.label("Approve only a device you\u{2019}re signing in yourself.");
                for (index, request) in view.requests.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_8;
                        ui.label(request.label());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if btn(ui, "Approve", Variant::Default, true) {
                                actions.push(AccountAction::Approve(index));
                            }
                        });
                    });
                }
            }
        });
    }
    group(ui, "Devices", |ui| {
        for (index, device) in view.devices.iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                let has_action = !device.this_device && !device.removed;
                let label = if device.recovery { "Revoke" } else { "Remove" };
                let button = Btn::new(label).variant(Variant::Destructive).size(Size::Sm);
                let action_room = if has_action {
                    button.measure(ui) + SPACE_8
                } else {
                    0.0
                };
                let text_width = (ui.available_width() - action_room).max(0.0);
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.label(RichText::new(device.title()).strong());
                    description(ui, &device.how);
                });
                if has_action {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button.show(ui).clicked() {
                            actions.push(AccountAction::Remove(device.device));
                        }
                    });
                }
            });
        }
    });
    if let Some(removal) = &view.removal {
        group(ui, "Remove a device", |ui| {
            ui.label("Once removed, it can\u{2019}t read anything written after.");
            ui.label(RichText::new(&removal.label).strong());
            if !removal.with_it.is_empty() {
                ui.label("Devices it approved go too. Keep any you recognize:");
                for (device, label, keepable) in &removal.with_it {
                    let mut keep = removal.keep.contains(device);
                    if ui
                        .add_enabled(
                            *keepable,
                            egui::Checkbox::new(&mut keep, format!("Keep {label}")),
                        )
                        .changed()
                    {
                        actions.push(AccountAction::ToggleKeep(*device));
                    }
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                if btn(ui, "Remove", Variant::Destructive, true) {
                    actions.push(AccountAction::ConfirmRemove);
                }
                if btn(ui, "Cancel", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelRemove);
                }
            });
        });
    }
    if !view.removed_changes.is_empty() {
        group(ui, "Changes your removed devices made", |ui| {
            ui.label("Their workspace changes stay. Check each one:");
            for change in &view.removed_changes {
                ui.label(change);
            }
        });
    }
    if !view.added_members.is_empty() {
        group(ui, "Members added since your kit", |ui| {
            ui.label("These joined after you exported the kit. Check that you know each one:");
            for line in &view.added_members {
                ui.label(line);
            }
        });
    }
    if let Some(replacement) = &view.kit_replacement {
        group(ui, "Replace your recovery kit", |ui| {
            ui.label(
                "Your kit recovered these devices. A new kit removes them unless you keep them:",
            );
            for (device, label) in &replacement.devices {
                let mut keep = replacement.keep.contains(device);
                if ui.checkbox(&mut keep, format!("Keep {label}")).changed() {
                    actions.push(AccountAction::ToggleKeep(*device));
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                if btn(ui, "Export new kit", Variant::Default, !screen.busy) {
                    actions.push(AccountAction::ConfirmExportKit);
                }
                if btn(ui, "Keep current kit", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelExportKit);
                }
            });
        });
    }
    group(ui, "Recovery kit", |ui| match &view.kit {
        Some(kit) => {
            ui.label(format!("Saved your kit to {}.", kit.path.display()));
            ui.label("Write this secret down now. Noura won\u{2019}t show it again:");
            code(ui, kit.secret.as_str());
            if btn(ui, "I wrote it down", Variant::Default, true) {
                actions.push(AccountAction::DismissKit);
            }
        }
        None => {
            ui.label(KIT_WARNING);
            if view.offer_kit {
                description(ui, "Your devices changed. Export a new kit.");
            }
            if btn(ui, "Export recovery kit", Variant::Outline, true)
                && let Some(folder) = picker.pick_folder("Choose where to save the recovery kit")
            {
                actions.push(AccountAction::ExportKit(kit_file(&folder)));
            }
        }
    });
    group(ui, "Sign out", |ui| match &view.sign_out {
        Some(confirm) => {
            if confirm.last_device {
                alert(
                    ui,
                    "This is your last device. After you sign out, you need your recovery kit or a device reset to read synced data.",
                );
            }
            ui.label("Sync stops on this computer. Your files stay as they are.");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                if btn(ui, "Sign out", Variant::Destructive, true) {
                    actions.push(AccountAction::ConfirmSignOut);
                }
                if btn(ui, "Cancel", Variant::Ghost, true) {
                    actions.push(AccountAction::CancelSignOut);
                }
            });
        }
        None => {
            if btn(ui, "Sign out", Variant::Destructive, true) {
                actions.push(AccountAction::SignOut);
            }
        }
    });
    let delete_confirm_id = ui.make_persistent_id("account-delete-account-confirm");
    let was_confirming = ui.data(|data| data.get_temp::<bool>(delete_confirm_id).unwrap_or(false));
    let mut delete_confirm = was_confirming;
    group(ui, "Delete account", |ui| {
        if btn(ui, "Delete account", Variant::Destructive, !screen.busy) {
            delete_confirm = true;
        }
    });
    if delete_confirm {
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("account-delete-account"))
            .show(ui.ctx(), |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label("Delete account");
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(ui, "Delete account?");
                    description(
                        ui,
                        "This permanently deletes your cloud account and synced copies, while files on this computer stay intact.",
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new("Cancel"),
                            Btn::new("Delete account")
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
