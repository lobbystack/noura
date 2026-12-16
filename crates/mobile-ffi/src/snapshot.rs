//! Projections from `app-core` view state to the FFI's owned records.

use std::collections::HashMap;

use app_core::{
    App, Appearance as CoreAppearance, ConflictChoice, EntryKind as CoreEntryKind,
    LineWidth as CoreLineWidth, NoticeKind as CoreNoticeKind, PaletteItem, PluginRow,
    TextSize as CoreTextSize, UpdateCheck, WaitingKind as CoreWaitingKind,
};

use crate::types::*;
use app_core::account::AccountPhase;
use app_core::folder_sync::FolderSyncPhase;

/// Maps `app-core`'s opaque tab IDs to FFI IDs and back.
#[derive(Default)]
pub(crate) struct TabMap {
    next: u64,
    by_tab: HashMap<app_core::TabId, u64>,
    by_ffi: HashMap<u64, app_core::TabId>,
}

impl TabMap {
    pub(crate) fn id(&mut self, tab: app_core::TabId) -> u64 {
        if let Some(id) = self.by_tab.get(&tab) {
            return *id;
        }
        self.next += 1;
        let id = self.next;
        self.by_tab.insert(tab, id);
        self.by_ffi.insert(id, tab);
        id
    }

    pub(crate) fn resolve(&self, id: u64) -> Option<app_core::TabId> {
        self.by_ffi.get(&id).copied()
    }
}

pub(crate) fn platform_info(config: &MobileConfig) -> PlatformInfoSnapshot {
    PlatformInfoSnapshot {
        app_data_path: config.app_data_path.clone(),
        documents_path: config.documents_path.clone(),
        platform: config.platform,
        locale: config.locale.clone(),
        time_zone: config.time_zone.clone(),
        app_version: app_core::VERSION.to_owned(),
        license: app_core::LICENSE.to_owned(),
    }
}

pub(crate) fn screen(app: &App) -> (ScreenKind, Option<String>) {
    match app.screen() {
        app_core::Screen::Loading => (ScreenKind::Loading, None),
        app_core::Screen::Chooser { problem } => (ScreenKind::Chooser, problem.clone()),
        app_core::Screen::Workspace => (ScreenKind::Workspace, None),
    }
}

pub(crate) fn workspace(app: &App) -> Option<WorkspaceSnapshot> {
    let workspace = app.workspace()?;
    Some(WorkspaceSnapshot {
        id: workspace.id().to_owned(),
        name: workspace.name(),
        root: workspace.root().to_owned(),
        mark_initial: workspace.mark().initial,
    })
}

pub(crate) fn recents(app: &App) -> Vec<RecentWorkspaceSnapshot> {
    app.recents()
        .iter()
        .map(|recent| RecentWorkspaceSnapshot {
            workspace_id: recent.workspace_id.clone(),
            name: recent.name.clone(),
            path: recent.path.clone(),
        })
        .collect()
}

pub(crate) fn preferences(app: &App) -> PreferencesSnapshot {
    let prefs = app.preferences();
    PreferencesSnapshot {
        appearance: match prefs.appearance {
            CoreAppearance::Light => Appearance::Light,
            CoreAppearance::Dark => Appearance::Dark,
            CoreAppearance::MatchSystem => Appearance::MatchSystem,
        },
        text_size: match prefs.text_size {
            CoreTextSize::Small => TextSize::Small,
            CoreTextSize::Default => TextSize::Default,
            CoreTextSize::Large => TextSize::Large,
        },
        line_width: match prefs.line_width {
            CoreLineWidth::Narrow => LineWidth::Narrow,
            CoreLineWidth::Default => LineWidth::Default,
            CoreLineWidth::Full => LineWidth::Full,
        },
        zoom: u32::from(prefs.zoom),
        spell_check: prefs.spell_check,
        files_in_every_sidebar: prefs.files_in_every_sidebar,
    }
}

pub(crate) fn initial_state(app: &App, config: &MobileConfig) -> InitialState {
    let (screen, screen_problem) = screen(app);
    InitialState {
        platform: platform_info(config),
        screen,
        screen_problem,
        busy: app.is_busy(),
        current_workspace: workspace(app),
        recents: recents(app),
        preferences: preferences(app),
    }
}

