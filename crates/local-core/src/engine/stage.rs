//! Commands' changes, written back (ADR 0011). A command works in its
//! run's stage, a copy of the workspace that `orb-runtime` keeps; after
//! each command, [`WorkspaceEngine::write_back`] brings what it changed
//! into the workspace through the same refusal list and revision-checked
//! durable writes as the file tools:
//!
//! - **Refused**: a symlink, a hard link, a special file, a name that
//!   isn't UTF-8 or that the file tools refuse (`.agents`, `.noura`,
//!   `.git` and every dot folder, `AGENTS.md`, chats), generated folders
//!   (`node_modules`, `__pycache__`), ignored files, other Orbs' folders,
//!   and Orbs, run records and chats by their declared type. The stage
//!   gets the workspace's copy back, and the result names each with its
//!   reason.
//! - **Held** for an approval: every removal, a write outside the Orb's
//!   `writes`, and a write to an Orb's memory or heartbeat. The kernel
//!   asks through the run's gate; [`WorkspaceEngine::apply_held`] or
//!   [`WorkspaceEngine::drop_held`] settles each.
//! - **Applied**: a new file lands, a new Markdown note with a fresh
//!   stable ID; a changed file replaces the workspace's when the workspace
//!   still holds what was staged. A file you changed meanwhile keeps your
//!   version, and the run's lands beside it as a conflict copy, a note
//!   with a fresh ID.
//!
//! Each change is logged in the run's activity log with its undo copy
//! before it lands, and is durable before the next one starts. A
//! write-back a quit cut short runs again: a change the workspace already
//! holds counts as done, and its log line isn't written twice.

use super::agent_writes::{not_writable, protected, replaced, with_identity};
use super::*;
use orb_runtime::{Stage, StageSource, StagedChange};

const OPERATION: &str = "stage_write_back";

/// The largest file a write-back brings into the workspace.
pub const MAX_WRITE_BACK_BYTES: u64 = 1 << 30;

/// How far an Orb's `reads` or `writes` reach, as paths the caller
/// resolved from its links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// The whole workspace: `writes: '*'`, or `reads` left empty.
    Everything,
    /// Each a file, or a folder with everything in it. Empty reaches
    /// nothing.
    Paths(Vec<String>),
}

impl Reach {
    /// Whether `relative` lies at or under one of the paths.
    pub fn covers(&self, relative: &str) -> bool {
        match self {
            Self::Everything => true,
            Self::Paths(paths) => paths.iter().any(|path| inside(relative, path)),
        }
    }

    /// Whether the folder `relative` holds one of the paths.
    fn leads_to(&self, relative: &str) -> bool {
        match self {
            Self::Everything => true,
            Self::Paths(paths) => paths.iter().any(|path| inside(path, relative)),
        }
    }
}

/// Whether `relative` is `path` or lies under it.
fn inside(relative: &str, path: &str) -> bool {
    path.is_empty()
        || relative == path
        || relative
            .strip_prefix(path)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// What one run's stage holds and what its commands may change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageScope {
    /// The Orb's file, or none for the default Orb's plain chats.
    pub orb: Option<String>,
    pub reads: Reach,
    pub writes: Reach,
    /// Dot folders to stage as well, such as the folder of each skill
    /// that's on, `.agents/skills/<name>`. Like every staged dot folder,
    /// commands only read them, and the write-back refuses changes there.
    pub hidden: Vec<String>,
    /// The restricted folders the chat already read from. A stage leaves
    /// out every other one that fewer people read than read the chat, and a
    /// write-back asks before one of these shows to more people.
    pub seen: Vec<Source>,
    /// Where the run's chat is, whose readers that goes by.
    pub chat: String,
}

impl StageScope {
    /// The paths commands may write, for `orb_runtime::Stage::open`.
    pub fn writable(&self) -> Vec<String> {
        match &self.writes {
            Reach::Everything => vec![String::new()],
            Reach::Paths(paths) => paths.clone(),
        }
    }
}

/// Why a change waits for an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldReason {
    /// It removes a file.
    Delete,
    /// It writes outside the Orb's `writes`.
    WriteOutside,
    /// It writes an Orb's memory or heartbeat.
    InstructionSurface,
    /// More people read it than read what the chat read.
    SharesText,
}

impl HoldReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::Delete => "delete",
            Self::WriteOutside => "write_outside",
            Self::InstructionSurface => "instruction_surface",
            Self::SharesText => "shares_text",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        [
            Self::Delete,
            Self::WriteOutside,
            Self::InstructionSurface,
            Self::SharesText,
        ]
        .into_iter()
        .find(|reason| reason.code() == code)
    }
}

/// A change waiting for an approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldChange {
    pub path: String,
    pub reason: HoldReason,
}

/// A change that never reaches the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedChange {
    /// The path, in its lossy form when it isn't UTF-8.
    pub path: String,
    pub reason: String,
    pub message: String,
}

/// A change that reached the workspace, or that the workspace already
/// held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrittenBack {
    /// A new file, and the stable ID it got when it's a note.
    Created {
        path: String,
        object: Option<String>,
    },
    Edited {
        path: String,
    },
    /// A removal, now in the Trash.
    Removed {
        path: String,
    },
    Folder {
        path: String,
    },
    /// You changed `path` meanwhile: it keeps your version, and the
    /// run's landed at `copy`.
    Conflict {
        path: String,
        copy: String,
    },
    /// You changed a file the command removed: it stays.
    Kept {
        path: String,
    },
}

