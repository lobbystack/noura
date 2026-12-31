//! Two-way CalDAV sync orchestration connecting the `caldav` kernel engine,
//! `ics-import`, the OS credential vault (`ServiceKind::CalDav`), and durable
//! canonical workspace files via `local-core`.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use caldav::{
    CalDavAccount, CalDavClient, CalDavCredentials, CalDavError, CalDavState, CalendarChanges,
    DeleteOutcome, EventSnapshot, PutOutcome, RemoteCalendar, StateFile, SyncedCalendarState,
    SyncedEventState, TaskSnapshot, event_semantic_hash, normalize_server_url, resolve_href,
    task_semantic_hash,
};
use ics_import::{
    EventChange, EventTime, ExportEvent, ExportTask, ImportOptions, ImportedEvent, ImportedTask,
    TaskStatus, export_event_ics, export_task_ics, import_ics, import_vtodos_ics,
};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::{Offset, TimeZone};
use local_core::{CreateObjectInput, ObjectPatch, ProfileKeys, WorkspaceEngine, WorkspaceObject};
use serde_json::Value;
use uuid::Uuid;
use workspace_format::ObjectTypeRegistry;
use zeroize::Zeroizing;

use crate::LanguageChoice;
use crate::calendar_import::{
    calendar_types_registry, create_calendar, event_properties_from_imported, free_event_path,
    free_task_path, task_properties_from_imported, untitled_event, untitled_task,
};
use crate::i18n::Lang;
use crate::system::System;

/// How often connected CalDAV accounts sync automatically in the background.
const SYNC_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// One remote calendar or task list displayed in `Settings > Plugins > Calendar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalDavCalendarRow {
    pub href: String,
    pub name: String,
    pub color: String,
    pub enabled: bool,
    pub supports_events: bool,
    pub supports_tasks: bool,
}

/// Snapshot of CalDAV connection and sync state for UI rendering.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CalDavStatus {
    pub connected: bool,
    pub server_url: String,
    pub username: String,
    pub calendars: Vec<CalDavCalendarRow>,
    pub syncing: bool,
    pub last_synced: Option<String>,
    pub error: Option<String>,
}

enum Command {
    Connect {
        server_url: String,
        username: String,
        password: Zeroizing<String>,
        workspace_id: String,
    },
    SyncNow,
    Disconnect,
    Shutdown,
}

struct Shared {
    state_file: StateFile,
    keys: Arc<ProfileKeys>,
    system: Arc<dyn System>,
    language: Arc<std::sync::RwLock<LanguageChoice>>,
    engine: Mutex<Option<Arc<WorkspaceEngine>>>,
    status: Mutex<CalDavStatus>,
    notices: Mutex<Vec<(String, String)>>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Shared {
    fn lang(&self) -> Lang {
        let choice = *self.language.read().unwrap_or_else(|e| e.into_inner());
        Lang::from_tag(&crate::i18n::effective_locale(
            choice,
            self.system.locale().as_deref(),
        ))
    }

    fn emit_wake(&self) {
        let wake = self.wake.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn set_status_from_state(&self, state: &CalDavState, syncing: bool, error: Option<String>) {
        let mut status = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(account) = state.accounts.first() {
            *status = CalDavStatus {
                connected: true,
                server_url: account.server_url.clone(),
                username: account.username.clone(),
                calendars: account
                    .calendars
                    .iter()
                    .map(|cal| CalDavCalendarRow {
                        href: cal.href.clone(),
                        name: cal.display_name.clone(),
                        color: cal.color.clone(),
                        enabled: cal.enabled,
                        supports_events: cal.supports_events,
                        supports_tasks: cal.supports_tasks,
                    })
                    .collect(),
                syncing,
                last_synced: account.last_synced.clone(),
                error,
            };
        } else {
            *status = CalDavStatus {
                syncing,
                error,
                ..CalDavStatus::default()
            };
        }
        drop(status);
        self.emit_wake();
    }

    fn push_notice(&self, title: &str, message: &str) {
        self.notices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((title.to_owned(), message.to_owned()));
        self.emit_wake();
    }
}

/// Session-owned CalDAV background sync service.
pub(crate) struct CalDavService {
    shared: Arc<Shared>,
    tx: Mutex<Option<Sender<Command>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl CalDavService {
    pub(crate) fn new(
        app_data: &Path,
        keys: Arc<ProfileKeys>,
        system: Arc<dyn System>,
        language: Arc<std::sync::RwLock<LanguageChoice>>,
    ) -> Self {
        let state_file = StateFile::new(&app_data.join("caldav"));
        let (initial_state, _writable) = state_file.read();
        let shared = Arc::new(Shared {
            state_file,
            keys,
            system,
            language,
            engine: Mutex::new(None),
            status: Mutex::new(CalDavStatus::default()),
            notices: Mutex::new(Vec::new()),
            wake: Mutex::new(None),
        });
        shared.set_status_from_state(&initial_state, false, None);

        let (tx, rx) = mpsc::channel();
        let worker_shared = shared.clone();
        let handle = std::thread::Builder::new()
            .name("noura-caldav".into())
            .spawn(move || worker_loop(worker_shared, rx))
            .ok();

        Self {
            shared,
            tx: Mutex::new(handle.is_some().then_some(tx)),
            worker: Mutex::new(handle),
        }
    }

    pub(crate) fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        *self.shared.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
    }

    pub(crate) fn attach(&self, engine: Option<Arc<WorkspaceEngine>>) {
        *self.shared.engine.lock().unwrap_or_else(|e| e.into_inner()) = engine;
    }

    pub(crate) fn status(&self) -> CalDavStatus {
        self.shared
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn take_notices(&self) -> Vec<(String, String)> {
        std::mem::take(
            &mut *self
                .shared
                .notices
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    }

    pub(crate) fn connect(
        &self,
        server_url: String,
        username: String,
        password: Zeroizing<String>,
    ) {
        let workspace_id = self
            .shared
            .engine
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|engine| engine.manifest().id)
            .unwrap_or_default();
        self.send(Command::Connect {
            server_url,
            username,
            password,
            workspace_id,
        });
    }

    pub(crate) fn sync_now(&self) {
        self.send(Command::SyncNow);
    }

    pub(crate) fn disconnect(&self) {
        self.send(Command::Disconnect);
    }

    pub(crate) fn set_calendar_enabled(&self, href: &str, enabled: bool) {
        let (mut state, writable) = self.shared.state_file.read();
        if !writable {
            return;
        }
        let mut changed = false;
        if let Some(account) = state.accounts.first_mut()
            && let Some(cal) = account.calendars.iter_mut().find(|cal| cal.href == href)
            && cal.enabled != enabled
        {
            cal.enabled = enabled;
            changed = true;
        }
        if !changed {
            return;
        }
        if let Err(error) = self.shared.state_file.write(&state) {
            let msg = localized_error(&error, self.shared.lang());
            self.shared.set_status_from_state(&state, false, Some(msg));
            return;
        }
        self.shared.set_status_from_state(&state, false, None);
        if enabled {
            self.sync_now();
        }
    }

    pub(crate) fn finish_background(&self) {
        if let Some(tx) = self.tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(Command::Shutdown);
        }
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take()
            && handle.thread().id() != std::thread::current().id()
        {
            let _ = handle.join();
        }
    }

    fn send(&self, command: Command) {
        if let Some(tx) = self.tx.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(command);
        }
    }
}

fn worker_loop(shared: Arc<Shared>, rx: mpsc::Receiver<Command>) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };

    loop {
        let command = match rx.recv_timeout(SYNC_INTERVAL) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => Command::SyncNow,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match command {
            Command::Connect {
                server_url,
                username,
                password,
                workspace_id,
            } => handle_connect(
                &shared,
                &runtime,
                server_url,
                username,
                password,
                workspace_id,
            ),
            Command::SyncNow => handle_sync(&shared, &runtime),
            Command::Disconnect => handle_disconnect(&shared),
            Command::Shutdown => break,
        }
    }
}