pub(crate) fn notice(app: &App) -> Option<NoticeSnapshot> {
    app.notice().map(|notice| NoticeSnapshot {
        title: notice.title.clone(),
        message: notice.message.clone(),
        kind: match notice.kind {
            CoreNoticeKind::Problem => NoticeKind::Problem,
            CoreNoticeKind::Done => NoticeKind::Done,
        },
        remove_recent: notice.remove_recent.clone(),
        create_note_path: notice
            .create_note
            .as_ref()
            .map(|linked| linked.relative_path.clone()),
    })
}

pub(crate) fn file_tree(app: &App) -> FileTreeSnapshot {
    let mut rows = Vec::new();
    let mut focused_path = None;
    let mut focused_folder = None;
    if let Some(tree) = app.tree() {
        rows = tree
            .rows()
            .iter()
            .map(|row| FileTreeRowSnapshot {
                name: row.name.clone(),
                relative_path: row.relative_path.clone(),
                kind: match row.kind {
                    CoreEntryKind::Folder => EntryKind::Folder,
                    CoreEntryKind::File => EntryKind::File,
                },
                depth: u32::try_from(row.depth).unwrap_or(u32::MAX),
                expanded: row.expanded,
                not_downloaded: row.not_downloaded,
            })
            .collect();
        if let Some(index) = tree.focused()
            && let Some(row) = tree.rows().get(index)
        {
            focused_path = Some(row.relative_path.clone());
        }
        focused_folder = tree.focused_folder().map(str::to_owned);
    }
    FileTreeSnapshot {
        workspace: workspace(app),
        rows,
        focused_path,
        focused_folder,
        renaming: app.renaming().map(|rename| RenameSnapshot {
            relative_path: rename.relative_path.clone(),
            name: rename.name.clone(),
            problem: rename.problem.clone(),
        }),
        problems: app
            .problems()
            .iter()
            .map(|problem| ProblemSnapshot {
                code: problem.code.clone(),
                message: problem.message.clone(),
                paths: problem.paths.clone(),
                object_id: problem.object_id.clone(),
            })
            .collect(),
        is_listing: app.is_listing(),
    }
}

pub(crate) fn tab_snapshot(app: &App, tab: &app_core::Tab, id: u64) -> TabSnapshot {
    let active = app.active_tab().map(app_core::Tab::id) == Some(tab.id());
    let mut relative_path = None;
    let mut page_id = None;
    let mut object_id = None;
    match tab.content() {
        app_core::TabContent::File {
            file,
            object_id: object,
        } => {
            relative_path = Some(file.relative_path.clone());
            object_id = object.clone();
        }
        app_core::TabContent::Page { page_id: page, .. } => {
            page_id = Some(page.clone());
        }
    }
    TabSnapshot {
        id,
        title: tab.title().to_owned(),
        is_preview: tab.is_preview(),
        is_active: active,
        relative_path,
        page_id,
        object_id,
    }
}

pub(crate) fn tabs(app: &App, map: &mut TabMap) -> Vec<TabSnapshot> {
    app.tabs()
        .iter()
        .map(|tab| {
            let id = map.id(tab.id());
            tab_snapshot(app, tab, id)
        })
        .collect()
}

pub(crate) fn note(app: &App, id: u64, tab_id: app_core::TabId) -> Option<NoteSnapshot> {
    let session = app.note(tab_id)?;
    Some(NoteSnapshot {
        tab_id: id,
        relative_path: session.relative_path().to_owned(),
        name: session.name(),
        text: session.text().to_owned(),
        revision: session.revision().to_owned(),
        object_id: session.object_id().map(str::to_owned),
        object_type: session.object_type().map(str::to_owned),
        heading_repeats_name: session.heading_repeats_name(),
        shows_whole_file: session.shows_whole_file(),
        shows_source: session.shows_source(),
        broken_properties: session.broken_properties().map(str::to_owned),
        is_unsaved: session.is_unsaved(),
        is_saving: session.is_saving(),
        save_problem: session.save_problem().map(|problem| problem.reason.clone()),
        conflict: session.conflict().map(|conflict| NoteConflictSnapshot {
            file_text: conflict.file_text().to_owned(),
            is_reviewing: conflict.is_reviewing(),
            confirming: conflict.confirming().map(|choice| match choice {
                ConflictChoice::Mine => "mine".to_owned(),
                ConflictChoice::File => "file".to_owned(),
            }),
            problem: conflict.problem().map(str::to_owned),
        }),
        is_deleted: session.is_deleted(),
        restore_problem: session.restore_problem().map(str::to_owned),
        name_problem: session.name_problem().map(str::to_owned),
        is_text_mode: session.text_mode().is_some(),
    })
}