/// What a write-back did with each change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WriteBack {
    pub written: Vec<WrittenBack>,
    pub refused: Vec<RefusedChange>,
    pub held: Vec<HeldChange>,
}

/// What the workspace's Orbs mean for a stage.
struct Orbs {
    /// Other Orbs' folders and files, which no stage holds.
    excluded: Vec<String>,
    /// Memory and heartbeat files: a write there asks.
    surfaces: super::trusted_paths::TrustedPaths,
    /// The run's Orb's folder, which it always reads.
    home: Option<String>,
}

impl Orbs {
    fn excludes(&self, relative: &str) -> bool {
        self.excluded.iter().any(|path| inside(relative, path))
    }
}

/// What to do with one change.
enum Verdict {
    Refuse(&'static str, &'static str),
    Hold(HoldReason),
    Apply,
}

/// The fresh stable IDs of one change: the same each time the change is
/// written back, so a write-back that runs again finds its own file.
struct Seed {
    millis: u64,
    random: u128,
}

impl Seed {
    fn id(&self, object_type: &str) -> String {
        format!(
            "{object_type}_{}",
            ulid::Ulid::from_parts(self.millis, self.random)
                .to_string()
                .to_lowercase()
        )
    }
}

/// Why a change at `path` waits because of where it is, or none.
fn held_by_place(scope: &StageScope, orbs: &Orbs, path: &str, removal: bool) -> Option<HoldReason> {
    if removal {
        Some(HoldReason::Delete)
    } else if orbs.surfaces.holds(path) {
        Some(HoldReason::InstructionSurface)
    } else {
        (!scope.writes.covers(path)).then_some(HoldReason::WriteOutside)
    }
}

