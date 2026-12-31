//! The Workspace sync section's state (docs/workspace-format/sync-v2.md
//! §15, §16): whether the open workspace syncs, whether sync runs or you
//! paused it, the conflicts that wait for you, the last error and the last
//! successful sync. [`FolderSyncScreen::standing`] sums them up in one line.
//!
//! [`FolderSyncScreen`] is plain view state that `app-ui` draws; what you do
//! there arrives as a [`FolderSyncAction`] at the [`FolderSyncBackend`] the
//! app runs with. The desktop's [`LiveAccount`](crate::account::live) runs
//! the open workspace's sync rounds next to the account; tests supply a
//! fake.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

pub use local_core::WorkspaceEngine;
pub use sync_protocol::types::Id;

use crate::i18n::Lang;
pub use crate::sync::workspace::Usage;
pub use crate::sync::workspace::gains::Shown;
pub use crate::sync::workspace::rebuild::HeldChoice;
pub use crate::sync::workspace::state::OpKey;
use crate::sync::workspace::{SkipWhy, Status};

/// Where the open workspace's sync stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FolderSyncPhase {
    /// No workspace is open, or this computer has no sync account yet.
    #[default]
    Unavailable,
    /// The workspace doesn't sync; its files stay on this computer.
    Off,
    /// Sync runs.
    On,
    /// You paused sync.
    Paused,
    /// This computer holds a device of your account, but the sync server
    /// can't be reached yet, and Noura keeps trying.
    Unreachable,
    /// The folder is a copy of a synced folder, or its journal names
    /// another replica: it syncs once you connect it (§15).
    NotConnected,
    /// The server lost the account this folder synced under, and the
    /// restore notice offers the way back (§14).
    AccountLost,
}

/// One version of a conflicted file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchEntry {
    /// Whose version it is, such as `This computer`.
    pub name: String,
    /// What the button that keeps it does, in full.
    pub label: String,
    /// Whether this version deletes the file.
    pub deletes: bool,
    /// The first lines this version has and the others don't, so you see
    /// what you choose between. Empty for a file that isn't text.
    pub only: Vec<String>,
    /// Its position, which choosing names.
    pub key: OpKey,
}

impl BranchEntry {
    /// Localizes only Noura's synthetic branch labels (`"This computer"`,
    /// `"Your other device"`, `"The other person"`, `"Device <8hex>"`); a
    /// member's own display name stays verbatim.
    pub fn name_in(&self, lang: Lang) -> std::borrow::Cow<'_, str> {
        let synthetic = matches!(
            self.name.as_str(),
            "This computer" | "Your other device" | "The other person"
        ) || self
            .name
            .strip_prefix("Device ")
            .is_some_and(|id| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        if synthetic {
            lang.message(&self.name)
        } else {
            std::borrow::Cow::Borrowed(&self.name)
        }
    }
}

/// A file whose devices disagree, waiting for you to choose (§16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictEntry {
    /// The object.
    pub rid: Id,
    /// The path this device shows.
    pub path: String,
    /// Its versions.
    pub branches: Vec<BranchEntry>,
}

/// A local version held after the folder synced without its journal,
/// waiting for you to choose (§15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldEntry {
    /// The object.
    pub rid: Id,
    /// Where the file sits.
    pub path: String,
    /// Whether it may hold text from a restricted folder, which more people
    /// could read if it synced (§9).
    pub copy: bool,
    /// What the question is about, which your answer covers and nothing
    /// else.
    pub shown: Shown,
}

impl HeldEntry {
    /// What the group of these says.
    pub fn title(lang: Lang) -> &'static str {
        lang.pick(
            "Versions to check",
            "Versions à vérifier",
            "Versiones por revisar",
        )
    }

    /// What the row asks about.
    pub fn line(&self, lang: Lang) -> String {
        let path = &self.path;
        if self.copy {
            return match lang {
                Lang::En => format!(
                    "{path} may contain something from a restricted folder. If it syncs, people outside that folder can read it."
                ),
                Lang::Fr => format!(
                    "{path} contient peut-être des éléments d\u{2019}un dossier restreint. Si vous synchronisez ce fichier, des personnes sans accès à ce dossier pourront le lire."
                ),
                Lang::Es => format!(
                    "{path} puede tener contenido de una carpeta restringida. Si lo sincronizas, podrán leerlo personas sin acceso a esa carpeta."
                ),
            };
        }
        match lang {
            Lang::En => format!("{path} differs from the synced version:"),
            Lang::Fr => format!("{path} diffère de la version synchronisée :"),
            Lang::Es => format!("{path} difiere de la versión sincronizada:"),
        }
    }

    /// What you can answer, and what each button says.
    pub fn choices(&self, lang: Lang) -> Vec<(&'static str, HeldChoice)> {
        if self.copy {
            return vec![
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
        }
        vec![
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
                lang.pick("Keep both", "Garder les deux", "Conservar ambas"),
                HeldChoice::KeepBoth,
            ),
        ]
    }
}

/// A folder whose files wait until you confirm who may see them (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldRootEntry {
    /// The folder.
    pub folder: String,
    /// The files beneath it.
    pub files: Vec<String>,
    /// How many people would see them in the workspace.
    pub people: usize,
    /// The domain whose `.noura-domain` file this computer can write again
    /// to end the wait.
    pub restore: Option<Id>,
}