pub(crate) fn inbox(app: &App) -> InboxSnapshot {
    let frame = app.plugin_frame();
    let inbox = app.inbox(&frame);
    let now = jiff::Timestamp::now();
    InboxSnapshot {
        greeting: inbox.greeting.to_owned(),
        waiting: inbox
            .waiting
            .iter()
            .map(|item| WaitingItemSnapshot {
                id: item.id.clone(),
                orb_id: item.orb.id.clone(),
                orb_name: item.orb.name.clone(),
                run_id: item.run.as_ref().map(|run| run.run.clone()),
                run_title: item.run.as_ref().map(|run| run.title.clone()),
                since: item.since.to_string(),
                kind: match &item.kind {
                    CoreWaitingKind::Approval { .. } => WaitingKind::Approval,
                    CoreWaitingKind::Question { .. } => WaitingKind::Question,
                    CoreWaitingKind::Review { .. } => WaitingKind::Review,
                    CoreWaitingKind::Limit { .. } => WaitingKind::Limit,
                    CoreWaitingKind::BrowserWait { .. } => WaitingKind::BrowserWait,
                },
                line: item.line(),
                detail: item.detail(now),
            })
            .collect(),
        needs_attention: inbox
            .needs_attention
            .iter()
            .map(|attention| AttentionSnapshot {
                message: attention.message.clone(),
                links: attention
                    .links
                    .iter()
                    .map(|link| FileLinkSnapshot {
                        label: link.label.clone(),
                        relative_path: link.relative_path.clone(),
                        action: match link.action {
                            app_core::LinkAction::Open => LinkActionKind::Open,
                            app_core::LinkAction::Reveal => LinkActionKind::Reveal,
                        },
                    })
                    .collect(),
            })
            .collect(),
        sections: inbox
            .sections
            .iter()
            .map(|section| InboxSectionSnapshot {
                plugin_id: section.plugin_id.clone(),
                section_id: section.section_id.clone(),
                title: section.title.clone(),
                error: match section.content.as_ref() {
                    Ok(_) => None,
                    Err(error) => Some(error.clone()),
                },
            })
            .collect(),
        recent: inbox
            .recent
            .iter()
            .map(|note| RecentNoteSnapshot {
                title: note.title.clone(),
                relative_path: note.relative_path.clone(),
                shares_title: note.shares_title,
            })
            .collect(),
    }
}

pub(crate) fn plugin_row(row: &PluginRow) -> PluginSnapshot {
    let lines = |lines: &[app_core::CapabilityLine]| {
        lines
            .iter()
            .map(|line| CapabilityLineSnapshot {
                name: line.name.clone(),
                description: line.description.clone(),
            })
            .collect()
    };
    PluginSnapshot {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version.clone(),
        folder: row.folder.clone(),
        installed: row.installed,
        shipped: row.shipped,
        enabled: row.enabled,
        running: row.running,
        failed: row.failed,
        problem: row.problem.clone(),
        approved: lines(&row.approved),
        revoked: lines(&row.revoked),
        update: lines(&row.update),
        release: row.release.clone(),
        newer: row.newer.clone(),
        update_check: row.update_check.as_ref().map(|check| match check {
            UpdateCheck::Checking => UpdateCheckState::Checking,
            UpdateCheck::Newest(version) => UpdateCheckState::Newest {
                version: version.clone(),
            },
            UpdateCheck::Failed(message) => UpdateCheckState::Failed {
                message: message.clone(),
            },
        }),
    }
}