impl WorkspaceEngine {
    /// The files and folders to stage for `scope`, chosen as the file tree
    /// lists them: no symlinks, dot folders such as `.noura`, reserved or
    /// ignored folders, chats, other Orbs' folders, or files that live
    /// only in the cloud. Two kinds of dot folder join, whole: the `.git`
    /// of each staged folder the Orb reaches, so `git status`, `log` and
    /// `diff` work in a staged project, and the scope's `hidden` folders.
    /// Commands only read them (`orb_runtime::Stage::grant`).
    pub fn stage_sources(&self, scope: &StageScope) -> Result<Vec<StageSource>> {
        let mut sources = self.visible_stage_sources(scope)?;
        let mut repositories: Vec<String> = Vec::new();
        if scope.reads.covers(".git") || scope.writes.covers(".git") {
            repositories.push(".git".to_owned());
        }
        for source in &sources {
            if let StageSource::Folder { relative } = source {
                let git = format!("{relative}/.git");
                if scope.reads.covers(&git) || scope.writes.covers(&git) {
                    repositories.push(git);
                }
            }
        }
        // History holds the text of every folder beneath it.
        let left_out = self.stage_leaves_out(scope);
        repositories.retain(|git| {
            let folder = git.strip_suffix(".git").unwrap_or(git);
            !left_out.iter().any(|source| {
                source.path.starts_with(folder) || format!("{}/", source.path) == folder
            })
        });
        for relative in repositories.into_iter().chain(scope.hidden.iter().cloned()) {
            if crate::path::validate_relative(&relative, OPERATION).is_err() {
                continue;
            }
            let path = self.root.join(&relative);
            if !std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir()) {
                continue;
            }
            // The folders above a hidden folder, so the stage holds the
            // tree that leads to it.
            let mut above = String::new();
            for part in relative.split('/') {
                if !above.is_empty() {
                    above.push('/');
                }
                above.push_str(part);
                if above != relative {
                    sources.push(StageSource::Folder {
                        relative: above.clone(),
                    });
                }
            }
            walk_hidden(&path, &relative, &mut sources);
        }
        Ok(sources)
    }

    /// The restricted folders a stage for `scope` leaves out, by domain.
    pub fn stage_leaves_out(&self, scope: &StageScope) -> Vec<Source> {
        let mut folders = self.restricted_folders();
        folders.retain(|source| self.stays_out(source, scope));
        folders
    }

    fn stays_out(&self, source: &Source, scope: &StageScope) -> bool {
        !scope.seen.iter().any(|seen| seen.domain == source.domain)
            && self.reaches_more(source, &scope.chat)
    }

    fn visible_stage_sources(&self, scope: &StageScope) -> Result<Vec<StageSource>> {
        let orbs = self.stage_orbs(scope)?;
        let restricts = self.may_restrict();
        let facts = std::cell::RefCell::new(super::here::FolderFacts::default());
        let wanted = |relative: &str, folder: bool| {
            let own = orbs
                .home
                .as_deref()
                .is_some_and(|home| inside(relative, home));
            let covered = own || scope.reads.covers(relative) || scope.writes.covers(relative);
            let leads = folder
                && (scope.reads.leads_to(relative)
                    || scope.writes.leads_to(relative)
                    || orbs
                        .home
                        .as_deref()
                        .is_some_and(|home| inside(home, relative)));
            (covered || leads)
                && !orbs.excludes(relative)
                && !is_chat(relative)
                && self.chat_holding(relative).is_none()
                && !(restricts
                    && self
                        .sources_with(relative, &mut facts.borrow_mut())
                        .iter()
                        .any(|source| self.stays_out(source, scope)))
        };
        let mut sources = Vec::new();
        for entry in index_walker(&self.root, &self.current_ignore())? {
            let Ok(entry) = entry else { continue };
            if entry.path() == self.root {
                continue;
            }
            let Some(kind) = entry.file_type() else {
                continue;
            };
            let Ok(relative) = normalized_relative_path(&self.root, entry.path(), OPERATION) else {
                continue;
            };
            if kind.is_dir() {
                if wanted(&relative, true) {
                    sources.push(StageSource::Folder { relative });
                }
                continue;
            }
            let name = entry.file_name().to_string_lossy();
            if !kind.is_file() || placeholder_target(&name).is_some() || !wanted(&relative, false) {
                continue;
            }
            if entry
                .metadata()
                .is_ok_and(|metadata| is_dataless(&metadata))
            {
                continue;
            }
            sources.push(StageSource::File {
                relative,
                path: entry.path().to_owned(),
            });
        }
        Ok(sources)
    }

    /// Bring what commands changed in `stage` into the workspace, as the
    /// module explains. Run it on the thread that holds the run's scope
    /// ([`Self::open_run_scope`]) for the command's call, so each change
    /// is logged before it lands. Fails with `run_scope_required`
    /// otherwise. A failure leaves the stage marked, and running it again
    /// finishes the rest.
    pub fn write_back(&self, stage: &mut Stage, scope: &StageScope) -> Result<WriteBack> {
        let Some((run, key)) = self.run_scope_ids() else {
            return Err(CoreError::validation(
                "run_scope_required",
                "A write-back runs inside its run's scope",
                OPERATION,
            ));
        };
        stage.begin_write_back().map_err(runtime_error)?;
        let orbs = self.stage_orbs(scope)?;
        let changes = stage.diff().map_err(runtime_error)?;
        let mut report = WriteBack::default();
        let mut refused_folders: Vec<String> = Vec::new();
        for change in changes {
            // A refused folder goes whole, and the result names only the
            // folder, not each file a command left in it.
            if refused_folders
                .iter()
                .any(|folder| inside(change.path(), folder))
            {
                continue;
            }
            match change {
                StagedChange::Refused { path, shown, why } => {
                    stage.remove(&path).map_err(runtime_error)?;
                    report.refused.push(RefusedChange {
                        path: shown,
                        reason: why.code().to_owned(),
                        message: refusal_message(why.code()).to_owned(),
                    });
                }
                StagedChange::NewFolder { path } => {
                    match self.judge_name(&orbs, &path)? {
                        Some((reason, message)) => {
                            report.refused.push(refused(&path, reason, message));
                            refused_folders.push(path);
                        }
                        None if scope.writes.covers(&path) => {
                            self.create_folder_inner(&path)?;
                            stage.accept_folder(&path).map_err(runtime_error)?;
                            self.write_back_step()?;
                            report.written.push(WrittenBack::Folder { path });
                        }
                        // It reaches the workspace with the first file
                        // in it that you allow.
                        None => stage.accept_folder(&path).map_err(runtime_error)?,
                    }
                }
                change => {
                    let seed = (run.as_str(), key.as_str());
                    self.write_back_change(stage, scope, &orbs, change, false, seed, &mut report)?;
                }
            }
        }
        for folder in refused_folders {
            stage.remove(Path::new(&folder)).map_err(runtime_error)?;
        }
        stage.finish_write_back().map_err(runtime_error)?;
        Ok(report)
    }

    /// Apply the held change at `path` once you approved it: the removal
    /// goes to the Trash, the write lands. The refusal list still holds.
    pub fn apply_held(
        &self,
        stage: &mut Stage,
        scope: &StageScope,
        path: &str,
    ) -> Result<WriteBack> {
        let Some((run, key)) = self.run_scope_ids() else {
            return Err(CoreError::validation(
                "run_scope_required",
                "A write-back runs inside its run's scope",
                OPERATION,
            ));
        };
        let mut report = WriteBack::default();
        if !stage.held().contains_key(path) {
            return Ok(report);
        }
        let staged = stage.path_of(path).map_err(runtime_error)?;
        let base = stage.revision(path).map(str::to_owned);
        let change = match (std::fs::symlink_metadata(&staged), base) {
            (Ok(metadata), base) if metadata.is_file() => {
                let revision = file_revision(&staged)?;
                match base {
                    Some(base) => StagedChange::Edited {
                        path: path.to_owned(),
                        base,
                        revision,
                    },
                    None => StagedChange::Created {
                        path: path.to_owned(),
                        revision,
                    },
                }
            }
            (Err(_), Some(base)) => StagedChange::Removed {
                path: path.to_owned(),
                base,
            },
            _ => {
                self.restore_staged(stage, path)?;
                return Ok(report);
            }
        };
        stage.begin_write_back().map_err(runtime_error)?;
        let orbs = self.stage_orbs(scope)?;
        let seed = (run.as_str(), key.as_str());
        self.write_back_change(stage, scope, &orbs, change, true, seed, &mut report)?;
        stage.finish_write_back().map_err(runtime_error)?;
        Ok(report)
    }

    /// Why the write at `path`, held as one that more people read, would wait
    /// even if nobody more did: where it writes is a question of its own.
    pub fn held_beside_sharing(
        &self,
        scope: &StageScope,
        path: &str,
    ) -> Result<Option<HoldReason>> {
        Ok(held_by_place(scope, &self.stage_orbs(scope)?, path, false))
    }

    /// Drop the held change at `path` once you declined it: the stage gets
    /// the workspace's copy back.
    pub fn drop_held(&self, stage: &mut Stage, path: &str) -> Result<()> {
        if stage.held().contains_key(path) {
            self.restore_staged(stage, path)?;
        }
        Ok(())
    }

    /// Settle one change: refuse it, hold it, or write it back.
    #[allow(clippy::too_many_arguments)]
    fn write_back_change(
        &self,
        stage: &mut Stage,
        scope: &StageScope,
        orbs: &Orbs,
        change: StagedChange,
        approved: bool,
        seed: (&str, &str),
        report: &mut WriteBack,
    ) -> Result<()> {
        let (path, base, removal) = match &change {
            StagedChange::Created { path, .. } => (path.clone(), None, false),
            StagedChange::Edited { path, base, .. } => (path.clone(), Some(base.clone()), false),
            StagedChange::Removed { path, base } => (path.clone(), Some(base.clone()), true),
            _ => return Ok(()),
        };
        let verdict = match self.judge_name(orbs, &path)? {
            Some((reason, message)) => Verdict::Refuse(reason, message),
            None if approved => Verdict::Apply,
            None if !removal
                && scope
                    .seen
                    .iter()
                    .any(|source| self.reaches_more(source, &path)) =>
            {
                Verdict::Hold(HoldReason::SharesText)
            }
            None => {
                held_by_place(scope, orbs, &path, removal).map_or(Verdict::Apply, Verdict::Hold)
            }
        };
        match verdict {
            Verdict::Refuse(reason, message) => {
                self.restore_staged(stage, &path)?;
                report.refused.push(refused(&path, reason, message));
            }
            Verdict::Hold(reason) => {
                stage.hold(&path, reason.code()).map_err(runtime_error)?;
                report.held.push(HeldChange { path, reason });
            }
            Verdict::Apply if removal => {
                let written = self.remove_staged(stage, &path, base.as_deref().unwrap_or(""))?;
                report.written.push(written);
            }
            Verdict::Apply => match self.write_staged(stage, &path, base.as_deref(), seed) {
                Ok(written) => report.written.push(written),
                Err(error) if refuses(&error) => {
                    self.restore_staged(stage, &path)?;
                    report.refused.push(RefusedChange {
                        path,
                        reason: refusal_reason(&error),
                        message: error.message.clone(),
                    });
                }
                Err(error) => return Err(error),
            },
        }
        Ok(())
    }

    /// Why the write-back refuses `relative` by its name and place, or
    /// none.
    fn judge_name(
        &self,
        orbs: &Orbs,
        relative: &str,
    ) -> Result<Option<(&'static str, &'static str)>> {
        if let Some((reason, message)) = agent_path_refusal(relative)
            // Commands write any kind of file, and a folder's name has no
            // file type.
            && reason != "file_type"
        {
            return Ok(Some((reason, message)));
        }
        if relative
            .split('/')
            .any(|part| matches!(part, "node_modules" | "__pycache__"))
        {
            return Ok(Some((
                "generated",
                "Generated folders stay in the command's workspace.",
            )));
        }
        if orbs.excludes(relative) {
            return Ok(Some((
                "other_orb",
                "Another Orb's folder can't be written.",
            )));
        }
        if crate::path::validate_relative(relative, OPERATION).is_err() {
            return Ok(Some(("reserved", "That folder can't be written.")));
        }
        if !self.is_visible_file(relative)? {
            return Ok(Some((
                "ignored",
                "The workspace's Ignored files list hides that file.",
            )));
        }
        if resolve_for_write(&self.root, relative, OPERATION).is_err() {
            return Ok(Some(("symlink", "That path goes through a symlink.")));
        }
        Ok(None)
    }

    /// Write the staged file at `relative` into the workspace, which held
    /// `base` when it was staged, or nothing.
    fn write_staged(
        &self,
        stage: &mut Stage,
        relative: &str,
        base: Option<&str>,
        (run, key): (&str, &str),
    ) -> Result<WrittenBack> {
        let staged_path = stage.path_of(relative).map_err(runtime_error)?;
        let metadata = std::fs::symlink_metadata(&staged_path)
            .map_err(|error| CoreError::io(error, OPERATION, Some(relative)))?;
        if !metadata.is_file() {
            return Err(not_writable("symlink", "That path isn't a file."));
        }
        if metadata.len() > MAX_WRITE_BACK_BYTES {
            return Err(not_writable(
                "too_large",
                "Files over 1 GB stay in the command's workspace.",
            ));
        }
        let staged = std::fs::read(&staged_path)
            .map_err(|error| CoreError::io(error, OPERATION, Some(relative)))?;
        let staged_revision = markdown::revision(&staged);
        let millis = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_millis() as u64)
            & ((1 << 48) - 1);
        let seed_for = |path: &str| {
            let hash = blake3::hash(
                format!("noura.stage.id.v1\n{run}\n{key}\n{path}\n{staged_revision}").as_bytes(),
            );
            let mut random = [0u8; 16];
            random.copy_from_slice(&hash.as_bytes()[..16]);
            Seed {
                millis,
                random: u128::from_be_bytes(random),
            }
        };
        if protected(&staged) {
            return Err(not_writable(
                "protected_type",
                "Orbs, run records and chats can't be written.",
            ));
        }
        let target = resolve_for_write(&self.root, relative, OPERATION)?;
        let guard = self.write_lock(OPERATION)?;
        let current = workspace_bytes(&target, relative)?;
        if current.as_deref().is_some_and(protected) {
            return Err(not_writable(
                "protected_type",
                "Orbs, run records and chats can't be written.",
            ));
        }
        let current_revision = current.as_deref().map(markdown::revision);
        // The workspace already holds what this change would write, as
        // after a write-back a quit cut short.
        let settled = match &current {
            Some(bytes) => self.settle_edit(relative, bytes, staged.clone()).ok(),
            None => None,
        };
        if let (Some(settled), Some(revision)) = (&settled, &current_revision)
            && markdown::revision(settled) == *revision
        {
            drop(guard);
            self.sync_stage(stage, relative, &staged, settled)?;
            return Ok(match base {
                None => WrittenBack::Created {
                    path: relative.to_owned(),
                    object: object_id(relative, settled),
                },
                Some(_) => WrittenBack::Edited {
                    path: relative.to_owned(),
                },
            });
        }
        if current_revision.as_deref() == base {
            let next = match &current {
                Some(bytes) => self.settle_edit(relative, bytes, staged.clone())?,
                None => self.settle_new(relative, staged.clone(), &seed_for(relative))?,
            };
            self.commit_staged(relative, current.as_deref(), &next, guard)?;
            self.write_back_step()?;
            self.sync_stage(stage, relative, &staged, &next)?;
            self.write_back_step()?;
            return Ok(match base {
                None => WrittenBack::Created {
                    path: relative.to_owned(),
                    object: object_id(relative, &next),
                },
                Some(_) => WrittenBack::Edited {
                    path: relative.to_owned(),
                },
            });
        }
        // You changed the file meanwhile: yours stays, and the run's
        // version lands beside it.
        let copy = self.write_conflict_copy(relative, &staged, &seed_for, guard)?;
        self.write_back_step()?;
        self.restore_staged(stage, relative)?;
        self.write_back_step()?;
        Ok(WrittenBack::Conflict {
            path: relative.to_owned(),
            copy,
        })
    }

    /// Write the run's `staged` version of `relative` as a conflict copy
    /// beside it, and return the copy's path. A copy that a write-back
    /// a quit cut short already wrote counts.
    fn write_conflict_copy(
        &self,
        relative: &str,
        staged: &[u8],
        seed_for: &dyn Fn(&str) -> Seed,
        guard: WorkspaceLock<'_>,
    ) -> Result<String> {
        for number in 1..=100 {
            let copy = conflict_name(relative, number);
            let bytes = self.settle_new(&copy, staged.to_vec(), &seed_for(&copy))?;
            let path = resolve_for_write(&self.root, &copy, OPERATION)?;
            match workspace_bytes(&path, &copy)? {
                Some(held) if held == bytes => return Ok(copy),
                Some(_) => continue,
                None => {
                    self.commit_staged(&copy, None, &bytes, guard)?;
                    return Ok(copy);
                }
            }
        }
        Err(CoreError::new(
            "conflict_copies_full",
            ErrorCategory::Conflict,
            "Too many conflict copies sit beside the file",
            OPERATION,
        ))
    }

    /// Move the workspace's `relative` to the Trash when it still holds
    /// `base`; keep it when you changed it since.
    fn remove_staged(&self, stage: &mut Stage, relative: &str, base: &str) -> Result<WrittenBack> {
        let target = resolve_for_write(&self.root, relative, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        let Some(current) = workspace_bytes(&target, relative)? else {
            drop(guard);
            stage.accept(relative, None).map_err(runtime_error)?;
            return Ok(WrittenBack::Removed {
                path: relative.to_owned(),
            });
        };
        if markdown::revision(&current) != base {
            drop(guard);
            self.restore_staged(stage, relative)?;
            self.write_back_step()?;
            return Ok(WrittenBack::Kept {
                path: relative.to_owned(),
            });
        }
        if protected(&current) {
            drop(guard);
            self.restore_staged(stage, relative)?;
            return Err(not_writable(
                "protected_type",
                "Orbs, run records and chats can't be written.",
            ));
        }
        self.forget_unapplied_change(relative, Some(base), None)?;
        let logged = self.log_change(relative, Some(&current), None)?;
        let normalized = normalized_relative_path(&self.root, &target, OPERATION)?;
        let noted = self.expect_own_move(&normalized, None);
        self.discard(&target, relative, OPERATION)
            .inspect_err(|_| {
                if std::fs::symlink_metadata(&target).is_ok() {
                    self.forget_own_writes(&noted);
                    self.unlog_change(logged);
                }
            })?;
        drop(guard);
        self.reconcile_after_change(OPERATION, Some(std::slice::from_ref(&normalized)));
        self.announce_own_change(&[&normalized]);
        self.write_back_step()?;
        stage.accept(relative, None).map_err(runtime_error)?;
        self.write_back_step()?;
        Ok(WrittenBack::Removed {
            path: relative.to_owned(),
        })
    }

    /// Log the change of `relative` from `before` to `after`, write
    /// `after` while the file still holds `before`, and index it.
    fn commit_staged(
        &self,
        relative: &str,
        before: Option<&[u8]>,
        after: &[u8],
        guard: WorkspaceLock<'_>,
    ) -> Result<()> {
        let revision = markdown::revision(after);
        let expected = before.map(markdown::revision);
        self.forget_unapplied_change(relative, expected.as_deref(), Some(&revision))?;
        let logged = self.log_change(relative, before, Some(after))?;
        self.expect_own_write(relative, Some(&revision));
        atomic_write_checked(
            &self.root,
            Path::new(relative),
            after,
            expected.as_deref(),
            OPERATION,
        )
        .inspect_err(|_| {
            self.forget_own_write(relative);
            self.unlog_change(logged);
        })?;
        self.wrote_typed(relative);
        if before.is_some() && crate::text_files::is_markdown_text(relative) {
            self.reindex_raw_markdown(relative, after, OPERATION)?;
            drop(guard);
            self.emit(
                "file:changed",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
            self.emit(
                "search:index-updated",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
        } else {
            drop(guard);
            self.reconcile_after_change(OPERATION, Some(&[relative.to_owned()]));
            self.announce_own_change(&[relative]);
        }
        Ok(())
    }

    /// Tell the stage that the workspace holds `written` at `relative`,
    /// whose staged bytes are `staged`.
    fn sync_stage(
        &self,
        stage: &mut Stage,
        relative: &str,
        staged: &[u8],
        written: &[u8],
    ) -> Result<()> {
        if staged == written {
            stage
                .accept(relative, Some(&markdown::revision(written)))
                .map_err(runtime_error)
        } else {
            stage.replace(relative, written).map_err(runtime_error)
        }
    }

    /// Put the workspace's copy of `relative` back in the stage when the
    /// stage held it before, and otherwise clear the path, so a refused
    /// change never brings in a file the Orb couldn't read.
    fn restore_staged(&self, stage: &mut Stage, relative: &str) -> Result<()> {
        let source = stage
            .revision(relative)
            .and_then(|_| resolve_for_write(&self.root, relative, OPERATION).ok())
            .filter(|path| {
                std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
            });
        stage
            .restore(relative, source.as_deref())
            .map_err(runtime_error)
    }

    /// The bytes that replace `current`, the workspace's file at
    /// `relative`, with the staged `next`: a managed note keeps its
    /// identity, and its frontmatter when `next` has none.
    fn settle_edit(&self, relative: &str, current: &[u8], next: Vec<u8>) -> Result<Vec<u8>> {
        if !crate::text_files::is_markdown_text(relative) {
            return Ok(next);
        }
        let managed = matches!(
            markdown::parse_markdown(relative, current),
            ParsedMarkdown::Managed(_)
        );
        let next = match std::str::from_utf8(&next) {
            Ok(text) if managed && !has_frontmatter(&next) => replaced(relative, current, text)?,
            _ => next,
        };
        self.settle_identity(relative, Some(current), next, true)
    }

    /// The bytes of a new file at `relative`: a Markdown note gets a fresh
    /// stable ID from `seed` when it has none, or when another file holds
    /// the one it names, as after `cp`.
    fn settle_new(&self, relative: &str, next: Vec<u8>, seed: &Seed) -> Result<Vec<u8>> {
        if !crate::text_files::is_markdown_text(relative) {
            return Ok(next);
        }
        let invalid = || {
            CoreError::new(
                "frontmatter_invalid",
                ErrorCategory::Parse,
                "The note's frontmatter isn't valid",
                OPERATION,
            )
        };
        let managed = |bytes: &[u8], id: &str| {
            matches!(
                markdown::parse_markdown(relative, bytes),
                ParsedMarkdown::Managed(object) if object.id == id
            )
        };
        match markdown::parse_markdown(relative, &next) {
            ParsedMarkdown::Managed(object) => {
                let elsewhere = self
                    .read_object(&object.id)
                    .is_ok_and(|held| held.relative_path != relative);
                if !elsewhere {
                    return Ok(next);
                }
                let id = seed.id(&object.object_type);
                with_id(&next, &id)
                    .filter(|bytes| managed(bytes, &id))
                    .ok_or_else(invalid)
            }
            ParsedMarkdown::Malformed { .. } => Err(invalid()),
            ParsedMarkdown::Unmanaged { .. } => {
                let object_type = workspace_format::declared_type(&next)
                    .filter(|declared| valid_object_type(declared))
                    .unwrap_or_else(|| "note".to_owned());
                let id = seed.id(&object_type);
                let bytes = with_identity(&next, &id, &object_type)
                    .unwrap_or_else(|| prepend_identity(&next, &id, &object_type));
                managed(&bytes, &id).then_some(bytes).ok_or_else(invalid)
            }
        }
    }

    /// The run's Orb, the other Orbs' folders, every Orb's heartbeat, and
    /// every other Orb's memory (an Orb may update its own memory file).
    fn stage_orbs(&self, scope: &StageScope) -> Result<Orbs> {
        use workspace_format::orb;
        let mut excluded = Vec::new();
        let own = scope.orb.as_deref();
        for object in self.list_objects(orb::ORB_TYPE)? {
            let path = object.relative_path.as_str();
            let is_own = Some(path) == own;
            let home = orb::orb_home(path);
            let own_memory = orb::beside(path, orb::MEMORY_FILE);
            if is_own {
                continue;
            }
            let holds_own = own.is_some_and(|own| inside(own, home));
            if home.is_empty() || holds_own {
                excluded.extend([
                    path.to_owned(),
                    own_memory,
                    orb::beside(path, orb::HEARTBEAT_FILE),
                ]);
            } else {
                excluded.push(home.to_owned());
            }
        }
        let home = own
            .map(orb::orb_home)
            .filter(|home| !home.is_empty())
            .map(str::to_owned);
        Ok(Orbs {
            excluded,
            surfaces: self.trusted_paths(own)?,
            home,
        })
    }

    /// Create the folder `relative` and the folders above it, durably.
    fn create_folder_inner(&self, relative: &str) -> Result<()> {
        let path = resolve_for_write(&self.root, relative, OPERATION)?;
        let _guard = self.write_lock(OPERATION)?;
        self.expect_own_folder(relative);
        create_folders(&path, OPERATION).inspect_err(|_| self.forget_own_write(relative))?;
        self.announce_own_change(&[relative]);
        Ok(())
    }

    /// Fail a write-back after a set number of its steps, as a quit would
    /// stop it: each change to a workspace file and each change to the
    /// stage's record counts.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stop_write_back_after(&self, steps: Option<usize>) {
        if let Ok(mut fault) = self.write_back_fault.lock() {
            *fault = steps.map(|steps| (steps, 0));
        }
    }

    /// Count one step of a write-back, and stop it when a test asked.
    fn write_back_step(&self) -> Result<()> {
        #[cfg(any(test, feature = "test-hooks"))]
        if let Ok(mut fault) = self.write_back_fault.lock()
            && let Some((limit, taken)) = fault.as_mut()
        {
            *taken += 1;
            if *taken >= *limit {
                *fault = None;
                return Err(CoreError::new(
                    "write_back_stopped",
                    ErrorCategory::Transient,
                    "The write-back stopped",
                    OPERATION,
                ));
            }
        }
        Ok(())
    }
}

/// Every file and folder inside the dot folder `path`, at `relative` in
/// the workspace, as stage sources: no symlinks, special files, names that
/// aren't UTF-8 or files that live only in the cloud.
fn walk_hidden(path: &Path, relative: &str, sources: &mut Vec<StageSource>) {
    sources.push(StageSource::Folder {
        relative: relative.to_owned(),
    });
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(metadata) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let child = format!("{relative}/{name}");
        if metadata.is_dir() {
            walk_hidden(&entry.path(), &child, sources);
        } else if metadata.is_file() && !is_dataless(&metadata) {
            sources.push(StageSource::File {
                relative: child,
                path: entry.path(),
            });
        }
    }
}