/// A version an earlier journal kept for review (§15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchivedEntry {
    /// Its place in the list, which restoring names.
    pub index: usize,
    /// The path the version had.
    pub path: String,
}

/// A note whose edits stopped merging on this computer, waiting for you
/// (§22).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedNoteEntry {
    /// The object.
    pub rid: Id,
    /// The note's path.
    pub path: String,
    /// Whether a rename took the note outside its folder, rather than a
    /// collaborator's edit stopping it from merging.
    pub outside: bool,
}

/// What sync is doing right now, while [`Standing::Syncing`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncProgressPhase {
    /// Scanning local files or checking the server for changes.
    Checking,
    /// Uploading local files and changes.
    Uploading,
    /// Downloading remote files and updates.
    Downloading,
}

/// Real-time progress while sync is actively working.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncProgress {
    /// Which step sync is in.
    pub phase: SyncProgressPhase,
    /// Files finished in this sync burst.
    pub done_files: usize,
    /// Total files in this sync burst, or 0 when not known yet.
    pub total_files: usize,
    /// Bytes transferred in this sync burst.
    pub done_bytes: u64,
    /// Total bytes to transfer in this sync burst, or 0 when not known yet.
    pub total_bytes: u64,
    /// Recent network transfer rate in bytes per second, once enough data
    /// has moved to measure it.
    pub bytes_per_sec: Option<u64>,
}

impl SyncProgress {
    /// How far along the current transfer is, from `0.0` to `1.0`, or
    /// `None` when the total isn't known yet.
    pub fn fraction(&self) -> Option<f32> {
        if self.total_bytes > 0 {
            let done = self.done_bytes.min(self.total_bytes) as f64;
            Some((done / self.total_bytes as f64) as f32)
        } else if self.total_files > 0 {
            let done = self.done_files.min(self.total_files) as f64;
            Some((done / self.total_files as f64) as f32)
        } else {
            None
        }
    }

    /// The short status headline for this progress step in `lang`.
    pub fn headline_in(&self, lang: Lang) -> String {
        match self.phase {
            SyncProgressPhase::Checking => lang
                .pick(
                    "Checking files…",
                    "Vérification des fichiers…",
                    "Comprobando archivos…",
                )
                .to_owned(),
            SyncProgressPhase::Uploading => match self.total_files {
                0 => lang.pick("Uploading…", "Envoi…", "Subiendo…").to_owned(),
                1 => lang
                    .pick(
                        "Uploading 1 file",
                        "Envoi d'un fichier",
                        "Subiendo 1 archivo",
                    )
                    .to_owned(),
                total => {
                    let done = self.done_files.min(total);
                    crate::format_in!(
                        lang,
                        "Uploading {done} of {total} files",
                        "Envoi de {done} sur {total} fichiers",
                        "Subiendo {done} de {total} archivos"
                    )
                }
            },
            SyncProgressPhase::Downloading => match self.total_files {
                0 => lang
                    .pick(
                        "Downloading updates…",
                        "Téléchargement des mises à jour…",
                        "Descargando actualizaciones…",
                    )
                    .to_owned(),
                1 => lang
                    .pick(
                        "Downloading 1 file",
                        "Téléchargement d'un fichier",
                        "Descargando 1 archivo",
                    )
                    .to_owned(),
                total => {
                    let done = self.done_files.min(total);
                    crate::format_in!(
                        lang,
                        "Downloading {done} of {total} files",
                        "Téléchargement de {done} sur {total} fichiers",
                        "Descargando {done} de {total} archivos"
                    )
                }
            },
        }
    }

    /// The muted transfer details beneath the bar in `lang`, when bytes
    /// have been counted or transferred.
    pub fn detail_in(&self, lang: Lang) -> Option<String> {
        let amount = if self.total_bytes > 0 {
            let done = size(self.done_bytes.min(self.total_bytes), lang);
            let total = size(self.total_bytes, lang);
            crate::format_in!(
                lang,
                "{done} of {total}",
                "{done} sur {total}",
                "{done} de {total}"
            )
        } else if self.done_bytes > 0 {
            size(self.done_bytes, lang)
        } else {
            return None;
        };
        match self.bytes_per_sec.filter(|&speed| speed > 0) {
            Some(speed) => Some(format!("{amount} \u{00B7} {}", rate(speed, lang))),
            None => Some(amount),
        }
    }
}