pub(crate) fn plugins(app: &App) -> Vec<PluginSnapshot> {
    app.plugins().iter().map(plugin_row).collect()
}

pub(crate) fn shipped_plugins(app: &App) -> Vec<ShippedPluginSnapshot> {
    let rows = app.plugins();
    app_core::SHIPPED_PLUGINS
        .iter()
        .map(|(id, name)| {
            let row = rows.iter().find(|row| row.id == *id);
            ShippedPluginSnapshot {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
                installed: row.is_some_and(|row| row.installed),
                enabled: row.is_some_and(|row| row.enabled),
                running: row.is_some_and(|row| row.running),
            }
        })
        .collect()
}

pub(crate) fn settings(app: &App) -> SettingsSnapshot {
    let sections = app
        .settings_sections()
        .into_iter()
        .flat_map(|(group, sections)| {
            let group = match group {
                app_core::SettingsGroup::ThisComputer => SettingsGroup::ThisComputer,
                app_core::SettingsGroup::Workspace => SettingsGroup::Workspace,
                app_core::SettingsGroup::App => SettingsGroup::App,
            };
            sections
                .into_iter()
                .map(move |section| SettingsSectionSnapshot {
                    id: section.id.clone(),
                    title: section.title.clone(),
                    group,
                    keywords: section.keywords.clone(),
                })
        })
        .collect();
    let (selected_section, query, plugin_details) = app.settings().map_or_else(
        || (None, String::new(), None),
        |settings| {
            (
                Some(settings.section.clone()),
                settings.query.clone(),
                settings.plugin_details.clone(),
            )
        },
    );
    let account = app.account();
    let account_summary = AccountSummary {
        phase: match &account.phase {
            AccountPhase::SignedOut => AccountPhaseKind::SignedOut,
            AccountPhase::SigningIn { .. } => AccountPhaseKind::SigningIn,
            AccountPhase::WaitingForApproval { .. } => AccountPhaseKind::WaitingForApproval,
            AccountPhase::Recovering(_) => AccountPhaseKind::Recovering,
            AccountPhase::SignedIn(_) => AccountPhaseKind::SignedIn,
            AccountPhase::ResetCode => AccountPhaseKind::ResetCode,
            AccountPhase::KitLost => AccountPhaseKind::KitLost,
            AccountPhase::ChainStopped => AccountPhaseKind::ChainStopped,
            AccountPhase::Removed { .. } => AccountPhaseKind::Removed,
            AccountPhase::Retired { .. } => AccountPhaseKind::Retired,
        },
        signed_in: matches!(account.phase, AccountPhase::SignedIn(_)),
        busy: account.busy,
        problem: account.problem,
    };
    let sync = app.folder_sync();
    let sync_summary = SyncSummary {
        phase: match sync.phase {
            FolderSyncPhase::Unavailable => SyncPhase::Unavailable,
            FolderSyncPhase::Off => SyncPhase::Off,
            FolderSyncPhase::On => SyncPhase::On,
            FolderSyncPhase::Paused => SyncPhase::Paused,
            FolderSyncPhase::Unreachable => SyncPhase::Unreachable,
            FolderSyncPhase::NotConnected => SyncPhase::NotConnected,
            FolderSyncPhase::AccountLost => SyncPhase::AccountLost,
        },
        pending: u32::try_from(sync.pending).unwrap_or(u32::MAX),
        has_conflicts: !sync.conflicts.is_empty(),
        last_error: sync.last_error,
        last_success: sync.last_success,
        busy: sync.busy,
    };
    SettingsSnapshot {
        sections,
        selected_section,
        query,
        plugin_details,
        preferences: preferences(app),
        account: account_summary,
        sync: sync_summary,
        version: app_core::VERSION.to_owned(),
        license: app_core::LICENSE.to_owned(),
        about_links: app_core::ABOUT_LINKS
            .iter()
            .map(|link| AboutLinkSnapshot {
                title: link.title.to_owned(),
                url: link.url.to_owned(),
            })
            .collect(),
    }
}