/// Whether `relative` lies in the chats folder.
fn is_chat(relative: &str) -> bool {
    relative
        .split('/')
        .next()
        .is_some_and(|first| workspace_format::name_key(first) == "chats")
}

/// The bytes the workspace holds at `path`, or none.
fn workspace_bytes(path: &Path, relative: &str) -> Result<Option<Vec<u8>>> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => read_downloaded(path, relative, OPERATION).map(Some),
        Ok(_) => Err(not_writable("folder", "That path is a folder.")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            ensure_downloaded(path, relative, OPERATION)?;
            Ok(None)
        }
        Err(error) => Err(CoreError::io(error, OPERATION, Some(relative))),
    }
}

fn file_revision(path: &Path) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    let file = File::open(path).map_err(|error| CoreError::io(error, OPERATION, None))?;
    hasher
        .update_reader(file)
        .map_err(|error| CoreError::io(error, OPERATION, None))?;
    Ok(hasher.finalize().to_hex().to_string())
}

/// The stable ID the file holds, when it holds one.
fn object_id(relative: &str, bytes: &[u8]) -> Option<String> {
    match markdown::parse_markdown(relative, bytes) {
        ParsedMarkdown::Managed(object) => Some(object.id),
        _ => None,
    }
}

/// `Plan.md` becomes `Plan (conflict).md`, then `Plan (conflict 2).md`.
fn conflict_name(relative: &str, number: u32) -> String {
    let (folder, name) = match relative.rsplit_once('/') {
        Some((folder, name)) => (Some(folder), name),
        None => (None, relative),
    };
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name, None),
    };
    let suffix = if number == 1 {
        " (conflict)".to_owned()
    } else {
        format!(" (conflict {number})")
    };
    let name = match extension {
        Some(extension) => format!("{stem}{suffix}.{extension}"),
        None => format!("{stem}{suffix}"),
    };
    match folder {
        Some(folder) => format!("{folder}/{name}"),
        None => name,
    }
}