fn handle_connect(
    shared: &Shared,
    runtime: &tokio::runtime::Runtime,
    raw_url: String,
    username: String,
    password: Zeroizing<String>,
    workspace_id: String,
) {
    let lang = shared.lang();
    let (mut state, writable) = shared.state_file.read();
    if !writable {
        shared.set_status_from_state(
            &state,
            false,
            Some(
                lang.pick(
                    "CalDAV settings were created by a newer version of Noura.",
                    "Les réglages CalDAV ont été créés par une version plus récente de Noura.",
                    "Una versión más reciente de Noura creó los ajustes de CalDAV.",
                )
                .to_owned(),
            ),
        );
        return;
    }

    let username = username.trim().to_owned();
    if username.is_empty() || password.is_empty() {
        shared.set_status_from_state(
            &state,
            false,
            Some(
                lang.pick(
                    "Enter both a username and password.",
                    "Saisissez un nom d'utilisateur et un mot de passe.",
                    "Introduce un usuario y una contraseña.",
                )
                .to_owned(),
            ),
        );
        return;
    }

    shared.set_status_from_state(&state, true, None);
    let credentials = CalDavCredentials::new(username.clone(), password.as_str());
    let client = match CalDavClient::new(credentials) {
        Ok(client) => client,
        Err(error) => {
            shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
            return;
        }
    };

    let discovery = match runtime.block_on(client.discover(&raw_url)) {
        Ok(found) => found,
        Err(error) => {
            shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
            return;
        }
    };

    if discovery.calendars.is_empty() {
        shared.set_status_from_state(
            &state,
            false,
            Some(localized_error(&CalDavError::DiscoveryFailed, lang)),
        );
        return;
    }

    let account_id = Uuid::new_v4().to_string();
    let credential_ref = format!("caldav.{account_id}");
    if shared
        .keys
        .caldav_credentials()
        .set(&credential_ref, password.as_str())
        .is_err()
    {
        shared.set_status_from_state(
            &state,
            false,
            Some(
                lang.pick(
                    "Noura couldn't save the password in the system keychain.",
                    "Noura n'a pas pu enregistrer le mot de passe dans le trousseau système.",
                    "Noura no pudo guardar la contraseña en el llavero del sistema.",
                )
                .to_owned(),
            ),
        );
        return;
    }

    // Remove any previous account password when replacing it.
    if let Some(previous) = state.accounts.first() {
        let _ = shared
            .keys
            .caldav_credentials()
            .delete(&previous.credential_ref);
    }

    state.accounts = vec![CalDavAccount {
        id: account_id,
        server_url: discovery.server_url.as_str().to_owned(),
        username,
        credential_ref,
        workspace_id,
        enabled: true,
        last_synced: None,
        calendars: discovery
            .calendars
            .into_iter()
            .map(|cal| SyncedCalendarState {
                href: cal.href,
                display_name: cal.display_name,
                color: cal.color,
                enabled: true,
                supports_events: cal.supports_events,
                supports_tasks: cal.supports_tasks,
                local_calendar_id: None,
                sync_token: None,
                ctag: None,
                events: BTreeMap::new(),
                tasks: BTreeMap::new(),
            })
            .collect(),
    }];

    if let Err(error) = shared.state_file.write(&state) {
        shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
        return;
    }

    shared.set_status_from_state(&state, false, None);
    handle_sync(shared, runtime);
}

fn handle_disconnect(shared: &Shared) {
    let (mut state, writable) = shared.state_file.read();
    for account in &state.accounts {
        let _ = shared
            .keys
            .caldav_credentials()
            .delete(&account.credential_ref);
    }
    state.accounts.clear();
    if writable {
        let _ = shared.state_file.write(&state);
    }
    shared.set_status_from_state(&state, false, None);
}