pub(crate) fn orbs() -> OrbsSnapshot {
    // TODO(Phase 3/4): `app-core`'s Orb listing and chat surface lives in
    // `app/orbs.rs`, which is compiled under `test-hooks` only at this
    // commit. Once the mobile kernel exposes it unconditionally, project
    // `App::orbs`, threads, chat runs and `App::send_to_orb` here. Waiting
    // items already reach the Inbox through `App::inbox`.
    OrbsSnapshot {
        available: false,
        reason: Some(
            "Orbs threads and messages are not exposed by the mobile kernel yet; planned for Phase 3/4."
                .to_owned(),
        ),
        orbs: Vec::new(),
        threads: Vec::new(),
        messages: Vec::new(),
    }
}

pub(crate) fn quick_open(app: &mut App, query: &str, limit: u32) -> Vec<QuickOpenMatchSnapshot> {
    app.open_palette(app_core::SearchScope::Names);
    app.set_palette_query(query);
    let matches = app
        .palette_results()
        .into_iter()
        .filter_map(|item| match item {
            PaletteItem::File(found) => Some(QuickOpenMatchSnapshot {
                name: found.name,
                folder: found.folder,
                relative_path: found.relative_path,
            }),
            _ => None,
        })
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .collect();
    app.close_palette();
    matches
}

pub(crate) fn app_snapshot(app: &App, config: &MobileConfig, map: &mut TabMap) -> AppSnapshot {
    let (screen, screen_problem) = screen(app);
    let tabs_list = tabs(app, map);
    let active_tab_id = tabs_list.iter().find(|tab| tab.is_active).map(|tab| tab.id);
    let active_note = app.active_tab().and_then(|tab| {
        let id = map.id(tab.id());
        note(app, id, tab.id())
    });
    AppSnapshot {
        platform: platform_info(config),
        screen,
        screen_problem,
        busy: app.is_busy(),
        workspace: workspace(app),
        recents: recents(app),
        tree: file_tree(app),
        tabs: tabs_list,
        active_tab_id,
        active_note,
        notice: notice(app),
        inbox: inbox(app),
        settings: settings(app),
        plugins: plugins(app),
        orbs: orbs(),
        preferences: preferences(app),
    }
}

fn account_device(device: &app_core::account::DeviceEntry) -> AccountDeviceSnapshot {
    AccountDeviceSnapshot {
        device: device.device.to_hex(),
        fingerprint: device.fingerprint.clone(),
        title: device.title().to_owned(),
        how: device.how.clone(),
        this_device: device.this_device,
        recovery: device.recovery,
        removed: device.removed,
    }
}

fn account_request(request: &app_core::account::RequestEntry) -> AccountRequestSnapshot {
    AccountRequestSnapshot {
        device: request.device.to_hex(),
        label: request.label(),
        fingerprint: request.fingerprint.clone(),
    }
}

fn account_approval(approval: &app_core::account::ApprovalView) -> AccountApprovalSnapshot {
    AccountApprovalSnapshot {
        device: approval.device.to_hex(),
        label: approval.label(),
        fingerprint: approval.fingerprint.clone(),
        code: approval.code.clone(),
    }
}