/// Whether Markdown `bytes` open with a frontmatter line.
fn has_frontmatter(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes);
    bytes.starts_with(b"---\n") || bytes.starts_with(b"---\r\n")
}

/// `bytes`, a note without frontmatter, with one that holds `id` and
/// `object_type`, in the file's line ending.
fn prepend_identity(bytes: &[u8], id: &str, object_type: &str) -> Vec<u8> {
    let bom = "\u{feff}".as_bytes();
    let (lead, rest) = match bytes.strip_prefix(bom) {
        Some(rest) => (bom, rest),
        None => (&[][..], bytes),
    };
    let first = rest.iter().position(|byte| *byte == b'\n');
    let ending: &[u8] = match first {
        Some(at) if at > 0 && rest[at - 1] == b'\r' => b"\r\n",
        _ => b"\n",
    };
    let mut out = lead.to_vec();
    for line in [
        "---".to_owned(),
        format!("id: {id}"),
        format!("type: {object_type}"),
        "---".to_owned(),
    ] {
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(ending);
    }
    out.extend_from_slice(rest);
    out
}

/// `bytes` with the frontmatter's `id` line naming `id`.
fn with_id(bytes: &[u8], id: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut out = String::with_capacity(text.len());
    let mut in_frontmatter = false;
    let mut replaced = false;
    for (number, line) in text.split_inclusive('\n').enumerate() {
        let content = line.trim_end_matches(['\n', '\r']);
        let content = if number == 0 {
            content.trim_start_matches('\u{feff}')
        } else {
            content
        };
        if number == 0 {
            in_frontmatter = content == "---";
        } else if in_frontmatter && content == "---" {
            in_frontmatter = false;
        } else if in_frontmatter && !replaced && content.starts_with("id:") {
            out.push_str(&format!("id: {id}"));
            out.push_str(&line[content.len()..]);
            replaced = true;
            continue;
        }
        out.push_str(line);
    }
    replaced.then(|| out.into_bytes())
}