/// What the Workspace sync section shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderSyncScreen {
    /// Where sync stands.
    pub phase: FolderSyncPhase,
    /// The changes waiting to upload.
    pub pending: usize,
    /// Whether sync hasn't caught up yet or is actively working.
    pub syncing: bool,
    /// Real-time progress while sync is actively working.
    pub progress: Option<SyncProgress>,
    /// The conflicts waiting for you.
    pub conflicts: Vec<ConflictEntry>,
    /// The notes whose edits stopped merging.
    pub stopped_notes: Vec<StoppedNoteEntry>,
    /// Collaborators' edits that didn't reach a note, one line each,
    /// naming the device that signed each (§22).
    pub text_reviews: Vec<String>,
    /// The local versions held for review.
    pub held: Vec<HeldEntry>,
    /// The folders whose files wait for you.
    pub held_roots: Vec<HeldRootEntry>,
    /// The versions an earlier journal kept.
    pub archived: Vec<ArchivedEntry>,
    /// The versions from other devices that didn't open, one line each,
    /// naming the device that signed each (§13).
    pub unreadable: Vec<String>,
    /// Whether sync holds your changes after a device left your account,
    /// until the workspace records it and changes its key (§9).
    pub removal_hold: bool,
    /// Whether a device left your account but the workspace is too full to
    /// record it, so that device keeps reading new changes (§9).
    pub removal_over_limit: bool,
    /// What ended sync for this computer, when a change took its access
    /// to the workspace (§15).
    pub ended: Option<String>,
    /// The files sync leaves out, one line each.
    pub skipped: Vec<String>,
    /// The chats that stay on this computer since they may quote a
    /// restricted folder, each by its folder with its title (§9).
    pub chats_here: Vec<(String, String)>,
    /// What waits for you in the Members section, which the window says
    /// once wherever you are (§9).
    pub attention: Option<String>,
    /// The files and folders behind [`Self::attention`], so the window says
    /// it again when another one waits.
    pub waiting: BTreeSet<String>,
    /// The workspace's storage against its quota (§20).
    pub usage: Option<Usage>,
    /// Whether usage stands above the quota, so changes wait.
    pub over_quota: bool,
    /// What the app says when the workspace is over its owner's plan, so
    /// changes wait on this computer (§20).
    pub over_plan: Option<String>,
    /// Changes the server refused for lack of space, which stay on this
    /// computer until space frees up (§20).
    pub waiting_for_space: usize,
    /// Files deleted on another device while this computer was away, which
    /// wait for you (§18).
    pub deleted_away: Vec<String>,
    /// What a server restore did here, when it needs your attention.
    pub restore: Option<RestoreNotice>,
    /// Whether this device's account owns the workspace, so you can set
    /// it up again even when this device found nothing lost (§14).
    pub can_set_up_again: bool,
    /// Whether this device's account owns the workspace and may delete its
    /// synced copy from the server, while sync runs or stays off.
    pub can_delete_remote: bool,
    /// Whether this workspace's synced copy was deleted from the server.
    pub deleted: bool,
    /// Whether deleting the synced copy is running.
    pub deleting_synced_copy: bool,
    /// The workspaces of your account that this empty folder can download
    /// instead of starting a new one.
    pub on_account: Vec<(Id, String)>,
    /// What went wrong last, for you to read.
    pub last_error: Option<String>,
    /// When the last round finished without an error, in Unix seconds.
    pub last_success: Option<u64>,
    /// Whether an action is running.
    pub busy: bool,
}

/// Where a workspace that syncs stands, which Settings says in one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Something is wrong, so changes wait.
    Problem,
    /// You paused sync.
    Paused,
    /// Something needs your answer.
    Waiting,
    /// Changes are on their way.
    Syncing,
    /// Every change that syncs went through.
    UpToDate,
}

impl FolderSyncScreen {
    /// Where sync stands, by what matters most to you: what's wrong comes
    /// before anything else.
    pub fn standing(&self) -> Standing {
        let asks = !self.conflicts.is_empty()
            || !self.stopped_notes.is_empty()
            || !self.held.is_empty()
            || !self.held_roots.is_empty()
            || !self.deleted_away.is_empty()
            || !self.waiting.is_empty();
        let held_back = self.over_plan.is_some() || self.over_quota || self.waiting_for_space > 0;
        if self.last_error.is_some() {
            Standing::Problem
        } else if self.phase == FolderSyncPhase::Paused {
            Standing::Paused
        } else if held_back {
            Standing::Problem
        } else if asks {
            Standing::Waiting
        } else if self.last_success.is_none() || self.pending > 0 || self.syncing {
            Standing::Syncing
        } else {
            Standing::UpToDate
        }
    }

    /// [`Self::standing`] in words. A problem says what's wrong.
    pub fn standing_in(&self, lang: Lang) -> String {
        match self.standing() {
            Standing::Problem => self.problem_in(lang),
            Standing::Paused => lang.pick("Paused", "En pause", "En pausa").to_owned(),
            Standing::Waiting => lang
                .pick(
                    "Waiting for you",
                    "En attente de votre réponse",
                    "Esperando tu respuesta",
                )
                .to_owned(),
            Standing::Syncing => self
                .progress
                .as_ref()
                .map(|progress| progress.headline_in(lang))
                .unwrap_or_else(|| {
                    lang.pick("Syncing…", "Synchronisation…", "Sincronizando…")
                        .to_owned()
                }),
            Standing::UpToDate => lang.pick("Up to date", "À jour", "Al día").to_owned(),
        }
    }

    fn problem_in(&self, lang: Lang) -> String {
        if let Some(error) = self.last_error.as_ref().or(self.over_plan.as_ref()) {
            return lang.message(error).into_owned();
        }
        if self.over_quota {
            return lang
                .pick(
                    "Workspace full. New changes wait until you delete files.",
                    "Espace plein. Les nouveaux changements attendent que vous supprimiez des fichiers.",
                    "Espacio lleno. Los cambios nuevos esperan hasta que elimines archivos.",
                )
                .to_owned();
        }
        let n = self.waiting_for_space;
        match (n, lang) {
            (1, Lang::En) => "1 change waits for space".to_owned(),
            (1, Lang::Fr) => "1 modification attend qu'il y ait de l'espace".to_owned(),
            (1, Lang::Es) => "1 cambio espera a que haya espacio".to_owned(),
            (_, Lang::En) => format!("{n} changes wait for space"),
            (_, Lang::Fr) => format!("{n} modifications attendent qu'il y ait de l'espace"),
            (_, Lang::Es) => format!("{n} cambios esperan a que haya espacio"),
        }
    }