fn handle_sync(shared: &Shared, runtime: &tokio::runtime::Runtime) {
    let Some(engine) = shared
        .engine
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    else {
        return;
    };
    let (mut state, writable) = shared.state_file.read();
    if !writable || state.accounts.is_empty() {
        return;
    }
    let workspace_id = engine.manifest().id;
    let lang = shared.lang();
    let Some(account) = state.accounts.first_mut() else {
        return;
    };
    if !account.enabled
        || (!account.workspace_id.is_empty() && account.workspace_id != workspace_id)
    {
        return;
    }

    let password = match shared
        .keys
        .caldav_credentials()
        .get_optional(&account.credential_ref)
    {
        Ok(Some(secret)) if !secret.is_empty() => Zeroizing::new(secret),
        _ => {
            shared.set_status_from_state(
                &state,
                false,
                Some(
                    lang.pick(
                        "Reconnect CalDAV to restore your saved password.",
                        "Reconnectez CalDAV pour rétablir votre mot de passe.",
                        "Vuelve a conectar CalDAV para restaurar tu contraseña.",
                    )
                    .to_owned(),
                ),
            );
            return;
        }
    };

    let server_url = match normalize_server_url(&account.server_url) {
        Ok(url) => url,
        Err(error) => {
            shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
            return;
        }
    };
    let client = match CalDavClient::new(CalDavCredentials::new(
        account.username.clone(),
        password.as_str(),
    )) {
        Ok(client) => client,
        Err(error) => {
            shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
            return;
        }
    };

    shared.set_status_from_state(&state, true, None);
    let registry = calendar_types_registry();
    let time_zone = shared.system.time_zone();
    let mut conflicts = 0usize;
    let mut sync_error = None;

    let discovered_map: BTreeMap<String, RemoteCalendar> =
        match runtime.block_on(client.discover(server_url.as_str())) {
            Ok(found) => found
                .calendars
                .into_iter()
                .map(|cal| (cal.href.clone(), cal))
                .collect(),
            Err(error) => {
                shared.set_status_from_state(&state, false, Some(localized_error(&error, lang)));
                return;
            }
        };

    let account = &mut state.accounts[0];
    // Refresh metadata for discovered calendars while keeping user toggles.
    for remote in discovered_map.values() {
        if let Some(existing) = account.calendars.iter_mut().find(|c| c.href == remote.href) {
            existing.display_name = remote.display_name.clone();
            existing.color = remote.color.clone();
            existing.supports_events = remote.supports_events;
            existing.supports_tasks = remote.supports_tasks;
        } else {
            account.calendars.push(SyncedCalendarState {
                href: remote.href.clone(),
                display_name: remote.display_name.clone(),
                color: remote.color.clone(),
                enabled: false,
                supports_events: remote.supports_events,
                supports_tasks: remote.supports_tasks,
                local_calendar_id: None,
                sync_token: None,
                ctag: None,
                events: BTreeMap::new(),
                tasks: BTreeMap::new(),
            });
        }
    }

    // Track every task already bound to any collection so untracked local tasks
    // are pushed only once (to the first enabled VTODO collection).
    let mut all_tracked_task_ids: HashSet<String> = account
        .calendars
        .iter()
        .flat_map(|cal| cal.tasks.values().map(|entry| entry.object_id.clone()))
        .collect();
    let mut assigned_new_tasks = false;

    for cal_state in &mut account.calendars {
        if !cal_state.enabled {
            continue;
        }
        let Some(remote) = discovered_map.get(&cal_state.href) else {
            continue;
        };
        let push_untracked_tasks = cal_state.supports_tasks && !assigned_new_tasks;
        if cal_state.supports_tasks {
            assigned_new_tasks = true;
        }
        match sync_one_calendar(
            &client,
            runtime,
            &engine,
            &registry,
            remote,
            cal_state,
            &time_zone,
            lang,
            push_untracked_tasks,
            &mut all_tracked_task_ids,
        ) {
            Ok(c) => conflicts += c,
            Err(error) => {
                sync_error = Some(localized_error(&error, lang));
                break;
            }
        }
    }

    if sync_error.is_none() {
        account.last_synced = Some(Timestamp::now().to_string());
    }
    let _ = shared.state_file.write(&state);
    shared.set_status_from_state(&state, false, sync_error);

    if conflicts > 0 {
        let title = lang.pick("CalDAV conflict", "Conflit CalDAV", "Conflicto de CalDAV");
        let message = if conflicts == 1 {
            lang.pick(
                "Saved the server version as a copy.",
                "La version du serveur a été enregistrée en copie.",
                "La versión del servidor se guardó como una copia.",
            )
            .to_owned()
        } else {
            match lang {
                Lang::En => format!("Saved {conflicts} server versions as copies."),
                Lang::Fr => format!("{conflicts} versions du serveur enregistrées en copie."),
                Lang::Es => format!("{conflicts} versiones del servidor guardadas como copias."),
            }
        };
        shared.push_notice(title, &message);
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_one_calendar(
    client: &CalDavClient,
    runtime: &tokio::runtime::Runtime,
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    remote: &RemoteCalendar,
    cal_state: &mut SyncedCalendarState,
    time_zone: &TimeZone,
    lang: Lang,
    push_untracked_tasks: bool,
    all_tracked_task_ids: &mut HashSet<String>,
) -> Result<usize, CalDavError> {
    let local_cal_id = if cal_state.supports_events {
        Some(ensure_local_calendar(engine, registry, cal_state)?)
    } else {
        None
    };
    let mut conflicts = 0usize;

    let changes = runtime.block_on(client.list_changed(
        remote,
        cal_state.sync_token.as_deref(),
        cal_state.ctag.as_deref(),
    ))?;

    let mut fetch_hrefs = Vec::new();
    let mut deleted_hrefs = Vec::new();
    let mut next_sync_token = cal_state.sync_token.clone();

    match changes {
        CalendarChanges::Unchanged => {}
        CalendarChanges::Delta {
            changed,
            deleted_hrefs: del,
            sync_token,
        } => {
            next_sync_token = sync_token;
            deleted_hrefs = del;
            for item in changed {
                if item.href.ends_with('/') {
                    continue;
                }
                let known = cal_state
                    .events
                    .values()
                    .chain(cal_state.tasks.values())
                    .find(|ev| ev.href == item.href);
                if known.is_none_or(|ev| ev.etag != item.etag || item.etag.is_none()) {
                    fetch_hrefs.push(item.href);
                }
            }
        }
        CalendarChanges::Full { all, sync_token } => {
            next_sync_token = sync_token;
            let live_hrefs: HashSet<String> = all
                .iter()
                .filter(|item| !item.href.ends_with('/'))
                .map(|item| item.href.clone())
                .collect();
            for item in all {
                if item.href.ends_with('/') {
                    continue;
                }
                let known = cal_state
                    .events
                    .values()
                    .chain(cal_state.tasks.values())
                    .find(|ev| ev.href == item.href);
                if known.is_none_or(|ev| ev.etag != item.etag || item.etag.is_none()) {
                    fetch_hrefs.push(item.href);
                }
            }
            for ev in cal_state.events.values().chain(cal_state.tasks.values()) {
                if !live_hrefs.contains(&ev.href) {
                    deleted_hrefs.push(ev.href.clone());
                }
            }
        }
    }

    // Apply remote deletions only when local copy has no unsynced edits.
    for href in deleted_hrefs {
        if let Some(uid) = cal_state
            .events
            .iter()
            .find(|(_, ev)| ev.href == href)
            .map(|(uid, _)| uid.clone())
            && let Some(entry) = cal_state.events.remove(&uid)
            && let Ok(local) = engine.read_object(&entry.object_id)
            && semantic_hash_of_object(&local) == entry.last_synced_hash
        {
            let _ = engine.delete_object(&local.id, &local.revision);
        }
        if let Some(uid) = cal_state
            .tasks
            .iter()
            .find(|(_, entry)| entry.href == href)
            .map(|(uid, _)| uid.clone())
            && let Some(entry) = cal_state.tasks.remove(&uid)
        {
            all_tracked_task_ids.remove(&entry.object_id);
            if let Ok(local) = engine.read_object(&entry.object_id)
                && semantic_hash_of_task_object(&local) == entry.last_synced_hash
            {
                let _ = engine.delete_object(&local.id, &local.revision);
            }
        }
    }

    // Apply remote creates and updates for VEVENT and VTODO items.
    if !fetch_hrefs.is_empty() {
        let fetched = runtime.block_on(client.fetch_events(&remote.url, &fetch_hrefs))?;
        let options = ImportOptions::with_time_zone(time_zone.clone());
        for item in fetched {
            let has_vevent = item.ics.to_ascii_uppercase().contains("BEGIN:VEVENT");
            let has_vtodo = item.ics.to_ascii_uppercase().contains("BEGIN:VTODO");

            if let Some(cal_id) = local_cal_id.as_deref()
                && has_vevent
                && let Ok(parsed) = import_ics(&item.ics, &options)
                && let Some(event) = parsed.events.first()
            {
                conflicts += apply_remote_event(
                    engine,
                    registry,
                    cal_id,
                    &mut cal_state.events,
                    &item.href,
                    item.etag.clone(),
                    event,
                    lang,
                );
            }

            if cal_state.supports_tasks
                && has_vtodo
                && let Ok(parsed_tasks) = import_vtodos_ics(&item.ics, &options)
                && let Some(task) = parsed_tasks.first()
            {
                conflicts += apply_remote_task(
                    engine,
                    registry,
                    &mut cal_state.tasks,
                    all_tracked_task_ids,
                    &item.href,
                    item.etag.clone(),
                    task,
                    lang,
                );
            }
        }
    }

    // Push local event creates, edits, and deletes.
    if let Some(cal_id) = local_cal_id.as_deref() {
        conflicts += push_local_events(
            client,
            runtime,
            engine,
            registry,
            remote,
            cal_id,
            &mut cal_state.events,
            time_zone,
            lang,
        )?;
    }

    // Push local task creates, edits, and deletes.
    if cal_state.supports_tasks {
        conflicts += push_local_tasks(
            client,
            runtime,
            engine,
            registry,
            remote,
            &mut cal_state.tasks,
            all_tracked_task_ids,
            push_untracked_tasks,
            time_zone,
            lang,
        )?;
    }

    cal_state.sync_token = next_sync_token;
    cal_state.ctag = remote.ctag.clone();
    Ok(conflicts)
}

#[allow(clippy::too_many_arguments)]
fn apply_remote_event(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    local_cal_id: &str,
    events: &mut BTreeMap<String, SyncedEventState>,
    href: &str,
    etag: Option<String>,
    event: &ImportedEvent,
    lang: Lang,
) -> usize {
    let mut conflicts = 0usize;
    let uid = event.uid.clone().unwrap_or_else(|| format!("href:{href}"));
    let remote_hash = semantic_hash_of_imported(event, lang);
    let title = if event.title.trim().is_empty() {
        untitled_event(lang)
    } else {
        event.title.trim()
    };

    if let Some(entry) = events.get_mut(&uid) {
        if let Ok(local) = engine.read_object(&entry.object_id) {
            let local_hash = semantic_hash_of_object(&local);
            if local_hash == entry.last_synced_hash {
                let patch = ObjectPatch {
                    title: None,
                    body: Some(event.notes.clone()),
                    properties: event_properties_from_imported(local_cal_id, event, true),
                    remove_properties: Vec::new(),
                    expected_revision: local.revision.clone(),
                };
                match engine.update_object_checked(&local.id, patch, registry) {
                    Ok(_) => {
                        entry.href = href.to_owned();
                        entry.etag = etag;
                        entry.last_synced_hash = remote_hash;
                        entry.conflict_etag = None;
                    }
                    Err(_) => {
                        if entry.conflict_etag.as_deref() != etag.as_deref() {
                            save_server_copy(engine, registry, local_cal_id, event, lang);
                            entry.conflict_etag = etag;
                            conflicts += 1;
                        }
                    }
                }
            } else if local_hash != remote_hash {
                if entry.conflict_etag.is_none() || entry.conflict_etag != etag {
                    save_server_copy(engine, registry, local_cal_id, event, lang);
                    entry.conflict_etag = etag;
                    conflicts += 1;
                }
            } else {
                entry.href = href.to_owned();
                entry.etag = etag;
                entry.last_synced_hash = remote_hash;
                entry.conflict_etag = None;
            }
        }
    } else {
        let local_existing = engine.list_objects("event").ok().and_then(|list| {
            list.into_iter().find(|ev| {
                ev.properties.get("calendar").and_then(Value::as_str) == Some(local_cal_id)
                    && ev.properties.get("uid").and_then(Value::as_str) == Some(uid.as_str())
            })
        });
        if let Some(local) = local_existing {
            let local_hash = semantic_hash_of_object(&local);
            let conflicted = local_hash != remote_hash;
            if conflicted {
                save_server_copy(engine, registry, local_cal_id, event, lang);
                conflicts += 1;
            }
            events.insert(
                uid,
                SyncedEventState {
                    object_id: local.id,
                    href: href.to_owned(),
                    etag: etag.clone(),
                    last_synced_hash: remote_hash,
                    conflict_etag: conflicted.then_some(etag).flatten(),
                },
            );
        } else {
            let relative_path = free_event_path(
                engine,
                title,
                event.start.local_date(),
                untitled_event(lang),
            );
            let mut properties = event_properties_from_imported(local_cal_id, event, true);
            properties
                .entry("uid".to_owned())
                .or_insert_with(|| Value::String(uid.clone()));
            if let Ok(created) = engine.create_object_checked(
                CreateObjectInput {
                    object_type: "event".to_owned(),
                    title: title.to_owned(),
                    body: event.notes.clone(),
                    relative_path: Some(relative_path),
                    properties,
                },
                registry,
            ) {
                events.insert(
                    uid,
                    SyncedEventState {
                        object_id: created.value.id,
                        href: href.to_owned(),
                        etag,
                        last_synced_hash: remote_hash,
                        conflict_etag: None,
                    },
                );
            }
        }
    }
    conflicts
}

#[allow(clippy::too_many_arguments)]
fn apply_remote_task(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    tasks: &mut BTreeMap<String, SyncedEventState>,
    all_tracked_task_ids: &mut HashSet<String>,
    href: &str,
    etag: Option<String>,
    task: &ImportedTask,
    lang: Lang,
) -> usize {
    let mut conflicts = 0usize;
    let uid = task.uid.clone().unwrap_or_else(|| format!("href:{href}"));
    let remote_hash = semantic_hash_of_imported_task(task, lang);
    let title = if task.title.trim().is_empty() {
        untitled_task(lang)
    } else {
        task.title.trim()
    };

    if let Some(entry) = tasks.get_mut(&uid) {
        if let Ok(local) = engine.read_object(&entry.object_id) {
            let local_hash = semantic_hash_of_task_object(&local);
            if local_hash == entry.last_synced_hash {
                let (properties, remove_properties) = task_properties_from_imported(task, true);
                let patch = ObjectPatch {
                    title: None,
                    body: Some(task.notes.clone()),
                    properties,
                    remove_properties,
                    expected_revision: local.revision.clone(),
                };
                match engine.update_object_checked(&local.id, patch, registry) {
                    Ok(_) => {
                        entry.href = href.to_owned();
                        entry.etag = etag;
                        entry.last_synced_hash = remote_hash;
                        entry.conflict_etag = None;
                    }
                    Err(_) => {
                        if entry.conflict_etag.as_deref() != etag.as_deref() {
                            save_server_task_copy(engine, registry, task, lang);
                            entry.conflict_etag = etag;
                            conflicts += 1;
                        }
                    }
                }
            } else if local_hash != remote_hash {
                if entry.conflict_etag.is_none() || entry.conflict_etag != etag {
                    save_server_task_copy(engine, registry, task, lang);
                    entry.conflict_etag = etag;
                    conflicts += 1;
                }
            } else {
                entry.href = href.to_owned();
                entry.etag = etag;
                entry.last_synced_hash = remote_hash;
                entry.conflict_etag = None;
            }
        }
    } else {
        let local_existing = engine.list_objects("task").ok().and_then(|list| {
            list.into_iter()
                .find(|t| t.properties.get("uid").and_then(Value::as_str) == Some(uid.as_str()))
        });
        if let Some(local) = local_existing {
            let local_hash = semantic_hash_of_task_object(&local);
            let conflicted = local_hash != remote_hash;
            if conflicted {
                save_server_task_copy(engine, registry, task, lang);
                conflicts += 1;
            }
            all_tracked_task_ids.insert(local.id.clone());
            tasks.insert(
                uid,
                SyncedEventState {
                    object_id: local.id,
                    href: href.to_owned(),
                    etag: etag.clone(),
                    last_synced_hash: remote_hash,
                    conflict_etag: conflicted.then_some(etag).flatten(),
                },
            );
        } else {
            let relative_path = free_task_path(engine, title, untitled_task(lang));
            let (mut properties, _) = task_properties_from_imported(task, true);
            properties
                .entry("uid".to_owned())
                .or_insert_with(|| Value::String(uid.clone()));
            if let Ok(created) = engine.create_object_checked(
                CreateObjectInput {
                    object_type: "task".to_owned(),
                    title: title.to_owned(),
                    body: task.notes.clone(),
                    relative_path: Some(relative_path),
                    properties,
                },
                registry,
            ) {
                all_tracked_task_ids.insert(created.value.id.clone());
                tasks.insert(
                    uid,
                    SyncedEventState {
                        object_id: created.value.id,
                        href: href.to_owned(),
                        etag,
                        last_synced_hash: remote_hash,
                        conflict_etag: None,
                    },
                );
            }
        }
    }
    conflicts
}

#[allow(clippy::too_many_arguments)]
fn push_local_events(
    client: &CalDavClient,
    runtime: &tokio::runtime::Runtime,
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    remote: &RemoteCalendar,
    local_cal_id: &str,
    events: &mut BTreeMap<String, SyncedEventState>,
    time_zone: &TimeZone,
    lang: Lang,
) -> Result<usize, CalDavError> {
    let mut conflicts = 0usize;
    let local_events: Vec<WorkspaceObject> = engine
        .list_objects("event")
        .map_err(|_| CalDavError::StateIo)?
        .into_iter()
        .filter(|ev| ev.properties.get("calendar").and_then(Value::as_str) == Some(local_cal_id))
        .collect();
    let local_by_id: BTreeMap<String, &WorkspaceObject> =
        local_events.iter().map(|ev| (ev.id.clone(), ev)).collect();

    let missing_uids: Vec<String> = events
        .iter()
        .filter(|(_, entry)| !local_by_id.contains_key(&entry.object_id))
        .map(|(uid, _)| uid.clone())
        .collect();
    for uid in missing_uids {
        let Some(entry) = events.get(&uid).cloned() else {
            continue;
        };
        let Ok(url) = resolve_href(&remote.url, &entry.href) else {
            events.remove(&uid);
            continue;
        };
        match runtime.block_on(client.delete_event(&url, entry.etag.as_deref()))? {
            DeleteOutcome::Deleted | DeleteOutcome::Conflict => {
                events.remove(&uid);
            }
        }
    }

    for local in &local_events {
        let known_uid = events
            .iter()
            .find(|(_, entry)| entry.object_id == local.id)
            .map(|(uid, _)| uid.clone());
        let local_hash = semantic_hash_of_object(local);

        if let Some(uid) = known_uid {
            let Some(entry) = events.get_mut(&uid) else {
                continue;
            };
            if local_hash == entry.last_synced_hash || entry.conflict_etag.is_some() {
                continue;
            }
            let Some(ics) = export_object_ics(&uid, local, time_zone) else {
                continue;
            };
            let url = resolve_href(&remote.url, &entry.href)?;
            match runtime.block_on(client.put_event(&url, &ics, entry.etag.as_deref()))? {
                PutOutcome::Saved { etag } => {
                    entry.etag = etag.or_else(|| entry.etag.clone());
                    entry.last_synced_hash = local_hash;
                    entry.conflict_etag = None;
                }
                PutOutcome::Conflict => {
                    if let Ok(fetched) = runtime.block_on(
                        client.fetch_events(&remote.url, std::slice::from_ref(&entry.href)),
                    ) && let Some(server_item) = fetched.first()
                        && let Ok(parsed) = import_ics(
                            &server_item.ics,
                            &ImportOptions::with_time_zone(time_zone.clone()),
                        )
                        && let Some(server_event) = parsed.events.first()
                        && entry.conflict_etag != server_item.etag
                    {
                        save_server_copy(engine, registry, local_cal_id, server_event, lang);
                        entry.conflict_etag = server_item.etag.clone();
                        conflicts += 1;
                    }
                }
            }
        } else {
            let uid = ensure_object_uid(engine, registry, local)?;
            let Some(ics) = export_object_ics(&uid, local, time_zone) else {
                continue;
            };
            let filename = safe_ics_filename(&uid);
            let href = format!("{}/{filename}.ics", remote.url.path().trim_end_matches('/'));
            let url = resolve_href(&remote.url, &href)?;
            if let PutOutcome::Saved { etag } =
                runtime.block_on(client.put_event(&url, &ics, None))?
            {
                events.insert(
                    uid,
                    SyncedEventState {
                        object_id: local.id.clone(),
                        href,
                        etag,
                        last_synced_hash: local_hash,
                        conflict_etag: None,
                    },
                );
            }
        }
    }
    Ok(conflicts)
}

#[allow(clippy::too_many_arguments)]
fn push_local_tasks(
    client: &CalDavClient,
    runtime: &tokio::runtime::Runtime,
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    remote: &RemoteCalendar,
    tasks: &mut BTreeMap<String, SyncedEventState>,
    all_tracked_task_ids: &mut HashSet<String>,
    push_untracked_tasks: bool,
    time_zone: &TimeZone,
    lang: Lang,
) -> Result<usize, CalDavError> {
    let mut conflicts = 0usize;
    let local_tasks: Vec<WorkspaceObject> = engine
        .list_objects("task")
        .map_err(|_| CalDavError::StateIo)?;
    let local_by_id: BTreeMap<String, &WorkspaceObject> =
        local_tasks.iter().map(|t| (t.id.clone(), t)).collect();

    let missing_uids: Vec<String> = tasks
        .iter()
        .filter(|(_, entry)| !local_by_id.contains_key(&entry.object_id))
        .map(|(uid, _)| uid.clone())
        .collect();
    for uid in missing_uids {
        let Some(entry) = tasks.get(&uid).cloned() else {
            continue;
        };
        all_tracked_task_ids.remove(&entry.object_id);
        let Ok(url) = resolve_href(&remote.url, &entry.href) else {
            tasks.remove(&uid);
            continue;
        };
        match runtime.block_on(client.delete_event(&url, entry.etag.as_deref()))? {
            DeleteOutcome::Deleted | DeleteOutcome::Conflict => {
                tasks.remove(&uid);
            }
        }
    }

    for local in &local_tasks {
        let known_uid = tasks
            .iter()
            .find(|(_, entry)| entry.object_id == local.id)
            .map(|(uid, _)| uid.clone());
        let local_hash = semantic_hash_of_task_object(local);

        if let Some(uid) = known_uid {
            let Some(entry) = tasks.get_mut(&uid) else {
                continue;
            };
            if local_hash == entry.last_synced_hash || entry.conflict_etag.is_some() {
                continue;
            }
            let ics = export_task_object_ics(&uid, local, time_zone);
            let url = resolve_href(&remote.url, &entry.href)?;
            match runtime.block_on(client.put_event(&url, &ics, entry.etag.as_deref()))? {
                PutOutcome::Saved { etag } => {
                    entry.etag = etag.or_else(|| entry.etag.clone());
                    entry.last_synced_hash = local_hash;
                    entry.conflict_etag = None;
                }
                PutOutcome::Conflict => {
                    if let Ok(fetched) = runtime.block_on(
                        client.fetch_events(&remote.url, std::slice::from_ref(&entry.href)),
                    ) && let Some(server_item) = fetched.first()
                        && let Ok(parsed) = import_vtodos_ics(
                            &server_item.ics,
                            &ImportOptions::with_time_zone(time_zone.clone()),
                        )
                        && let Some(server_task) = parsed.first()
                        && entry.conflict_etag != server_item.etag
                    {
                        save_server_task_copy(engine, registry, server_task, lang);
                        entry.conflict_etag = server_item.etag.clone();
                        conflicts += 1;
                    }
                }
            }
        } else if push_untracked_tasks && !all_tracked_task_ids.contains(&local.id) {
            let uid = ensure_object_uid(engine, registry, local)?;
            let ics = export_task_object_ics(&uid, local, time_zone);
            let filename = safe_ics_filename(&uid);
            let href = format!("{}/{filename}.ics", remote.url.path().trim_end_matches('/'));
            let url = resolve_href(&remote.url, &href)?;
            if let PutOutcome::Saved { etag } =
                runtime.block_on(client.put_event(&url, &ics, None))?
            {
                all_tracked_task_ids.insert(local.id.clone());
                tasks.insert(
                    uid,
                    SyncedEventState {
                        object_id: local.id.clone(),
                        href,
                        etag,
                        last_synced_hash: local_hash,
                        conflict_etag: None,
                    },
                );
            }
        }
    }
    Ok(conflicts)
}

fn ensure_object_uid(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    object: &WorkspaceObject,
) -> Result<String, CalDavError> {
    if let Some(existing) = object
        .properties
        .get("uid")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(existing.to_owned());
    }
    let generated = format!("{}@noura.app", object.id);
    let mut props = BTreeMap::new();
    props.insert("uid".to_owned(), Value::String(generated.clone()));
    let _ = engine.update_object_checked(
        &object.id,
        ObjectPatch {
            title: None,
            body: None,
            properties: props,
            remove_properties: Vec::new(),
            expected_revision: object.revision.clone(),
        },
        registry,
    );
    Ok(generated)
}

fn ensure_local_calendar(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    cal_state: &mut SyncedCalendarState,
) -> Result<String, CalDavError> {
    if let Some(id) = &cal_state.local_calendar_id
        && engine.read_object(id).is_ok()
    {
        return Ok(id.clone());
    }
    let existing = engine
        .list_objects("calendar")
        .map_err(|_| CalDavError::StateIo)?;
    let id = create_calendar(
        engine,
        registry,
        &cal_state.display_name,
        &cal_state.color,
        &existing,
    )
    .map_err(|_| CalDavError::StateIo)?;
    cal_state.local_calendar_id = Some(id.clone());
    Ok(id)
}

fn save_server_copy(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    calendar_id: &str,
    event: &ImportedEvent,
    lang: Lang,
) {
    let base = if event.title.trim().is_empty() {
        untitled_event(lang)
    } else {
        event.title.trim()
    };
    let suffix = lang.pick(
        "(server copy)",
        "(copie du serveur)",
        "(copia del servidor)",
    );
    let copy_title = format!("{base} {suffix}");
    let path = free_event_path(engine, &copy_title, event.start.local_date(), &copy_title);
    // Omit `uid` on conflict copies so they never collide with the local original.
    let properties = event_properties_from_imported(calendar_id, event, false);
    let _ = engine.create_object_checked(
        CreateObjectInput {
            object_type: "event".to_owned(),
            title: copy_title,
            body: event.notes.clone(),
            relative_path: Some(path),
            properties,
        },
        registry,
    );
}

fn save_server_task_copy(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    task: &ImportedTask,
    lang: Lang,
) {
    let base = if task.title.trim().is_empty() {
        untitled_task(lang)
    } else {
        task.title.trim()
    };
    let suffix = lang.pick(
        "(server copy)",
        "(copie du serveur)",
        "(copia del servidor)",
    );
    let copy_title = format!("{base} {suffix}");
    let path = free_task_path(engine, &copy_title, &copy_title);
    // Omit `uid` on conflict copies so they never collide with the local original.
    let (properties, _) = task_properties_from_imported(task, false);
    let _ = engine.create_object_checked(
        CreateObjectInput {
            object_type: "task".to_owned(),
            title: copy_title,
            body: task.notes.clone(),
            relative_path: Some(path),
            properties,
        },
        registry,
    );
}

fn export_task_object_ics(uid: &str, object: &WorkspaceObject, time_zone: &TimeZone) -> String {
    let status = TaskStatus::from_noura_str(
        object
            .properties
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("todo"),
    );
    let priority = object
        .properties
        .get("priority")
        .and_then(Value::as_str)
        .unwrap_or("medium");
    let due = object
        .properties
        .get("due")
        .and_then(Value::as_str)
        .and_then(parse_event_time_str);
    let tz_name = object
        .properties
        .get("time_zone")
        .and_then(Value::as_str)
        .or_else(|| {
            due.filter(|d| !d.is_all_day())
                .and_then(|_| time_zone.iana_name())
        });
    let repeat = object.properties.get("repeat").and_then(Value::as_str);
    let repeat_except: Vec<Date> = object
        .properties
        .get("repeat_except")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let reminder = object.properties.get("reminder").and_then(Value::as_str);
    let now = Timestamp::now();
    let completed_at = (status == TaskStatus::Done).then_some(now);

    export_task_ics(&ExportTask {
        uid,
        title: &object.title,
        notes: &object.body,
        status,
        priority,
        due,
        time_zone: tz_name,
        repeat,
        repeat_except: &repeat_except,
        reminder,
        completed_at,
        dtstamp: now,
    })
}

fn semantic_hash_of_imported_task(task: &ImportedTask, lang: Lang) -> String {
    let title = if task.title.trim().is_empty() {
        untitled_task(lang)
    } else {
        task.title.trim()
    };
    let due = task.due.map(|d| d.to_noura_string());
    task_semantic_hash(&TaskSnapshot {
        title,
        notes: &task.notes,
        status: task.status.as_noura_str(),
        priority: task.priority.as_noura_str(),
        due: due.as_deref(),
        time_zone: task.time_zone.as_deref(),
        repeat: task.repeat.as_deref(),
        repeat_except: &task.repeat_except,
        reminder: task.reminder.as_deref(),
    })
}

fn semantic_hash_of_task_object(object: &WorkspaceObject) -> String {
    let status = object
        .properties
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("todo");
    let priority = object
        .properties
        .get("priority")
        .and_then(Value::as_str)
        .unwrap_or("medium");
    let due = object.properties.get("due").and_then(Value::as_str);
    let time_zone = object.properties.get("time_zone").and_then(Value::as_str);
    let repeat = object.properties.get("repeat").and_then(Value::as_str);
    let repeat_except: Vec<Date> = object
        .properties
        .get("repeat_except")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let reminder = object.properties.get("reminder").and_then(Value::as_str);
    task_semantic_hash(&TaskSnapshot {
        title: object.title.trim(),
        notes: &object.body,
        status,
        priority,
        due,
        time_zone,
        repeat,
        repeat_except: &repeat_except,
        reminder,
    })
}

fn safe_ics_filename(uid: &str) -> String {
    let cleaned: String = uid
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .take(80)
        .collect();
    if cleaned.is_empty() {
        Uuid::new_v4().to_string()
    } else {
        cleaned
    }
}

fn parse_event_time_str(raw: &str) -> Option<EventTime> {
    let raw = raw.trim();
    if raw.len() == 10 {
        return raw.parse::<Date>().ok().map(EventTime::AllDay);
    }
    let timestamp: Timestamp = raw.parse().ok()?;
    let offset = parse_rfc3339_offset(raw).unwrap_or(Offset::UTC);
    Some(EventTime::Timed { timestamp, offset })
}

fn parse_rfc3339_offset(raw: &str) -> Option<Offset> {
    if raw.ends_with(['Z', 'z']) {
        return Some(Offset::UTC);
    }
    let at = raw.len().checked_sub(6)?;
    let (sign, rest) = raw.get(at..)?.split_at_checked(1)?;
    let (hours, minutes) = rest.split_once(':')?;
    let seconds = hours.parse::<i32>().ok()?.checked_mul(3600)?
        + minutes.parse::<i32>().ok()?.checked_mul(60)?;
    match sign {
        "-" => Offset::from_seconds(-seconds).ok(),
        "+" => Offset::from_seconds(seconds).ok(),
        _ => None,
    }
}

fn export_object_ics(uid: &str, object: &WorkspaceObject, time_zone: &TimeZone) -> Option<String> {
    let start_str = object.properties.get("start")?.as_str()?;
    let start = parse_event_time_str(start_str)?;
    let end = object
        .properties
        .get("end")
        .and_then(Value::as_str)
        .and_then(parse_event_time_str);
    let tz_name = object
        .properties
        .get("time_zone")
        .and_then(Value::as_str)
        .or_else(|| {
            (!start.is_all_day())
                .then(|| time_zone.iana_name())
                .flatten()
        });
    let repeat = object.properties.get("repeat").and_then(Value::as_str);
    let repeat_except: Vec<Date> = object
        .properties
        .get("repeat_except")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let repeat_changes: Vec<EventChange> = object
        .properties
        .get("repeat_changes")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let obj = item.as_object()?;
                    let date = obj.get("date")?.as_str()?.parse().ok()?;
                    let start = parse_event_time_str(obj.get("start")?.as_str()?)?;
                    let end = obj
                        .get("end")
                        .and_then(Value::as_str)
                        .and_then(parse_event_time_str);
                    let title = obj.get("title").and_then(Value::as_str).map(str::to_owned);
                    Some(EventChange {
                        date,
                        start,
                        end,
                        title,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let reminder = object.properties.get("reminder").and_then(Value::as_str);
    let location = object.properties.get("location").and_then(Value::as_str);

    Some(export_event_ics(&ExportEvent {
        uid,
        title: &object.title,
        start,
        end,
        time_zone: tz_name,
        notes: &object.body,
        location,
        repeat,
        repeat_except: &repeat_except,
        repeat_changes: &repeat_changes,
        reminder,
        dtstamp: Timestamp::now(),
        sequence: None,
    }))
}

fn semantic_hash_of_imported(event: &ImportedEvent, lang: Lang) -> String {
    let title = if event.title.trim().is_empty() {
        untitled_event(lang)
    } else {
        event.title.trim()
    };
    let end = event.end_string();
    let changes_json = serde_json::to_string(
        &event
            .repeat_changes
            .iter()
            .map(|c| {
                let mut map = serde_json::Map::new();
                map.insert("date".to_owned(), Value::String(c.date.to_string()));
                map.insert("start".to_owned(), Value::String(c.start.to_noura_string()));
                if let Some(end) = c.end {
                    map.insert("end".to_owned(), Value::String(end.to_noura_string()));
                }
                if let Some(title) = &c.title {
                    map.insert("title".to_owned(), Value::String(title.clone()));
                }
                Value::Object(map)
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_default();
    event_semantic_hash(&EventSnapshot {
        title,
        start: &event.start_string(),
        end: end.as_deref(),
        notes: &event.notes,
        time_zone: event.time_zone.as_deref(),
        repeat: event.repeat.as_deref(),
        repeat_except: &event.repeat_except,
        repeat_changes_json: &changes_json,
        reminder: event.reminder.as_deref(),
    })
}

fn semantic_hash_of_object(object: &WorkspaceObject) -> String {
    let start = object
        .properties
        .get("start")
        .and_then(Value::as_str)
        .unwrap_or("");
    let end = object.properties.get("end").and_then(Value::as_str);
    let time_zone = object.properties.get("time_zone").and_then(Value::as_str);
    let repeat = object.properties.get("repeat").and_then(Value::as_str);
    let repeat_except: Vec<Date> = object
        .properties
        .get("repeat_except")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let changes_json = object
        .properties
        .get("repeat_changes")
        .and_then(|v| serde_json::to_string(v).ok())
        .unwrap_or_else(|| "[]".to_owned());
    let reminder = object.properties.get("reminder").and_then(Value::as_str);
    event_semantic_hash(&EventSnapshot {
        title: object.title.trim(),
        start,
        end,
        notes: &object.body,
        time_zone,
        repeat,
        repeat_except: &repeat_except,
        repeat_changes_json: &changes_json,
        reminder,
    })
}

fn localized_error(error: &CalDavError, lang: Lang) -> String {
    match error {
        CalDavError::InsecureUrl => lang
            .pick(
                "Use https:// for remote CalDAV servers; http:// works only on local networks.",
                "Utilisez https:// pour les serveurs CalDAV distants ; http:// ne marche qu'en réseau local.",
                "Usa https:// para servidores CalDAV remotos; http:// solo funciona en redes locales.",
            )
            .to_owned(),
        CalDavError::InsecureRedirect => lang
            .pick(
                "The server redirected from HTTPS to HTTP, so Noura stopped.",
                "Le serveur a redirigé de HTTPS vers HTTP. Noura a arrêté la requête.",
                "El servidor redirigió de HTTPS a HTTP, así que Noura se detuvo.",
            )
            .to_owned(),
        CalDavError::TooManyRedirects => lang
            .pick(
                "The server redirected too many times. Check the address.",
                "Le serveur a trop redirigé. Vérifiez l'adresse.",
                "El servidor redirigió demasiadas veces. Revisa la dirección.",
            )
            .to_owned(),
        CalDavError::Unauthorized => lang
            .pick(
                "The server rejected that username or password.",
                "Le serveur a refusé ce nom d'utilisateur ou mot de passe.",
                "El servidor rechazó ese usuario o contraseña.",
            )
            .to_owned(),
        CalDavError::DiscoveryFailed => lang
            .pick(
                "Noura couldn't find any calendars at that address.",
                "Noura n'a trouvé aucun calendrier à cette adresse.",
                "Noura no encontró calendarios en esa dirección.",
            )
            .to_owned(),
        CalDavError::Network => lang
            .pick(
                "Noura couldn't reach the CalDAV server. Check your connection.",
                "Noura n'a pas pu joindre le serveur CalDAV. Vérifiez votre connexion.",
                "Noura no pudo conectar con el servidor CalDAV. Revisa tu conexión.",
            )
            .to_owned(),
        CalDavError::MalformedResponse => lang
            .pick(
                "The CalDAV server returned an unexpected response.",
                "Le serveur CalDAV a renvoyé une réponse inattendue.",
                "El servidor CalDAV devolvió una respuesta inesperada.",
            )
            .to_owned(),
        CalDavError::ResponseTooLarge => lang
            .pick(
                "The CalDAV server sent a response that was too large.",
                "Le serveur CalDAV a envoyé une réponse trop volumineuse.",
                "El servidor CalDAV envió una respuesta demasiado grande.",
            )
            .to_owned(),
        CalDavError::HttpStatus(code) => match lang {
            Lang::En => format!("The CalDAV server returned HTTP {code}. Try again later."),
            Lang::Fr => format!("Le serveur CalDAV a renvoyé HTTP {code}. Réessayez plus tard."),
            Lang::Es => format!("El servidor CalDAV devolvió HTTP {code}. Inténtalo más tarde."),
        },
        CalDavError::StateIo => lang
            .pick(
                "Noura couldn't save CalDAV state on this device.",
                "Noura n'a pas pu enregistrer l'état CalDAV sur cet appareil.",
                "Noura no pudo guardar el estado de CalDAV en este dispositivo.",
            )
            .to_owned(),
        CalDavError::InvalidUrl(msg) => {
            if lang == Lang::En {
                msg.clone()
            } else {
                lang.pick(
                    "Enter a valid CalDAV server address.",
                    "Saisissez une adresse de serveur CalDAV valide.",
                    "Introduce una dirección de servidor CalDAV válida.",
                )
                .to_owned()
            }
        }
    }
}