fn refused(path: &str, reason: &str, message: &str) -> RefusedChange {
    RefusedChange {
        path: path.to_owned(),
        reason: reason.to_owned(),
        message: message.to_owned(),
    }
}

/// The words for a refusal the stage itself decides.
fn refusal_message(code: &str) -> &'static str {
    match code {
        "symlink" => "Symlinks stay in the command's workspace.",
        "hard_link" => "Files with more than one name stay in the command's workspace.",
        "not_utf8" => "That file name can't be stored in the workspace.",
        _ => "Devices, sockets and pipes stay in the command's workspace.",
    }
}

/// The reason a refusing `error` names: the refusal list's own for
/// `path_not_writable`, and the error's code otherwise.
fn refusal_reason(error: &CoreError) -> String {
    error
        .details
        .as_ref()
        .and_then(|details| details.get("reason"))
        .and_then(serde_json::Value::as_str)
        .filter(|_| error.code == PATH_NOT_WRITABLE)
        .unwrap_or(&error.code)
        .to_owned()
}

/// Whether `error` refuses one change rather than stopping the whole
/// write-back.
fn refuses(error: &CoreError) -> bool {
    matches!(
        error.category,
        ErrorCategory::Validation
            | ErrorCategory::Permission
            | ErrorCategory::Parse
            | ErrorCategory::Identity
    ) || error.code == "file_not_downloaded"
}