fn account_signed_in(view: &app_core::account::SignedInView) -> AccountSignedInSnapshot {
    AccountSignedInSnapshot {
        devices: view.devices.iter().map(account_device).collect(),
        alerts: view
            .alerts
            .iter()
            .map(|alert| AccountAlertSnapshot {
                text: alert.text.clone(),
                end_sessions: alert.end_sessions.map(|id| id.to_hex()),
                check_again: alert.check_again.map(|id| id.to_hex()),
            })
            .collect(),
        workspaces: view
            .workspaces
            .iter()
            .map(|workspace| AccountWorkspaceSnapshot {
                workspace: workspace.workspace.to_hex(),
                name: workspace.name.clone(),
                folder: workspace
                    .folder
                    .as_ref()
                    .map(|folder| folder.to_string_lossy().into_owned()),
            })
            .collect(),
        requests: view.requests.iter().map(account_request).collect(),
        approval: view.approval.as_ref().map(account_approval),
        removal: view.removal.as_ref().map(|removal| AccountRemovalSnapshot {
            target: removal.target.to_hex(),
            label: removal.label.clone(),
            with_it: removal
                .with_it
                .iter()
                .map(|(device, label, keepable)| AccountRemovalChoiceSnapshot {
                    device: device.to_hex(),
                    label: label.clone(),
                    keepable: *keepable,
                    keep: removal.keep.contains(device),
                })
                .collect(),
        }),
        sign_out: view
            .sign_out
            .as_ref()
            .map(|sign_out| AccountSignOutSnapshot {
                last_device: sign_out.last_device,
            }),
        kit: view.kit.as_ref().map(|kit| AccountKitSnapshot {
            path: kit.path.to_string_lossy().into_owned(),
            secret: kit.secret.to_string(),
        }),
        offer_kit: view.offer_kit,
        plan: view.plan.as_ref().map(|plan| AccountPlanSnapshot {
            name: plan.name.clone(),
            usage: plan.usage.clone(),
            past_due: plan.past_due,
            paid: plan.paid,
        }),
        reset_fingerprint: view.reset_fingerprint.clone(),
        reset_waits: view
            .reset_waits
            .iter()
            .map(|wait| AccountResetWaitSnapshot {
                workspace: wait.workspace.clone(),
                code: wait.code.clone(),
                confirmed: wait.confirmed,
                set_up_again: wait.set_up_again,
            })
            .collect(),
        reset_requests: view.reset_requests.iter().map(account_request).collect(),
        reset_approval: view.reset_approval.as_ref().map(account_approval),
        added_members: view.added_members.clone(),
        removed_changes: view.removed_changes.clone(),
    }
}

fn account_recovery(view: &app_core::account::RecoveryView) -> AccountRecoverySnapshot {
    AccountRecoverySnapshot {
        changes: view.changes.clone(),
        members: view.members.clone(),
        unverified: view.unverified.clone(),
        devices: view
            .devices
            .iter()
            .map(|(device, label)| AccountLabeledDeviceSnapshot {
                device: device.to_hex(),
                label: label.clone(),
            })
            .collect(),
    }
}

pub(crate) fn account_screen(app: &App) -> AccountSnapshot {
    let screen = app.account();
    let phase = match &screen.phase {
        AccountPhase::SignedOut => AccountPhaseSnapshot::SignedOut,
        AccountPhase::SigningIn { user_code } => AccountPhaseSnapshot::SigningIn {
            user_code: user_code.clone(),
        },
        AccountPhase::WaitingForApproval {
            fingerprint,
            code,
            confirmed,
        } => AccountPhaseSnapshot::WaitingForApproval {
            fingerprint: fingerprint.clone(),
            code: code.clone(),
            confirmed: *confirmed,
        },
        AccountPhase::Recovering(view) => AccountPhaseSnapshot::Recovering(account_recovery(view)),
        AccountPhase::SignedIn(view) => AccountPhaseSnapshot::SignedIn(account_signed_in(view)),
        AccountPhase::ResetCode => AccountPhaseSnapshot::ResetCode,
        AccountPhase::KitLost => AccountPhaseSnapshot::KitLost,
        AccountPhase::ChainStopped => AccountPhaseSnapshot::ChainStopped,
        AccountPhase::Removed { by } => AccountPhaseSnapshot::Removed { by: by.clone() },
        AccountPhase::Retired { fingerprint } => AccountPhaseSnapshot::Retired {
            fingerprint: fingerprint.clone(),
        },
    };
    let invitation = screen.invitation.as_ref().map(|invitation| {
        let mut snapshot = AccountInvitationSnapshot {
            workspace: invitation.workspace.clone(),
            inviter: invitation.inviter.clone(),
            role: invitation.role.clone(),
            stage: "opened".to_owned(),
            fingerprint: None,
            code: None,
            confirmed: false,
            downloading: None,
        };
        match &invitation.stage {
            app_core::account::InvitationStage::Opened => {}
            app_core::account::InvitationStage::Waiting {
                fingerprint,
                code,
                confirmed,
            } => {
                snapshot.stage = "waiting".to_owned();
                snapshot.fingerprint = Some(fingerprint.clone());
                snapshot.code = code.clone();
                snapshot.confirmed = *confirmed;
            }
            app_core::account::InvitationStage::Joined { downloading } => {
                snapshot.stage = "joined".to_owned();
                snapshot.downloading = Some(*downloading);
            }
        }
        snapshot
    });
    AccountSnapshot {
        server: screen.server,
        server_problem: screen.server_problem,
        phase,
        busy: screen.busy,
        problem: screen.problem,
        can_retry: screen.can_retry,
        reconnecting: screen.reconnecting,
        invitation,
    }
}