    /// When the workspace last synced, while that matters: sync stands
    /// still, so what you see elsewhere may be older. The locale `tag`
    /// writes it as `Last synced today at 1:31 AM`.
    pub(crate) fn last_synced(
        &self,
        now: jiff::Timestamp,
        zone: &jiff::tz::TimeZone,
        tag: &str,
    ) -> Option<String> {
        if matches!(self.standing(), Standing::UpToDate | Standing::Syncing) {
            return None;
        }
        let at = i64::try_from(self.last_success?).ok()?;
        let at = jiff::Timestamp::from_second(at).ok()?;
        let at = at.to_zoned(zone.clone()).datetime();
        let today = now.to_zoned(zone.clone()).date();
        let mut when = crate::ai::copy::day_and_time(at, today, tag);
        // Inside a line, "Today" is no title. A month's name stays as it is.
        if (today - at.date()).get_days() < 2 {
            when = when
                .chars()
                .take(1)
                .flat_map(char::to_lowercase)
                .chain(when.chars().skip(1))
                .collect();
        }
        Some(crate::format_in!(
            Lang::from_tag(tag),
            "Last synced {when}",
            "Dernière synchronisation : {when}",
            "Última sincronización: {when}"
        ))
    }

    /// The screen of a folder whose sync `status` describes.
    pub fn of(status: &Status, paused: bool) -> Self {
        Self {
            phase: if paused {
                FolderSyncPhase::Paused
            } else {
                FolderSyncPhase::On
            },
            stopped_notes: Vec::new(),
            text_reviews: Vec::new(),
            pending: status.pending,
            syncing: !paused && status.syncing,
            progress: (!paused).then(|| status.progress.clone()).flatten(),
            conflicts: Vec::new(),
            held: Vec::new(),
            held_roots: Vec::new(),
            archived: Vec::new(),
            unreadable: Vec::new(),
            removal_hold: false,
            removal_over_limit: false,
            ended: status.ended.as_ref().map(ended_line),
            // Those have an entry of their own, with a button.
            skipped: status
                .skipped
                .iter()
                .filter(|skipped| skipped.why != SkipWhy::StaysHere)
                .map(skipped_line)
                .collect(),
            chats_here: Vec::new(),
            attention: None,
            waiting: BTreeSet::new(),
            usage: status.usage,
            over_quota: status
                .usage
                .is_some_and(|u| u.quota.is_some_and(|quota| u.used >= quota)),
            waiting_for_space: status.waiting_for_space,
            over_plan: status
                .over_plan
                .then(|| over_plan_line(status.owner).to_owned()),
            deleted_away: Vec::new(),
            restore: restore_notice(status),
            can_set_up_again: status.owner,
            can_delete_remote: status.owner,
            deleted: false,
            deleting_synced_copy: false,
            on_account: Vec::new(),
            last_error: None,
            last_success: status.last_success,
            busy: false,
        }
    }
}

const OVER_YOUR_PLAN: &str = "This workspace is over your plan. Your changes wait here until you upgrade or keep it synced in Account.";

/// `message` as a phone says it. Apple allows no words there about paying
/// outside its store, and a phone has no page for plans.
pub(crate) fn on_a_phone(message: &str) -> &str {
    if message == OVER_YOUR_PLAN {
        "This workspace is over your plan. Your changes wait on this computer."
    } else {
        message
    }
}

/// The line for a workspace over its owner's plan: an owner can upgrade
/// or keep this one synced, and a member waits for the owner.
pub fn over_plan_line(owner: bool) -> &'static str {
    if owner {
        OVER_YOUR_PLAN
    } else {
        "This workspace is over its owner's plan. Your changes wait on this computer."
    }
}

/// What the app says about a server restore, and the way back it offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreNotice {
    /// The banner's sentence.
    pub line: String,
    /// Whether Reset devices is the way back.
    pub reset_devices: bool,
    /// Whether Start over is the way back.
    pub set_up_again: bool,
    /// The objects this computer wrote again.
    pub written_again: Vec<String>,
    /// Conflict branches and newer files that wait for you.
    pub to_review: Vec<String>,
}

/// The banner for a restore, a rollback or a stop (§14), if any.
pub fn restore_notice(status: &Status) -> Option<RestoreNotice> {
    if let Some(lost) = &status.restore_lost {
        return Some(lost_notice(lost, status.owner));
    }
    if status.rollback.is_some() {
        return Some(RestoreNotice {
            line: "The server went back to an older state without reporting a restore, so sync stopped.".to_owned(),
            ..RestoreNotice::default()
        });
    }
    if status.chain_gap {
        return Some(RestoreNotice {
            line: "Sync waits for changes the server skipped.".to_owned(),
            ..RestoreNotice::default()
        });
    }
    // Rewrites signed after you dismissed the alert bring the notice back.
    let shows = status.restored.is_some()
        || !status.written_again.is_empty()
        || !status.to_review.is_empty();
    shows.then(|| RestoreNotice {
        line: "The server was restored from a backup. Noura checked it and kept syncing."
            .to_owned(),
        written_again: status.written_again.clone(),
        to_review: status.to_review.clone(),
        ..RestoreNotice::default()
    })
}