fn runtime_error(error: orb_runtime::RuntimeError) -> CoreError {
    tracing::warn!(%error, "the stage failed");
    CoreError::new(
        "stage_failed",
        ErrorCategory::Filesystem,
        "The command's workspace couldn't be read or written",
        OPERATION,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_copies_sit_beside_the_file() {
        assert_eq!(
            conflict_name("Notes/Plan.md", 1),
            "Notes/Plan (conflict).md"
        );
        assert_eq!(conflict_name("Plan.md", 2), "Plan (conflict 2).md");
        assert_eq!(conflict_name("Makefile", 1), "Makefile (conflict)");
        assert_eq!(conflict_name(".env", 1), ".env (conflict)");
    }

    #[test]
    fn a_note_gets_its_identity_in_its_own_line_ending() {
        assert_eq!(
            prepend_identity(b"Body\r\n", "note_1", "note"),
            b"---\r\nid: note_1\r\ntype: note\r\n---\r\nBody\r\n"
        );
        assert_eq!(
            with_id(b"---\nid: note_a\ntype: note\n---\nid: body\n", "note_b").unwrap(),
            b"---\nid: note_b\ntype: note\n---\nid: body\n"
        );
        assert_eq!(with_id(b"Body\n", "note_b"), None);
    }

    #[test]
    fn reaches_cover_paths_and_their_folders() {
        let reach = Reach::Paths(vec!["Projects/Garden".into(), "Plan.md".into()]);
        assert!(reach.covers("Projects/Garden/Seeds.md"));
        assert!(reach.covers("Plan.md"));
        assert!(!reach.covers("Projects/Gardening.md"));
        assert!(reach.leads_to("Projects"));
        assert!(!reach.leads_to("Notes"));
        assert!(Reach::Everything.covers("anything"));
        assert!(!Reach::Paths(Vec::new()).covers("Plan.md"));
    }
}