pub(crate) fn sync_screen(app: &App) -> SyncSnapshot {
    let screen = app.folder_sync();
    let phase = match screen.phase {
        FolderSyncPhase::Unavailable => SyncPhase::Unavailable,
        FolderSyncPhase::Off => SyncPhase::Off,
        FolderSyncPhase::On => SyncPhase::On,
        FolderSyncPhase::Paused => SyncPhase::Paused,
        FolderSyncPhase::Unreachable => SyncPhase::Unreachable,
        FolderSyncPhase::NotConnected => SyncPhase::NotConnected,
        FolderSyncPhase::AccountLost => SyncPhase::AccountLost,
    };
    SyncSnapshot {
        phase,
        pending: u32::try_from(screen.pending).unwrap_or(u32::MAX),
        conflicts: screen
            .conflicts
            .iter()
            .map(|conflict| SyncConflictSnapshot {
                rid: conflict.rid.to_hex(),
                path: conflict.path.clone(),
                branches: conflict
                    .branches
                    .iter()
                    .map(|branch| SyncConflictBranchSnapshot {
                        label: branch.label.clone(),
                        device: branch.key.device.to_hex(),
                        counter: branch.key.counter,
                    })
                    .collect(),
            })
            .collect(),
        stopped_notes: screen
            .stopped_notes
            .iter()
            .map(|note| SyncStoppedNoteSnapshot {
                rid: note.rid.to_hex(),
                path: note.path.clone(),
                outside: note.outside,
            })
            .collect(),
        text_reviews: screen.text_reviews.clone(),
        held: screen
            .held
            .iter()
            .map(|held| SyncHeldSnapshot {
                rid: held.rid.to_hex(),
                path: held.path.clone(),
            })
            .collect(),
        held_roots: screen
            .held_roots
            .iter()
            .map(|root| SyncHeldRootSnapshot {
                folder: root.folder.clone(),
                files: root.files.clone(),
                people: u32::try_from(root.people).unwrap_or(u32::MAX),
                restore: root.restore.map(|id| id.to_hex()),
            })
            .collect(),
        archived: screen
            .archived
            .iter()
            .map(|archived| SyncArchivedSnapshot {
                index: u32::try_from(archived.index).unwrap_or(u32::MAX),
                path: archived.path.clone(),
            })
            .collect(),
        unreadable: screen.unreadable.clone(),
        removal_hold: screen.removal_hold,
        removal_over_limit: screen.removal_over_limit,
        ended: screen.ended.clone(),
        skipped: screen.skipped.clone(),
        attention: screen.attention.clone(),
        usage: screen.usage.clone(),
        over_quota: screen.over_quota,
        over_plan: screen.over_plan.clone(),
        waiting_for_space: u32::try_from(screen.waiting_for_space).unwrap_or(u32::MAX),
        deleted_away: screen.deleted_away.clone(),
        restore: screen.restore.as_ref().map(|restore| SyncRestoreSnapshot {
            line: restore.line.clone(),
            reset_devices: restore.reset_devices,
            set_up_again: restore.set_up_again,
            written_again: restore.written_again.clone(),
            to_review: restore.to_review.clone(),
        }),
        can_set_up_again: screen.can_set_up_again,
        on_account: screen
            .on_account
            .iter()
            .map(|(workspace, name)| SyncWorkspaceOptionSnapshot {
                workspace: workspace.to_hex(),
                name: name.clone(),
            })
            .collect(),
        last_error: screen.last_error,
        last_success: screen.last_success,
        busy: screen.busy,
    }
}