/// The banner for what a restore lost, with the way back it offers.
pub fn lost_notice(lost: &crate::sync::workspace::restore::Lost, owner: bool) -> RestoreNotice {
    use crate::sync::workspace::restore::Lost;
    let short = |id: &Id| id.to_hex().chars().take(8).collect::<String>();
    let (line, reset_devices, set_up_again) = match lost {
        Lost::OwnAccount => (
            "The server was restored from a backup that lacks your latest devices. Reset your devices to go on.".to_owned(),
            true,
            false,
        ),
        Lost::MemberAccount(account) => (
            format!(
                "The server was restored from a backup that lacks devices of account {}. Sync waits until they reset their devices and an owner or admin accepts.",
                short(account)
            ),
            false,
            false,
        ),
        Lost::Policy | Lost::Epoch | Lost::Envelope | Lost::Checkpoints | Lost::FinalHead(_) => (
            "The server lost part of this workspace.".to_owned(),
            false,
            owner,
        ),
        Lost::Server => (
            "This server lost your account.".to_owned(),
            false,
            true,
        ),
        Lost::Closed => (
            "The owner closed this workspace.".to_owned(),
            false,
            owner,
        ),
    };
    RestoreNotice {
        line,
        reset_devices,
        set_up_again,
        ..RestoreNotice::default()
    }
}

/// A number of bytes for people to read.
fn size(bytes: u64, lang: Lang) -> String {
    let units = match lang {
        Lang::Fr => ["Ko", "Mo", "Go", "To"],
        Lang::En | Lang::Es => ["KB", "MB", "GB", "TB"],
    };
    let mut value = bytes as f64;
    if value < 1024.0 {
        return crate::format_in!(lang, "{bytes} bytes", "{bytes} octets", "{bytes} bytes");
    }
    let mut unit = 0;
    value /= 1024.0;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

/// A transfer rate in bytes per second for people to read.
fn rate(bytes_per_sec: u64, lang: Lang) -> String {
    let units = match lang {
        Lang::Fr => ["Ko/s", "Mo/s", "Go/s", "To/s"],
        Lang::En | Lang::Es => ["KB/s", "MB/s", "GB/s", "TB/s"],
    };
    let mut value = bytes_per_sec as f64;
    if value < 1024.0 {
        return crate::format_in!(
            lang,
            "{bytes_per_sec} B/s",
            "{bytes_per_sec} o/s",
            "{bytes_per_sec} B/s"
        );
    }
    let mut unit = 0;
    value /= 1024.0;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

impl Usage {
    /// The storage used, against the quota when there is one.
    pub fn line_in(&self, lang: Lang) -> String {
        let used = size(self.used, lang);
        match self.quota.map(|quota| size(quota, lang)) {
            Some(quota) => crate::format_in!(
                lang,
                "{used} of {quota} used.",
                "{used} sur {quota} utilisés.",
                "{used} de {quota} usados."
            ),
            None => crate::format_in!(lang, "{used} used.", "{used} utilisés.", "{used} usados."),
        }
    }
}

/// What ended sync for this computer, in plain words.
pub fn ended_line(ended: &crate::sync::workspace::Ended) -> String {
    if ended.account_removed {
        "Another device removed your account from this workspace. Sync stopped.".to_owned()
    } else if ended.domain_deleted {
        "Another device deleted this part of the workspace. Sync stopped.".to_owned()
    } else {
        "Another device took this computer's access to the workspace. Sync stopped.".to_owned()
    }
}

/// One line of the list of files sync leaves out.
pub fn skipped_line(skipped: &crate::sync::workspace::Skipped) -> String {
    let why = match skipped.why {
        SkipWhy::Symlink => "a link to another place",
        SkipWhy::UnsupportedName => "a name here has characters sync can't carry",
        SkipWhy::PathRules => "its path can't be carried",
        SkipWhy::Unreadable => "Noura can't read it",
        SkipWhy::NotDownloaded => "it isn't downloaded from the cloud yet",
        SkipWhy::IdentityConflict => "another file has the same ID",
        SkipWhy::TooLarge => "it's above the limit of 2 GiB for one file",
        SkipWhy::AbovePlan => "it's larger than this workspace's plan allows for one file",
        SkipWhy::HeldRoot => "it waits until you confirm who may see this folder",
        SkipWhy::CrossesRoot => "it moved into or out of a restricted folder",
        SkipWhy::CantWrite => "your role can't edit here, so your change stays on this computer",
        SkipWhy::StaysHere => "it stays on this computer",
        SkipWhy::WaitsForPage => "it waits until Noura finishes bringing in changes",
    };
    let path = if skipped.path.is_empty() {
        "The workspace folder"
    } else {
        skipped.path.as_str()
    };
    format!("{path}: {why}")
}

#[cfg(test)]
mod skipped_tests {
    use super::*;
    use crate::sync::workspace::Skipped;

    #[test]
    fn a_file_above_the_limit_names_the_limit() {
        let line = skipped_line(&Skipped {
            path: "Film.mov".into(),
            why: SkipWhy::TooLarge,
        });
        assert_eq!(line, "Film.mov: it's above the limit of 2 GiB for one file");
    }
}

/// Unix seconds as local date and time, such as `2026-10-24 14:05`.
pub fn local_time(seconds: u64) -> String {
    let Ok(timestamp) = jiff::Timestamp::from_second(seconds as i64) else {
        return String::new();
    };
    let zoned = timestamp.to_zoned(jiff::tz::TimeZone::system());
    zoned.strftime("%Y-%m-%d %H:%M").to_string()
}

/// The section of Settings that `attention`, in English, sends you to.
pub(crate) fn attention_page(attention: &str) -> &'static str {
    if attention.ends_with(" Account.") {
        crate::settings_section::SYNC_ACCOUNT
    } else {
        crate::settings_section::SYNC
    }
}

/// What you do in the Workspace sync section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderSyncAction {
    /// Sync the open workspace, as a new remote workspace or again.
    TurnOn,
    /// Download this workspace of your account into the open empty folder.
    DownloadHere(Id),
    /// Stop syncing it; the files stay.
    TurnOff,
    /// Hold changes on this computer.
    Pause,
    /// Upload what queued and sync again.
    Resume,
    /// Keep one version of a conflicted file.
    Choose {
        /// The object.
        rid: Id,
        /// The version.
        key: OpKey,
    },
    /// Keep a stopped note's last good state, which ends its live editing
    /// on every computer.
    KeepLastGood(Id),
    /// Decide about a held local version.
    KeepHeld {
        /// The object.
        rid: Id,
        /// What to keep.
        choice: HeldChoice,
        /// What the question was about.
        shown: Shown,
    },
    /// Sync the chat in this folder, which may quote a restricted folder.
    SyncChat(String),
    /// Let the files beneath a held folder upload to the workspace.
    ConfirmFolder(String),
    /// Write a domain's `.noura-domain` file again from synced state.
    RestoreMarker(Id),
    /// Save an earlier journal's version as a new file.
    RestoreArchived(usize),
    /// Throw an earlier journal's version away.
    DiscardArchived(usize),
    /// Delete a file another device deleted while this one was away.
    ConfirmDeletedAway(String),
    /// Keep such a file: it uploads as a new file.
    KeepDeletedAway(String),
    /// Connect a copied folder, which then syncs as after a lost journal.
    Connect,
    /// Dismiss the restore notice.
    DismissRestore,
    /// Start a new account chain after a restore lost a link of it (§7).
    ResetDevices,
    /// Close the workspace and start it over from this folder (§14).
    SetUpAgain,
    /// Delete the workspace's synced copy from the server and stop syncing
    /// it everywhere, leaving local files and the journal in place.
    DeleteSyncedCopy,
}

