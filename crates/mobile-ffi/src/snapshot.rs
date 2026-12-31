//! Projections from `app-core` view state to the FFI's owned records.

use std::collections::HashMap;

use app_core::{
    App, Appearance as CoreAppearance, ConflictChoice, EntryKind as CoreEntryKind,
    LineWidth as CoreLineWidth, NoticeKind as CoreNoticeKind, PaletteItem, PluginRow,
    TextSize as CoreTextSize, UpdateCheck, WaitingKind as CoreWaitingKind,
};

use crate::types::*;
use app_core::account::AccountPhase;
use app_core::folder_sync::{FolderSyncPhase, HeldChoice};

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

    pub(crate) fn entries(&self) -> impl Iterator<Item = (u64, app_core::TabId)> + '_ {
        self.by_ffi.iter().map(|(id, tab)| (*id, *tab))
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
            CoreNoticeKind::Waiting => NoticeKind::Waiting,
        },
        remove_recent: notice.remove_recent.clone(),
        create_note_path: notice
            .create_note
            .as_ref()
            .map(|linked| linked.relative_path.clone()),
        copy: app.notice_text().map(|text| NoticeCopySnapshot {
            label: app_core::Notice::copy_label(app.lang()).to_owned(),
            text: text.to_owned(),
        }),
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
                    CoreWaitingKind::Proposal { .. } => WaitingKind::Proposal,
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
                            app_core::LinkAction::Settings(_) => LinkActionKind::SyncSettings,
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