/// Carries out what you do in the Workspace sync section and reports where
/// sync stands.
pub trait FolderSyncBackend: Send + Sync {
    /// What the section shows now.
    fn screen(&self) -> FolderSyncScreen;
    /// What sync needs you to do, as [`FolderSyncScreen::attention`] says.
    /// Windows ask on every poll, so a backend that keeps a large screen
    /// answers without copying it.
    fn attention(&self) -> Option<String> {
        self.screen().attention
    }
    /// What waits, as [`FolderSyncScreen::waiting`] lists it.
    fn waiting(&self) -> BTreeSet<String> {
        self.screen().waiting
    }
    /// Starts `action`; the screen changes once it runs.
    fn act(&self, action: FolderSyncAction);
    /// Calls `wake` whenever the screen changes.
    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>);
    /// The workspace the windows show, or `None` once none is open.
    fn attach(&self, engine: Option<Arc<WorkspaceEngine>>);
    /// Where the windows reach text-mode notes, when the workspace can
    /// sync.
    fn text_bridge(&self) -> Option<Arc<crate::text_bridge::TextBridge>> {
        None
    }
    /// Where the open workspace's Orb runs take their leases, while it
    /// syncs (sync-v2.md §34).
    fn lease_site(&self) -> Option<crate::LeaseSite> {
        None
    }
    /// Where the open workspace's run blobs and browser state go, while it
    /// syncs (sync-v2.md §35).
    fn run_blob_site(&self) -> Option<crate::RunBlobSite> {
        None
    }
}

/// The backend of an app that runs without sync: the workspace never
/// syncs.
#[derive(Default)]
pub struct NoFolderSync {
    screen: Mutex<FolderSyncScreen>,
}

impl FolderSyncBackend for NoFolderSync {
    fn screen(&self) -> FolderSyncScreen {
        self.screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn act(&self, _action: FolderSyncAction) {}

    fn set_wake(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, _engine: Option<Arc<WorkspaceEngine>>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_storage_line_reads_in_each_language() {
        let usage = Usage {
            used: 3 << 20,
            history: 0,
            quota: Some(10 << 30),
        };
        assert_eq!(usage.line_in(Lang::En), "3.0 MB of 10.0 GB used.");
        assert_eq!(usage.line_in(Lang::Fr), "3.0 Mo sur 10.0 Go utilisés.");
        assert_eq!(usage.line_in(Lang::Es), "3.0 MB de 10.0 GB usados.");
        let free = Usage {
            used: 12,
            history: 0,
            quota: None,
        };
        assert_eq!(free.line_in(Lang::Fr), "12 octets utilisés.");
    }

    #[test]
    fn what_is_wrong_comes_before_everything_else() {
        let problem = "The sync server can't be reached.";
        let mut screen = FolderSyncScreen {
            phase: FolderSyncPhase::On,
            pending: 2,
            deleted_away: vec!["Notes/Old.md".into()],
            waiting_for_space: 2,
            last_error: Some(problem.into()),
            ..FolderSyncScreen::default()
        };
        assert_eq!(screen.standing_in(Lang::En), problem);
        assert_ne!(
            screen.standing_in(Lang::Fr),
            problem,
            "it has a translation"
        );
        screen.last_error = None;
        assert_eq!(screen.standing_in(Lang::En), "2 changes wait for space");
        screen.over_plan = Some(over_plan_line(false).into());
        assert_eq!(screen.standing_in(Lang::En), over_plan_line(false));
        screen.phase = FolderSyncPhase::Paused;
        assert_eq!(screen.standing_in(Lang::En), "Paused");
        screen.phase = FolderSyncPhase::On;
        screen.over_plan = None;
        screen.waiting_for_space = 0;
        assert_eq!(screen.standing_in(Lang::En), "Waiting for you");
        screen.deleted_away.clear();
        assert_eq!(screen.standing_in(Lang::En), "Syncing…");
        screen.pending = 0;
        assert_eq!(
            screen.standing(),
            Standing::Syncing,
            "the first round still runs"
        );
        screen.last_success = Some(1);
        assert_eq!(screen.standing_in(Lang::En), "Up to date");
    }

    #[test]
    fn the_last_sync_shows_only_while_sync_stands_still() {
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Timestamp = "2026-10-21T15:00:00Z".parse().unwrap();
        let ago = |hours: i64| u64::try_from(now.as_second() - hours * 3600).unwrap();
        let mut screen = FolderSyncScreen {
            phase: FolderSyncPhase::Paused,
            last_success: Some(ago(2)),
            ..FolderSyncScreen::default()
        };
        let line = |screen: &FolderSyncScreen, tag: &str| screen.last_synced(now, &zone, tag);
        for (tag, words) in [
            ("en-US", "Last synced today at 1:00 PM"),
            ("fr-CA", "Dernière synchronisation : aujourd'hui à 13 h 00"),
            ("es-ES", "Última sincronización: hoy a las 13:00"),
        ] {
            assert_eq!(line(&screen, tag).as_deref(), Some(words));
        }
        screen.last_success = Some(ago(24));
        assert_eq!(
            line(&screen, "en-US").as_deref(),
            Some("Last synced yesterday at 3:00 PM")
        );
        screen.last_success = Some(ago(24 * 10));
        assert_eq!(
            line(&screen, "en-US").as_deref(),
            Some("Last synced Oct 11 at 3:00 PM")
        );
        screen.phase = FolderSyncPhase::On;
        assert_eq!(line(&screen, "en-US"), None, "it's up to date");
        screen.pending = 1;
        assert_eq!(line(&screen, "en-US"), None, "it's syncing");
    }

    #[test]
    fn rewrites_after_a_dismissed_alert_bring_the_notice_back() {
        let status = Status {
            written_again: vec!["Late.md".into()],
            ..Status::default()
        };
        let notice = restore_notice(&status).expect("a notice");
        assert_eq!(notice.written_again, ["Late.md"]);
        assert_eq!(restore_notice(&Status::default()), None);
    }

    #[test]
    fn what_ended_sync_reads_in_plain_words_in_each_language() {
        let ended = |account_removed, domain_deleted| crate::sync::workspace::Ended {
            revision: 1,
            by_device: sync_protocol::types::Id([0x3f; 16]),
            by_account: Some(sync_protocol::types::Id([0x1c; 16])),
            account_removed,
            domain_deleted,
        };
        let line = ended_line(&ended(true, false));
        assert_eq!(
            line,
            "Another device removed your account from this workspace. Sync stopped."
        );
        assert!(!line.contains("3f3f3f3f") && !line.contains("1c1c1c1c"));
        assert_eq!(
            Lang::Fr.message(&line),
            "Un autre appareil a retiré votre compte de cet espace de travail. La synchronisation s'est arrêtée."
        );
        assert_eq!(
            Lang::Es.message(&line),
            "Otro dispositivo quitó tu cuenta de este espacio de trabajo. La sincronización se detuvo."
        );
        assert_eq!(
            ended_line(&ended(false, true)),
            "Another device deleted this part of the workspace. Sync stopped."
        );
        assert_eq!(
            ended_line(&ended(false, false)),
            "Another device took this computer's access to the workspace. Sync stopped."
        );
    }

    #[test]
    fn skipped_files_read_as_one_line_each() {
        let line = skipped_line(&crate::sync::workspace::Skipped {
            path: "Notes/CON".into(),
            why: SkipWhy::PathRules,
        });
        assert_eq!(line, "Notes/CON: its path can't be carried");
        assert!(local_time(0).starts_with("19"));
    }

    #[test]
    fn conflict_branch_names_translate_synthetic_labels_but_keep_member_names() {
        let make = |name: &str| BranchEntry {
            name: name.to_owned(),
            label: "Keep".to_owned(),
            deletes: false,
            only: Vec::new(),
            key: OpKey {
                device: Id([1; 16]),
                counter: 1,
            },
        };
        assert_eq!(make("This computer").name_in(Lang::Fr), "Cet ordinateur");
        assert_eq!(
            make("Your other device").name_in(Lang::Es),
            "Tu otro dispositivo"
        );
        assert_eq!(
            make("Device 1234abcd").name_in(Lang::Fr),
            "Appareil 1234abcd"
        );
        // Member names that match Noura UI strings must never be translated.
        for member_name in ["Editor", "General", "Undo", "Sign in", "You"] {
            assert_eq!(make(member_name).name_in(Lang::Fr), member_name);
            assert_eq!(make(member_name).name_in(Lang::Es), member_name);
        }
    }

    #[test]
    fn syncing_flag_prevents_premature_up_to_date_and_keeps_last_synced_on_problem() {
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Timestamp = "2026-10-21T15:00:00Z".parse().unwrap();
        let old = u64::try_from(now.as_second() - 24 * 3600).unwrap();
        let mut screen = FolderSyncScreen {
            phase: FolderSyncPhase::On,
            syncing: true,
            last_success: Some(old),
            ..FolderSyncScreen::default()
        };
        assert_eq!(screen.standing(), Standing::Syncing);
        assert_eq!(screen.standing_in(Lang::En), "Syncing…");
        assert_eq!(screen.last_synced(now, &zone, "en-US"), None);

        // If the catch-up round fails, Problem wins and the old last_success
        // still drives "Last synced ...".
        screen.last_error = Some("The sync server can't be reached.".into());
        assert_eq!(screen.standing(), Standing::Problem);
        assert_eq!(
            screen.last_synced(now, &zone, "en-US").as_deref(),
            Some("Last synced yesterday at 3:00 PM")
        );

        // Once paused, Paused wins and keeps the old last_success.
        screen.last_error = None;
        screen.phase = FolderSyncPhase::Paused;
        assert_eq!(screen.standing(), Standing::Paused);
        assert_eq!(
            screen.last_synced(now, &zone, "en-US").as_deref(),
            Some("Last synced yesterday at 3:00 PM")
        );
    }

    #[test]
    fn sync_progress_formats_fraction_headlines_and_details_in_each_language() {
        let checking = SyncProgress {
            phase: SyncProgressPhase::Checking,
            done_files: 0,
            total_files: 0,
            done_bytes: 0,
            total_bytes: 0,
            bytes_per_sec: None,
        };
        assert_eq!(checking.fraction(), None);
        assert_eq!(checking.headline_in(Lang::En), "Checking files…");
        assert_eq!(checking.headline_in(Lang::Fr), "Vérification des fichiers…");
        assert_eq!(checking.headline_in(Lang::Es), "Comprobando archivos…");
        assert_eq!(checking.detail_in(Lang::En), None);

        let upload_one = SyncProgress {
            phase: SyncProgressPhase::Uploading,
            done_files: 0,
            total_files: 1,
            done_bytes: 0,
            total_bytes: 0,
            bytes_per_sec: None,
        };
        assert_eq!(upload_one.fraction(), Some(0.0));
        assert_eq!(upload_one.headline_in(Lang::En), "Uploading 1 file");
        assert_eq!(upload_one.headline_in(Lang::Fr), "Envoi d'un fichier");
        assert_eq!(upload_one.headline_in(Lang::Es), "Subiendo 1 archivo");

        let upload_many = SyncProgress {
            phase: SyncProgressPhase::Uploading,
            done_files: 3,
            total_files: 12,
            done_bytes: 18 * 1024 * 1024,
            total_bytes: 100 * 1024 * 1024,
            bytes_per_sec: Some(4 * 1024 * 1024),
        };
        assert!((upload_many.fraction().unwrap() - 0.18).abs() < 0.001);
        assert_eq!(upload_many.headline_in(Lang::En), "Uploading 3 of 12 files");
        assert_eq!(
            upload_many.headline_in(Lang::Fr),
            "Envoi de 3 sur 12 fichiers"
        );
        assert_eq!(
            upload_many.headline_in(Lang::Es),
            "Subiendo 3 de 12 archivos"
        );
        assert_eq!(
            upload_many.detail_in(Lang::En).as_deref(),
            Some("18.0 MB of 100.0 MB \u{00B7} 4.0 MB/s")
        );
        assert_eq!(
            upload_many.detail_in(Lang::Fr).as_deref(),
            Some("18.0 Mo sur 100.0 Mo \u{00B7} 4.0 Mo/s")
        );
        assert_eq!(
            upload_many.detail_in(Lang::Es).as_deref(),
            Some("18.0 MB de 100.0 MB \u{00B7} 4.0 MB/s")
        );

        let download_unknown = SyncProgress {
            phase: SyncProgressPhase::Downloading,
            done_files: 0,
            total_files: 0,
            done_bytes: 512 * 1024,
            total_bytes: 0,
            bytes_per_sec: Some(256 * 1024),
        };
        assert_eq!(download_unknown.fraction(), None);
        assert_eq!(
            download_unknown.headline_in(Lang::En),
            "Downloading updates…"
        );
        assert_eq!(
            download_unknown.headline_in(Lang::Fr),
            "Téléchargement des mises à jour…"
        );
        assert_eq!(
            download_unknown.headline_in(Lang::Es),
            "Descargando actualizaciones…"
        );
        assert_eq!(
            download_unknown.detail_in(Lang::En).as_deref(),
            Some("512.0 KB \u{00B7} 256.0 KB/s")
        );

        let download_many = SyncProgress {
            phase: SyncProgressPhase::Downloading,
            done_files: 2,
            total_files: 5,
            done_bytes: 0,
            total_bytes: 0,
            bytes_per_sec: None,
        };
        assert!((download_many.fraction().unwrap() - 0.4).abs() < 0.001);
        assert_eq!(
            download_many.headline_in(Lang::En),
            "Downloading 2 of 5 files"
        );
        assert_eq!(
            download_many.headline_in(Lang::Fr),
            "Téléchargement de 2 sur 5 fichiers"
        );
        assert_eq!(
            download_many.headline_in(Lang::Es),
            "Descargando 2 de 5 archivos"
        );
    }
}