fn plugin_platforms(platforms: &[app_core::PluginPlatform]) -> Vec<PluginPlatformSnapshot> {
    platforms
        .iter()
        .map(|platform| match platform {
            app_core::PluginPlatform::Desktop => PluginPlatformSnapshot::Desktop,
            app_core::PluginPlatform::Mobile => PluginPlatformSnapshot::Mobile,
            app_core::PluginPlatform::Web => PluginPlatformSnapshot::Web,
        })
        .collect()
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
        platforms: plugin_platforms(&row.platforms),
        installed: row.installed,
        shipped: row.shipped,
        built_by_ai: row.built_by_ai,
        enabled: row.enabled,
        running: row.running,
        failed: row.failed,
        needs_newer_noura: row.needs_newer_noura,
        can_retry: !row.needs_newer_noura,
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

/// Every plugin Noura makes, by ID. The phone's app carries the ones it can
/// run and downloads none, so the others show as desktop only.
pub(crate) fn shipped_plugins(app: &App) -> Vec<ShippedPluginSnapshot> {
    let lang = app.lang();
    let rows = app.plugins();
    let mut plugins: Vec<_> = app_core::noura_plugins().collect();
    plugins.sort_unstable();
    plugins
        .into_iter()
        .map(|(id, name)| {
            let row = rows.iter().find(|row| row.id == id);
            let platforms = row.map_or_else(
                || app_core::shipped_plugin_platforms(id),
                |row| row.platforms.as_slice(),
            );
            ShippedPluginSnapshot {
                id: id.to_owned(),
                name: name.to_owned(),
                line: app_core::plugin_line(id, lang)
                    .unwrap_or_default()
                    .to_owned(),
                platforms: plugin_platforms(platforms),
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
        last_success: sync.last_success.map(|at| at.to_string()),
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

fn account_device(
    device: &app_core::account::DeviceEntry,
    lang: app_core::i18n::Lang,
) -> AccountDeviceSnapshot {
    AccountDeviceSnapshot {
        device: device.device.to_hex(),
        fingerprint: device.fingerprint.clone(),
        title: device.name_in(lang).to_owned(),
        subtitle: device.subtitle_in(lang).map(str::to_owned),
        this_device: device.this_device,
        recovery: device.recovery,
        removed: device.removed,
    }
}

fn account_request(
    request: &app_core::account::RequestEntry,
    lang: app_core::i18n::Lang,
) -> AccountRequestSnapshot {
    AccountRequestSnapshot {
        device: request.device.to_hex(),
        label: request.label_in(lang),
        fingerprint: request.fingerprint.clone(),
    }
}

fn account_approval(
    approval: &app_core::account::ApprovalView,
    lang: app_core::i18n::Lang,
) -> AccountApprovalSnapshot {
    AccountApprovalSnapshot {
        device: approval.device.to_hex(),
        label: approval.label_in(lang),
        fingerprint: approval.fingerprint.clone(),
        code: approval.code.clone(),
    }
}

fn account_signed_in(
    view: &app_core::account::SignedInView,
    lang: app_core::i18n::Lang,
) -> AccountSignedInSnapshot {
    AccountSignedInSnapshot {
        devices: view
            .devices
            .iter()
            .map(|device| account_device(device, lang))
            .collect(),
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
        requests: view
            .requests
            .iter()
            .map(|request| account_request(request, lang))
            .collect(),
        approval: view
            .approval
            .as_ref()
            .map(|approval| account_approval(approval, lang)),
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
        kit_replacement: view.kit_replacement.as_ref().map(|replacement| {
            AccountKitReplacementSnapshot {
                path: replacement.path.to_string_lossy().into_owned(),
                devices: replacement
                    .devices
                    .iter()
                    .map(|(device, label)| AccountKitReplacementDeviceSnapshot {
                        device: device.to_hex(),
                        label: label.clone(),
                        keep: replacement.keep.contains(device),
                    })
                    .collect(),
            }
        }),
        downloading: view.downloading.map(|workspace| workspace.to_hex()),
        offer_kit: view.offer_kit,
        plan: view.plan.as_ref().map(|plan| AccountPlanSnapshot {
            name: plan.name_in(lang).to_owned(),
            usage: plan.usage_in(lang),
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
        reset_requests: view
            .reset_requests
            .iter()
            .map(|request| account_request(request, lang))
            .collect(),
        reset_approval: view
            .reset_approval
            .as_ref()
            .map(|approval| account_approval(approval, lang)),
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
                keep: view.keep.contains(device),
            })
            .collect(),
    }
}

pub(crate) fn account_screen(app: &App) -> AccountSnapshot {
    let screen = app.account();
    let phase = match &screen.phase {
        AccountPhase::SignedOut => AccountPhaseSnapshot::SignedOut,
        AccountPhase::SigningIn {
            user_code,
            verification_uri,
        } => AccountPhaseSnapshot::SigningIn {
            user_code: user_code.clone(),
            verification_uri: verification_uri.clone(),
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
        AccountPhase::SignedIn(view) => {
            AccountPhaseSnapshot::SignedIn(account_signed_in(view, app.lang()))
        }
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
        offline: screen.offline,
        invitation,
    }
}

pub(crate) fn sync_screen(
    screen: &app_core::folder_sync::FolderSyncScreen,
    lang: app_core::i18n::Lang,
    standing_label: String,
    last_synced: Option<String>,
) -> SyncSnapshot {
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
        held_title: app_core::folder_sync::HeldEntry::title(lang).to_owned(),
        held: screen
            .held
            .iter()
            .map(|held| SyncHeldSnapshot {
                rid: held.rid.to_hex(),
                path: held.path.clone(),
                copy: held.copy,
                line: held.line(lang),
                choices: held
                    .choices(lang)
                    .into_iter()
                    .map(|(label, choice)| SyncHeldChoiceSnapshot {
                        label: label.to_owned(),
                        choice: match choice {
                            HeldChoice::KeepLive => HeldChoiceKind::KeepLive,
                            HeldChoice::KeepMine => HeldChoiceKind::KeepMine,
                            HeldChoice::KeepBoth => HeldChoiceKind::KeepBoth,
                        },
                    })
                    .collect(),
                shown: held.shown.mark(),
            })
            .collect(),
        held_roots: screen
            .held_roots
            .iter()
            .map(|root| held_root_snapshot(root, lang))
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
        usage: screen.usage.as_ref().map(|usage| usage.line_in(lang)),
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
        can_delete_remote: screen.can_delete_remote,
        deleted: screen.deleted,
        deleting_synced_copy: screen.deleting_synced_copy,
        on_account: screen
            .on_account
            .iter()
            .map(|(workspace, name)| SyncWorkspaceOptionSnapshot {
                workspace: workspace.to_hex(),
                name: name.clone(),
            })
            .collect(),
        last_error: screen.last_error.clone(),
        last_success: screen.last_success.map(|at| at.to_string()),
        last_synced,
        standing_label,
        busy: screen.busy,
    }
}

fn held_root_snapshot(
    root: &app_core::folder_sync::HeldRootEntry,
    lang: app_core::i18n::Lang,
) -> SyncHeldRootSnapshot {
    let shown_folder = if root.folder.is_empty() {
        lang.pick(
            "The workspace folder",
            "Le dossier de l'espace",
            "La carpeta del espacio",
        )
        .to_owned()
    } else {
        root.folder.clone()
    };
    let people = match (root.people, lang) {
        (1, app_core::i18n::Lang::En) => "1 person in this workspace".to_owned(),
        (1, app_core::i18n::Lang::Fr) => "1 personne dans cet espace".to_owned(),
        (1, app_core::i18n::Lang::Es) => "1 persona en este espacio".to_owned(),
        (n, app_core::i18n::Lang::En) => format!("{n} people in this workspace"),
        (n, app_core::i18n::Lang::Fr) => format!("{n} personnes dans cet espace"),
        (n, app_core::i18n::Lang::Es) => format!("{n} personas en este espacio"),
    };
    let line = match lang {
        app_core::i18n::Lang::En => format!(
            "{shown_folder} has a .noura-domain file. Syncing its files shows them to {people}:"
        ),
        app_core::i18n::Lang::Fr => format!(
            "{shown_folder} contient un fichier .noura-domain. Synchroniser ses fichiers les rend visibles pour {people} :"
        ),
        app_core::i18n::Lang::Es => format!(
            "{shown_folder} tiene un archivo .noura-domain. Sincronizar sus archivos los muestra a {people}:"
        ),
    };
    let sync_label = match lang {
        app_core::i18n::Lang::En => format!("Sync the files in {shown_folder}"),
        app_core::i18n::Lang::Fr => format!("Synchroniser les fichiers dans {shown_folder}"),
        app_core::i18n::Lang::Es => format!("Sincronizar los archivos en {shown_folder}"),
    };
    let restore_label = root.restore.map(|_| match lang {
        app_core::i18n::Lang::En => format!("Restore the .noura-domain file in {shown_folder}"),
        app_core::i18n::Lang::Fr => {
            format!("Restaurer le fichier .noura-domain dans {shown_folder}")
        }
        app_core::i18n::Lang::Es => format!("Restaurar el archivo .noura-domain en {shown_folder}"),
    });
    SyncHeldRootSnapshot {
        folder: root.folder.clone(),
        files: root.files.clone(),
        people: u32::try_from(root.people).unwrap_or(u32::MAX),
        restore: root.restore.map(|id| id.to_hex()),
        shown_folder,
        line,
        sync_label,
        restore_label,
    }
}

fn color_name(color: &plugin_host::Color) -> String {
    match color {
        plugin_host::Color::Red => "red",
        plugin_host::Color::Orange => "orange",
        plugin_host::Color::Yellow => "yellow",
        plugin_host::Color::Green => "green",
        plugin_host::Color::Blue => "blue",
        plugin_host::Color::Purple => "purple",
        plugin_host::Color::Brown => "brown",
        plugin_host::Color::Gray => "gray",
    }
    .to_owned()
}

fn avatar_snapshot(avatar: &plugin_host::Avatar) -> PluginAvatarSnapshot {
    PluginAvatarSnapshot {
        text: avatar.text.clone(),
        color: avatar.color.as_ref().map(color_name),
    }
}

fn input_value_snapshot(value: &plugin_host::Value) -> PluginInputValueSnapshot {
    match value {
        plugin_host::Value::Text(text) => PluginInputValueSnapshot {
            kind: "text".to_owned(),
            text: Some(text.clone()),
            flag: None,
            choice: None,
            date: None,
        },
        plugin_host::Value::Multiline(text) => PluginInputValueSnapshot {
            kind: "multiline".to_owned(),
            text: Some(text.clone()),
            flag: None,
            choice: None,
            date: None,
        },
        plugin_host::Value::Checkbox(on) => PluginInputValueSnapshot {
            kind: "checkbox".to_owned(),
            text: None,
            flag: Some(*on),
            choice: None,
            date: None,
        },
        plugin_host::Value::Choice(choice) => PluginInputValueSnapshot {
            kind: "choice".to_owned(),
            text: None,
            flag: None,
            choice: choice.clone(),
            date: None,
        },
        plugin_host::Value::Date(date) => PluginInputValueSnapshot {
            kind: "date".to_owned(),
            text: None,
            flag: None,
            choice: None,
            date: date.clone(),
        },
        plugin_host::Value::DateTime(date) => PluginInputValueSnapshot {
            kind: "dateTime".to_owned(),
            text: None,
            flag: None,
            choice: None,
            date: date.clone(),
        },
    }
}

fn activity_state_name(state: &plugin_host::ActivityState) -> String {
    match state {
        plugin_host::ActivityState::Waiting => "waiting",
        plugin_host::ActivityState::Running => "running",
        plugin_host::ActivityState::Done => "done",
        plugin_host::ActivityState::Failed => "failed",
        plugin_host::ActivityState::Denied => "denied",
        plugin_host::ActivityState::Stopped => "stopped",
    }
    .to_owned()
}

fn heading_level_name(level: &plugin_host::HeadingLevel) -> String {
    match level {
        plugin_host::HeadingLevel::Page => "page",
        plugin_host::HeadingLevel::Section => "section",
        plugin_host::HeadingLevel::Period => "period",
    }
    .to_owned()
}

fn editable_style_name(style: &plugin_host::EditableStyle) -> String {
    match style {
        plugin_host::EditableStyle::Title => "title",
        plugin_host::EditableStyle::Body => "body",
        plugin_host::EditableStyle::Add => "add",
        plugin_host::EditableStyle::Line => "line",
    }
    .to_owned()
}

fn icon_name(icon: &plugin_host::Icon) -> String {
    match icon {
        plugin_host::Icon::Calendar => "calendar",
        plugin_host::Icon::Done => "done",
        plugin_host::Icon::Folder => "folder",
        plugin_host::Icon::Note => "note",
        plugin_host::Icon::Tasks => "tasks",
        plugin_host::Icon::Person => "person",
    }
    .to_owned()
}

fn calendar_mode_name(mode: &plugin_host::CalendarMode) -> String {
    match mode {
        plugin_host::CalendarMode::Month => "month",
        plugin_host::CalendarMode::Week => "week",
        plugin_host::CalendarMode::Day => "day",
    }
    .to_owned()
}

fn sort_order_name(order: &plugin_host::SortOrder) -> String {
    match order {
        plugin_host::SortOrder::Ascending => "ascending",
        plugin_host::SortOrder::Descending => "descending",
    }
    .to_owned()
}

fn host_kind_snapshot(kind: &plugin_host::HostKind) -> PluginHostKindSnapshot {
    match kind {
        plugin_host::HostKind::Waiting => PluginHostKindSnapshot::Waiting,
        plugin_host::HostKind::OrbCapabilities(orb_id) => PluginHostKindSnapshot::OrbCapabilities {
            orb_id: orb_id.clone(),
        },
        plugin_host::HostKind::BrowserPane(run_id) => PluginHostKindSnapshot::BrowserPane {
            run_id: run_id.clone(),
        },
        plugin_host::HostKind::RunLocation(run_id) => PluginHostKindSnapshot::RunLocation {
            run_id: run_id.clone(),
        },
        plugin_host::HostKind::ComposerLocation => PluginHostKindSnapshot::ComposerLocation,
    }
}

fn plugin_node_kind(kind: &plugin_host::ViewKind) -> PluginNodeKindSnapshot {
    use plugin_host::ViewKind as K;
    match kind {
        K::Panel { label } => PluginNodeKindSnapshot::Panel {
            label: label.clone(),
        },
        K::Text(text) => PluginNodeKindSnapshot::Text { text: text.clone() },
        K::Markdown(markdown) => PluginNodeKindSnapshot::Markdown {
            markdown: markdown.clone(),
        },
        K::Button { label } => PluginNodeKindSnapshot::Button {
            label: label.clone(),
        },
        K::List {
            label,
            reorder,
            selected,
            opens_on_click,
        } => PluginNodeKindSnapshot::List {
            label: label.clone(),
            reorder: *reorder,
            selected: selected.clone(),
            opens_on_click: *opens_on_click,
        },
        K::Item {
            label,
            detail,
            checked,
            warning,
            color,
            avatar,
            status,
        } => PluginNodeKindSnapshot::Item {
            label: label.clone(),
            detail: detail.clone(),
            checked: *checked,
            warning: warning.clone(),
            color: color.as_ref().map(color_name),
            avatar: avatar.as_ref().map(avatar_snapshot),
            status_label: status.as_ref().map(|s| s.label.clone()),
            status_color: status.as_ref().map(|s| color_name(&s.color)),
        },
        K::VirtualList { label, rows } => PluginNodeKindSnapshot::VirtualList {
            label: label.clone(),
            rows: *rows,
        },
        K::Table { label, columns } => PluginNodeKindSnapshot::Table {
            label: label.clone(),
            columns: columns
                .iter()
                .map(|column| PluginTableColumnSnapshot {
                    id: column.id.clone(),
                    title: column.title.clone(),
                    sorted: column.sorted.as_ref().map(sort_order_name),
                })
                .collect(),
        },
        K::Row { cells } => PluginNodeKindSnapshot::Row {
            cells: cells.clone(),
        },
        K::Form {
            label,
            submit,
            required,
        } => PluginNodeKindSnapshot::Form {
            label: label.clone(),
            submit: submit.clone(),
            required: required.clone(),
        },
        K::Input {
            label,
            value,
            choices,
        } => PluginNodeKindSnapshot::Input {
            label: label.clone(),
            value: input_value_snapshot(value),
            choices: choices
                .iter()
                .map(|choice| PluginChoiceSnapshot {
                    id: choice.id.clone(),
                    label: choice.label.clone(),
                })
                .collect(),
        },
        K::NameField { label, value } => PluginNodeKindSnapshot::NameField {
            label: label.clone(),
            value: value.clone(),
        },
        K::Menu { label } => PluginNodeKindSnapshot::Menu {
            label: label.clone(),
        },
        K::MenuItem { label, enabled } => PluginNodeKindSnapshot::MenuItem {
            label: label.clone(),
            enabled: *enabled,
        },
        K::Separator => PluginNodeKindSnapshot::Separator,
        K::Board { label } => PluginNodeKindSnapshot::Board {
            label: label.clone(),
        },
        K::BoardColumn { label } => PluginNodeKindSnapshot::BoardColumn {
            label: label.clone(),
        },
        K::Card { label, detail } => PluginNodeKindSnapshot::Card {
            label: label.clone(),
            detail: detail.clone(),
        },
        K::Calendar { label, mode, date } => PluginNodeKindSnapshot::Calendar {
            label: label.clone(),
            mode: calendar_mode_name(mode),
            date: date.clone(),
        },
        K::Entry {
            title,
            start,
            end,
            color,
            // Phones don't move entries by drag yet.
            changeable: _,
        } => PluginNodeKindSnapshot::Entry {
            title: title.clone(),
            start: start.clone(),
            end: end.clone(),
            color: color.as_ref().map(color_name),
        },
        K::Heading {
            text,
            level,
            detail,
            icon,
        } => PluginNodeKindSnapshot::Heading {
            text: text.clone(),
            level: heading_level_name(level),
            detail: detail.clone(),
            icon: icon.as_ref().map(icon_name),
        },
        K::Empty {
            title,
            detail,
            icon,
        } => PluginNodeKindSnapshot::Empty {
            title: title.clone(),
            detail: detail.clone(),
            icon: icon.as_ref().map(icon_name),
        },
        K::Split { first_width } => PluginNodeKindSnapshot::Split {
            first_width: *first_width,
        },
        K::SidePanel { label, width } => PluginNodeKindSnapshot::SidePanel {
            label: label.clone(),
            width: *width,
        },
        K::Avatar(avatar) => PluginNodeKindSnapshot::Avatar {
            avatar: avatar_snapshot(avatar),
        },
        K::Pill {
            label,
            avatar,
            open,
        } => PluginNodeKindSnapshot::Pill {
            label: label.clone(),
            avatar: avatar.as_ref().map(avatar_snapshot),
            open: *open,
        },
        K::Editable {
            label,
            value,
            style,
            focus,
            icon,
        } => PluginNodeKindSnapshot::Editable {
            label: label.clone(),
            value: value.clone(),
            style: editable_style_name(style),
            focus: *focus,
            icon: icon.as_ref().map(icon_name),
        },
        K::DatePicker { label, value } => PluginNodeKindSnapshot::DatePicker {
            label: label.clone(),
            value: value.clone(),
        },
        K::Picker {
            label,
            options,
            chosen,
        } => PluginNodeKindSnapshot::Picker {
            label: label.clone(),
            options: options
                .iter()
                .map(|option| PluginPickerOptionSnapshot {
                    id: option.id.clone(),
                    label: option.label.clone(),
                    color: option.color.as_ref().map(color_name),
                })
                .collect(),
            chosen: chosen.clone(),
        },
        K::GroupedPicker {
            label,
            search,
            sections,
            chosen,
        } => PluginNodeKindSnapshot::GroupedPicker {
            label: label.clone(),
            search: search.clone(),
            sections: sections
                .iter()
                .map(|section| PluginGroupedPickerSectionSnapshot {
                    heading: section.heading.clone(),
                    options: section
                        .options
                        .iter()
                        .map(|option| PluginGroupedPickerOptionSnapshot {
                            id: option.id.clone(),
                            label: option.label.clone(),
                            detail: option.detail.clone(),
                        })
                        .collect(),
                })
                .collect(),
            chosen: chosen.clone(),
        },
        K::Conversation { label } => PluginNodeKindSnapshot::Conversation {
            label: label.clone(),
        },
        K::Message {
            author,
            label,
            text,
            detail,
            warning,
        } => PluginNodeKindSnapshot::Message {
            author: match author {
                plugin_host::MessageAuthor::You => "you",
                plugin_host::MessageAuthor::Other => "other",
            }
            .to_owned(),
            label: label.clone(),
            text: text.clone(),
            detail: detail.clone(),
            warning: warning.clone(),
        },
        K::Activity { title, state } => PluginNodeKindSnapshot::Activity {
            title: title.clone(),
            state: activity_state_name(state),
        },
        K::Composer {
            label,
            value,
            send,
            stop,
        } => PluginNodeKindSnapshot::Composer {
            label: label.clone(),
            value: value.clone(),
            send: send.clone(),
            stop: stop.clone(),
        },
        K::Popover { label, anchor } => PluginNodeKindSnapshot::Popover {
            label: label.clone(),
            anchor: anchor.clone(),
        },
        K::Column { width } => PluginNodeKindSnapshot::Column { width: *width },
        K::Section { title, count, open } => PluginNodeKindSnapshot::Section {
            title: title.clone(),
            count: *count,
            open: *open,
        },
        K::LinkRow {
            title,
            subtitle,
            state,
            chip,
            detail,
        } => PluginNodeKindSnapshot::LinkRow {
            title: title.clone(),
            subtitle: subtitle.clone(),
            state: state.as_ref().map(activity_state_name),
            chip: chip.clone(),
            detail: detail.clone(),
        },
        K::Host(kind) => PluginNodeKindSnapshot::Host {
            kind: host_kind_snapshot(kind),
        },
    }
}

fn button_icon_name(icon: plugin_host::ButtonIcon) -> &'static str {
    use plugin_host::ButtonIcon as B;
    match icon {
        B::Create => "create",
        B::Previous => "previous",
        B::Next => "next",
        B::More => "more",
        B::Repeat => "repeat",
        B::Plain => "plain",
    }
}

fn item_icon_name(icon: app_core::ItemIcon) -> &'static str {
    match icon {
        app_core::ItemIcon::Repeat => "repeat",
    }
}

fn chip_icon_name(icon: app_core::ChipIcon) -> &'static str {
    match icon {
        app_core::ChipIcon::Repeat => "repeat",
        app_core::ChipIcon::Reminder => "reminder",
        app_core::ChipIcon::Clock => "clock",
    }
}

fn plugin_node(node: &plugin_host::ViewNode, view: &plugin_host::View) -> PluginNodeSnapshot {
    let item_icon = view
        .item_icon(&node.id)
        .map(|icon| item_icon_name(icon).to_owned());
    let chip = view.chip(&node.id).map(|style| PluginChipSnapshot {
        icon: style.icon.map(|icon| chip_icon_name(icon).to_owned()),
        detail: style.detail.clone(),
        marks: style
            .marks
            .iter()
            .map(|icon| chip_icon_name(*icon).to_owned())
            .collect(),
    });
    let attached_popover = view.attached_popover(&node.id).map(str::to_owned);
    let is_attached_panel = view.is_attached_panel(&node.id);
    let is_pill_strip = view.is_pill_strip(&node.id);
    PluginNodeSnapshot {
        id: node.id.clone(),
        kind: plugin_node_kind(&node.kind),
        icon: node.icon.map(|icon| button_icon_name(icon).to_owned()),
        item_icon,
        chip,
        attached_popover,
        is_attached_panel,
        is_pill_strip,
        children: node
            .children
            .iter()
            .map(|child| plugin_node(child, view))
            .collect(),
    }
}

pub(crate) fn plugin_view(view: &app_core::PluginView) -> PluginViewSnapshot {
    match view {
        Ok(view) => {
            let mut root = plugin_node(view.root(), view);
            // The last panel makes room for the graph.
            if view.graph().is_some()
                && let Some(panel) = root.children.last_mut()
            {
                panel.kind = PluginNodeKindSnapshot::Unsupported;
            }
            PluginViewSnapshot {
                root: Some(root),
                error: None,
            }
        }
        Err(error) => PluginViewSnapshot {
            root: None,
            error: Some(error.clone()),
        },
    }
}

fn plugin_id_of_page(page_id: &str) -> String {
    page_id
        .strip_prefix("plugin:")
        .and_then(|rest| rest.split_once(':').map(|(plugin, _)| plugin))
        .unwrap_or(page_id)
        .to_owned()
}

fn plugin_id_of_section(section_id: &str) -> String {
    section_id
        .strip_prefix("plugin-settings:")
        .unwrap_or(section_id)
        .to_owned()
}

pub(crate) fn plugin_pages(app: &App) -> Vec<PluginPageSnapshot> {
    let frame = app.plugin_frame();
    frame
        .pages()
        .iter()
        .map(|(page_id, title)| PluginPageSnapshot {
            page_id: page_id.clone(),
            title: title.clone(),
            plugin_id: plugin_id_of_page(page_id),
        })
        .collect()
}

pub(crate) fn plugin_settings_pages(app: &App) -> Vec<PluginSettingsPageSnapshot> {
    let frame = app.plugin_frame();
    frame
        .settings_pages()
        .iter()
        .map(|(section_id, title)| PluginSettingsPageSnapshot {
            section_id: section_id.clone(),
            title: title.clone(),
            plugin_id: plugin_id_of_section(section_id),
        })
        .collect()
}

pub(crate) fn plugin_inbox_sections(app: &App) -> Vec<PluginInboxSectionSnapshot> {
    let frame = app.plugin_frame();
    app.inbox(&frame)
        .sections
        .iter()
        .map(|section| PluginInboxSectionSnapshot {
            plugin_id: section.plugin_id.clone(),
            section_id: section.section_id.clone(),
            title: section.title.clone(),
            view: plugin_view(section.content.as_ref()),
        })
        .collect()
}

pub(crate) fn plugin_virtual_row(row: &plugin_host::VirtualRow) -> PluginRowSnapshot {
    PluginRowSnapshot {
        id: row.id.clone(),
        label: row.item.label.clone(),
        detail: row.item.detail.clone(),
        checked: row.item.checked,
        warning: row.item.warning.clone(),
        color: row.item.color.as_ref().map(color_name),
        avatar: row.item.avatar.as_ref().map(avatar_snapshot),
        status_label: row.item.status.as_ref().map(|s| s.label.clone()),
        status_color: row.item.status.as_ref().map(|s| color_name(&s.color)),
    }
}

fn place_snapshot(place: &app_core::RunLocation, platform: app_core::Platform) -> OrbPlaceSnapshot {
    OrbPlaceSnapshot {
        id: place.id(),
        name: place.name(platform),
    }
}

fn run_status_name(text: &str) -> String {
    text.to_owned()
}

pub(crate) fn is_queued_label(label: &str) -> bool {
    matches!(
        label,
        "Queued for your computer" | "En attente de votre ordinateur" | "En espera de tu equipo"
    )
}

pub(crate) fn queued_label(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick(
        "Queued for your computer",
        "En attente de votre ordinateur",
        "En espera de tu equipo",
    )
}

fn run_row_snapshot(
    row: &app_core::RunRow,
    platform: app_core::Platform,
    lang: app_core::i18n::Lang,
) -> OrbRunRowSnapshot {
    OrbRunRowSnapshot {
        id: row.id.clone(),
        orb: row.orb.clone(),
        thread: row.thread.clone(),
        title: row.title.clone(),
        status: run_status_name(row.status.as_str()),
        status_label: if row.status.as_str() == "queued" {
            queued_label(lang).to_owned()
        } else {
            String::new()
        },
        step: row.step.clone(),
        place: row
            .location
            .as_ref()
            .map(|location| place_snapshot(location, platform)),
        started: row.started.clone(),
        finished: row.finished.clone(),
        changed_files: row.changed_files,
        sources: row.sources,
        duration: row.duration.clone(),
        undone: row.undone,
    }
}

fn ai_orb_status_name(status: &plugin_host::AiOrbRunStatus) -> String {
    match status {
        plugin_host::AiOrbRunStatus::Running => "running",
        plugin_host::AiOrbRunStatus::Succeeded => "succeeded",
        plugin_host::AiOrbRunStatus::Failed => "failed",
        plugin_host::AiOrbRunStatus::Interrupted => "interrupted",
        plugin_host::AiOrbRunStatus::Cancelled => "cancelled",
    }
    .to_owned()
}

fn ai_run_row_snapshot(row: &plugin_host::AiRunRow) -> OrbRunRowSnapshot {
    let status = if is_queued_label(&row.status_label) {
        "queued".to_owned()
    } else {
        ai_orb_status_name(&row.status)
    };
    OrbRunRowSnapshot {
        id: row.id.clone(),
        orb: row.orb.clone(),
        thread: row.thread.clone(),
        title: row.title.clone(),
        status,
        status_label: row.status_label.clone(),
        step: row.step.clone(),
        place: row.place.as_ref().map(|place| OrbPlaceSnapshot {
            id: place.id.clone(),
            name: place.name.clone(),
        }),
        started: row.started.clone(),
        finished: row.finished.clone(),
        changed_files: row.changed_files,
        sources: row.sources,
        duration: row.duration.clone(),
        undone: false,
    }
}

pub(crate) fn orbs_home(
    app: &App,
    platform: app_core::Platform,
) -> Result<OrbsHomeSnapshot, app_core::AppError> {
    let home = app.orbs_home()?;
    let lang = app.lang();
    Ok(OrbsHomeSnapshot {
        first_run: home.first_run,
        needs_provider: home.needs_provider,
        waiting: home.waiting,
        places: home
            .places
            .iter()
            .map(|place| place_snapshot(place, platform))
            .collect(),
        running: home
            .running
            .iter()
            .map(|row| run_row_snapshot(row, platform, lang))
            .collect(),
        done: home
            .done
            .iter()
            .map(|row| run_row_snapshot(row, platform, lang))
            .collect(),
        scheduled: home
            .scheduled
            .iter()
            .map(|row| OrbScheduleSnapshot {
                orb: row.orb.clone(),
                words: row.words.clone(),
                next: row.next.clone(),
                next_day: row.next_day.clone(),
                paused: row.paused,
                trigger: row.trigger.clone(),
            })
            .collect(),
        suggested: home
            .suggested
            .iter()
            .map(|row| OrbSuggestionSnapshot {
                id: row.id.clone(),
                title: row.title.clone(),
                reason: row.reason.clone(),
            })
            .collect(),
        suggested_more: home.suggested_more,
        suggestion_problem: home.suggestion_problem.clone(),
        composer_place: place_snapshot(&home.composer_place, platform),
    })
}

fn effort_name(effort: &plugin_host::AiEffort) -> String {
    match effort {
        plugin_host::AiEffort::Off => "off",
        plugin_host::AiEffort::Low => "low",
        plugin_host::AiEffort::Medium => "medium",
        plugin_host::AiEffort::High => "high",
    }
    .to_owned()
}

fn orb_state_name(state: &plugin_host::AiOrbState) -> String {
    match state {
        plugin_host::AiOrbState::Idle => "idle",
        plugin_host::AiOrbState::Working => "working",
        plugin_host::AiOrbState::Paused => "paused",
        plugin_host::AiOrbState::Held => "held",
        plugin_host::AiOrbState::Problem => "problem",
        plugin_host::AiOrbState::Review => "review",
    }
    .to_owned()
}

pub(crate) fn orb_snapshot(orb: &plugin_host::AiOrb) -> OrbSummarySnapshot {
    OrbSummarySnapshot {
        id: orb.id.clone(),
        title: orb.title.clone(),
        revision: orb.revision.clone(),
        avatar: orb.avatar.clone(),
        color: orb.color.clone(),
        provider: orb.provider.clone(),
        model: orb.model.clone(),
        effort: orb.effort.as_ref().map(effort_name),
        state: orb_state_name(&orb.state),
        thread: orb.thread.clone(),
        tools: orb.tools.clone(),
        triggers: orb.triggers.clone(),
        problem: orb.problem.clone(),
        last_message_preview: None,
        last_activity_at: None,
        active_run_status: None,
        has_pending_approval: false,
    }
}

pub(crate) fn run_view_snapshot(view: &app_core::RunView) -> RunViewSnapshot {
    RunViewSnapshot {
        row: ai_run_row_snapshot(&view.row),
        thread: view
            .thread
            .iter()
            .map(|item| match item {
                plugin_host::AiThreadItem::Message(message) => RunThreadItemSnapshot::Message {
                    message: RunMessageSnapshot {
                        id: message.id.clone(),
                        author: match message.author {
                            plugin_host::AiRunAuthor::You => "you",
                            plugin_host::AiRunAuthor::Orb => "orb",
                        }
                        .to_owned(),
                        text: message.text.clone(),
                        detail: message.detail.clone(),
                        warning: message.warning.clone(),
                    },
                },
                plugin_host::AiThreadItem::Step(step) => RunThreadItemSnapshot::Step {
                    step: RunStepSnapshot {
                        id: step.id.clone(),
                        words: step.words.clone(),
                        icon: format!("{:?}", step.icon).to_lowercase(),
                        state: match step.state {
                            plugin_host::AiStepState::Waiting => "waiting",
                            plugin_host::AiStepState::Running => "running",
                            plugin_host::AiStepState::Done => "done",
                            plugin_host::AiStepState::Failed => "failed",
                            plugin_host::AiStepState::Denied => "denied",
                            plugin_host::AiStepState::Stopped => "stopped",
                        }
                        .to_owned(),
                        input: step.input.clone(),
                        output: step.output.clone(),
                        note: step.note.clone(),
                        web: step.web,
                    },
                },
                plugin_host::AiThreadItem::Line(text) => {
                    RunThreadItemSnapshot::Line { text: text.clone() }
                }
                plugin_host::AiThreadItem::RunCard(row) => RunThreadItemSnapshot::RunCard {
                    row: ai_run_row_snapshot(row),
                },
            })
            .collect(),
        can_stop: view.can_stop,
        can_continue: view.can_continue,
        plan: view
            .plan
            .iter()
            .map(|item| RunPlanItemSnapshot {
                text: item.text.clone(),
                state: match item.state {
                    plugin_host::AiPlanState::Done => "done",
                    plugin_host::AiPlanState::Now => "now",
                    plugin_host::AiPlanState::Todo => "todo",
                }
                .to_owned(),
            })
            .collect(),
        plan_path: view.plan_path.clone(),
        has_browser: view.has_browser,
        files: view
            .files
            .iter()
            .map(|file| RunFileChangeSnapshot {
                object: file.object.clone(),
                path: file.path.clone(),
                kind: match file.kind {
                    plugin_host::AiChangeKind::New => "new",
                    plugin_host::AiChangeKind::Edited => "edited",
                    plugin_host::AiChangeKind::Deleted => "deleted",
                }
                .to_owned(),
            })
            .collect(),
        sources: view
            .sources
            .iter()
            .map(|source| RunSourceSnapshot {
                title: source.title.clone(),
                url: source.url.clone(),
                host: source.host.clone(),
            })
            .collect(),
        can_undo: view.can_undo,
        undone: view.undone,
        kept: view.kept.clone(),
    }
}

pub(crate) fn orb_roles(roles: &[app_core::members::Role]) -> Vec<String> {
    roles
        .iter()
        .map(|role| app_core::members::role_name(*role).to_lowercase())
        .collect()
}

pub(crate) fn members_screen(
    screen: &app_core::members::MembersScreen,
    lang: app_core::i18n::Lang,
) -> MembersSnapshot {
    MembersSnapshot {
        unavailable: screen.unavailable.clone(),
        you: screen
            .you
            .as_ref()
            .map(|role| app_core::members::role_name(*role).to_lowercase()),
        members: screen
            .members
            .iter()
            .map(|member| MemberSummarySnapshot {
                account: member.account.to_hex(),
                label: member.label.clone(),
                role: app_core::members::role_name(member.role).to_lowercase(),
                you: member.you,
                roles: orb_roles(&member.roles),
                removable: member.removable,
                transferable: member.transferable,
            })
            .collect(),
        invitations: screen
            .invitations
            .iter()
            .map(|invitation| MemberInvitationSnapshot {
                invitation: invitation.invitation.to_hex(),
                label: invitation.label.clone(),
                role: app_core::members::role_name(invitation.role).to_lowercase(),
                status: match invitation.status {
                    app_core::members::InvitationStatus::Pending => "pending",
                    app_core::members::InvitationStatus::Accepted => "accepted",
                }
                .to_owned(),
                sent_here: invitation.sent_here,
                returning: invitation.returning.clone(),
            })
            .collect(),
        requests: screen
            .requests
            .iter()
            .map(|request| MemberRequestSnapshot {
                commit: request.commit.to_hex(),
                label: request.label.clone(),
                fingerprint: request.fingerprint.clone(),
                returning: request.returning.clone(),
            })
            .collect(),
        approval: screen
            .approval
            .as_ref()
            .map(|approval| MemberApprovalSnapshot {
                fingerprint: approval.fingerprint.clone(),
                code: approval.code.clone(),
                returning: approval.returning.clone(),
            }),
        invite_roles: orb_roles(&screen.invite_roles),
        may_leave: screen.may_leave,
        may_restrict: screen.may_restrict,
        folders: screen
            .folders
            .iter()
            .map(|folder| MemberFolderSnapshot {
                domain: folder.domain.to_hex(),
                label: folder.label.clone(),
                grants: folder
                    .grants
                    .iter()
                    .map(|grant| MemberFolderGrantSnapshot {
                        account: grant.account.to_hex(),
                        label: grant.label.clone(),
                        removable: grant.removable,
                        may_hand_off: grant.may_hand_off,
                    })
                    .collect(),
                candidates: folder
                    .candidates
                    .iter()
                    .map(|candidate| MemberFolderCandidateSnapshot {
                        account: candidate.account.to_hex(),
                        label: candidate.label.clone(),
                        returning: candidate.returning.clone(),
                    })
                    .collect(),
                deletable: folder.deletable,
            })
            .collect(),
        moves: screen
            .moves
            .iter()
            .map(|entry| MemberMoveSnapshot {
                rid: entry.rid.to_hex(),
                label: entry.line(lang),
                shown: entry.shown.mark(),
            })
            .collect(),
        held: screen
            .held
            .iter()
            .map(|entry| MemberHeldSnapshot {
                folder: entry.folder.clone(),
                label: lang.message(&entry.label).into_owned(),
                shown: entry.mark(),
            })
            .collect(),
        moved_in: screen
            .moved_in
            .as_deref()
            .map(|line| lang.message(line).into_owned()),
        copy_link: screen.copy.as_ref().map(|link| link.0.to_string()),
        notice: screen.notice.clone(),
        problem: screen.problem.clone(),
        busy: screen.busy,
    }
}

pub(crate) fn orb_capabilities(
    capabilities: &app_core::OrbCapabilities,
) -> OrbCapabilitiesSnapshot {
    OrbCapabilitiesSnapshot {
        orb_id: capabilities.orb_id.clone(),
        default: capabilities.default,
        runs_on: capabilities
            .runs_on
            .iter()
            .map(|place| OrbCapabilityPlaceSnapshot {
                id: place.id.clone(),
                name: place.name.clone(),
                current: place.current,
            })
            .collect(),
        ask_before_changes: capabilities.ask_before_changes,
        full_access: capabilities.full_access,
        access: match capabilities.access() {
            app_core::AccessLevel::Ask => AccessLevelSnapshot::Ask,
            app_core::AccessLevel::Auto => AccessLevelSnapshot::Auto,
            app_core::AccessLevel::Full => AccessLevelSnapshot::Full,
        },
    }
}

pub(crate) fn chat_attachment(file: &app_core::ChatAttachment) -> ChatAttachmentSnapshot {
    ChatAttachmentSnapshot {
        id: file.id.clone(),
        name: file.name.clone(),
        is_image: file.kind == app_core::FileKind::Image,
        size: file.size,
    }
}

pub(crate) fn orb_review(review: &app_core::grants::ReviewSheet) -> OrbReviewSnapshot {
    OrbReviewSnapshot {
        orb_id: review.orb_id.clone(),
        title: review.title.clone(),
        avatar: review.avatar.clone(),
        color: review.color.clone(),
        because: review.because.clone(),
        changes: review
            .changes
            .iter()
            .map(|change| OrbReviewChangeSnapshot {
                added: change.added,
                words: change.words.clone(),
            })
            .collect(),
    }
}

pub(crate) fn orb_run_snapshot(run: &plugin_host::AiOrbRun) -> OrbRunSnapshot {
    OrbRunSnapshot {
        id: run.id.clone(),
        orb: run.orb.clone(),
        thread: run.thread.clone(),
        title: run.title.clone(),
        started_by: match run.started_by {
            plugin_host::AiOrbStart::You => "you",
            plugin_host::AiOrbStart::Schedule => "schedule",
            plugin_host::AiOrbStart::Event => "event",
        }
        .to_owned(),
        trigger: run.trigger.clone(),
        status: ai_orb_status_name(&run.status),
        status_label: run.status_label.clone(),
        started: run.started.clone(),
        finished: run.finished.clone(),
        duration: run.duration.clone(),
        place: run.place.as_ref().map(|place| OrbPlaceSnapshot {
            id: place.id.clone(),
            name: place.name.clone(),
        }),
        changed_files: run.changed_files,
        sources: run.sources,
        tool_calls: run.tool_calls,
        error_code: run.error_code.clone(),
        quiet: run.quiet,
    }
}

pub(crate) fn ai_provider_choices(app: &App) -> Vec<AiProviderChoiceSnapshot> {
    app.ai_provider_choices()
        .into_iter()
        .map(|choice| AiProviderChoiceSnapshot {
            id: choice.id.to_owned(),
            name: choice.name.to_owned(),
            kind: choice.kind.to_owned(),
            default_model: choice.default_model.to_owned(),
            endpoint: choice.endpoint.map(str::to_owned),
            featured: choice.featured,
            provider: choice.provider,
            connected: choice.connected,
            searches_itself: choice.searches_itself,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_folder_lines_speak_the_three_languages() {
        let root = app_core::folder_sync::HeldRootEntry {
            folder: "Pay".to_owned(),
            files: vec!["Pay/Salaries.md".to_owned()],
            people: 2,
            restore: Some(app_core::folder_sync::Id([7; 16])),
        };
        let en = held_root_snapshot(&root, app_core::i18n::Lang::En);
        assert_eq!(
            en.line,
            "Pay has a .noura-domain file. Syncing its files shows them to 2 people in this workspace:"
        );
        assert_eq!(en.sync_label, "Sync the files in Pay");
        assert_eq!(
            en.restore_label.as_deref(),
            Some("Restore the .noura-domain file in Pay")
        );
        let fr = held_root_snapshot(&root, app_core::i18n::Lang::Fr);
        assert_eq!(
            fr.line,
            "Pay contient un fichier .noura-domain. Synchroniser ses fichiers les rend visibles pour 2 personnes dans cet espace :"
        );
        assert_eq!(fr.sync_label, "Synchroniser les fichiers dans Pay");
        assert_eq!(
            fr.restore_label.as_deref(),
            Some("Restaurer le fichier .noura-domain dans Pay")
        );
        let es = held_root_snapshot(&root, app_core::i18n::Lang::Es);
        assert_eq!(
            es.line,
            "Pay tiene un archivo .noura-domain. Sincronizar sus archivos los muestra a 2 personas en este espacio:"
        );
        assert_eq!(es.sync_label, "Sincronizar los archivos en Pay");
        assert_eq!(
            es.restore_label.as_deref(),
            Some("Restaurar el archivo .noura-domain en Pay")
        );
        let one = app_core::folder_sync::HeldRootEntry {
            folder: String::new(),
            files: Vec::new(),
            people: 1,
            restore: None,
        };
        let en = held_root_snapshot(&one, app_core::i18n::Lang::En);
        assert_eq!(
            en.line,
            "The workspace folder has a .noura-domain file. Syncing its files shows them to 1 person in this workspace:"
        );
        assert_eq!(en.restore_label, None);
    }
}
