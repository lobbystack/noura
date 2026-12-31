//! The Files home page view state: Waiting for you, Needs attention,
//! and recent notes grouped chronologically.

use std::{borrow::Cow, collections::HashSet, sync::Arc};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use local_core::{ObjectSummaryQuery, WorkspaceEngine};
use plugin_host::View;
#[cfg(feature = "test-hooks")]
use plugin_host::{Node, NodeKind};
use workspace_format::{chat_files, orb};

use crate::{
    AppError, EntryKind, Page, Platform, Problem, error::Access, files::shown_name,
    plugins::PluginSection,
};

/// How many notes Search's empty state and [`Inbox::recent`] list.
pub const RECENT_NOTES: usize = 5;

/// How many recent notes the Files home gallery lists.
pub const GALLERY_NOTES: usize = 60;

const PREVIEW_MAX_CHARS: usize = 240;
const PREVIEW_MAX_LINES: usize = 6;

/// Kind of workspace file shown in the Files gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Markdown,
    Pdf,
    Document,
    Presentation,
    Spreadsheet,
    Image,
    Other,
}

impl FileKind {
    /// Classify a workspace file from its index kind and workspace-relative
    /// path.
    pub fn of(index_kind: &str, relative_path: &str) -> Self {
        if index_kind == "markdown" || crate::files::is_markdown(relative_path) {
            return Self::Markdown;
        }
        Self::from_path(relative_path)
    }

    /// Classify a workspace file from its file extension alone.
    pub fn from_path(relative_path: &str) -> Self {
        if crate::files::is_markdown(relative_path) {
            return Self::Markdown;
        }
        let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
        match extension_without_dot(name)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("pdf") => Self::Pdf,
            Some("docx" | "doc" | "odt" | "rtf") => Self::Document,
            Some("pptx" | "ppt" | "odp" | "key") => Self::Presentation,
            Some("xlsx" | "xls" | "ods" | "csv") => Self::Spreadsheet,
            Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico") => Self::Image,
            _ => Self::Other,
        }
    }
}

fn extension_without_dot(file_name: &str) -> Option<&str> {
    let (stem, ext) = file_name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

fn lowercase_extension(file_name: &str) -> Option<String> {
    extension_without_dot(file_name).map(|ext| format!(".{}", ext.to_ascii_lowercase()))
}

/// Cached metadata for one recent file in a workspace snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecentEntry {
    pub(crate) relative_path: String,
    pub(crate) mtime_ns: i64,
    pub(crate) preview: String,
    pub(crate) file_kind: FileKind,
}

impl RecentEntry {
    pub(crate) fn from_note_summary(summary: local_core::RecentNoteSummary) -> Self {
        let name = summary
            .relative_path
            .rsplit('/')
            .next()
            .unwrap_or(&summary.relative_path);
        let title = shown_name(name, EntryKind::File);
        let preview = extract_preview_for(&summary.body_excerpt, Some(&title));
        Self {
            relative_path: summary.relative_path,
            mtime_ns: summary.mtime_ns,
            preview,
            file_kind: FileKind::Markdown,
        }
    }

    pub(crate) fn from_file_summary(summary: local_core::RecentFileSummary) -> Self {
        let file_kind = FileKind::of(&summary.kind, &summary.relative_path);
        let preview = if file_kind == FileKind::Markdown {
            let name = summary
                .relative_path
                .rsplit('/')
                .next()
                .unwrap_or(&summary.relative_path);
            let title = shown_name(name, EntryKind::File);
            extract_preview_for(&summary.body_excerpt, Some(&title))
        } else {
            String::new()
        };
        Self {
            relative_path: summary.relative_path,
            mtime_ns: summary.mtime_ns,
            preview,
            file_kind,
        }
    }
}

/// Which files are an Orb's own or a chat's own rather than yours. Recent
/// files and search with nothing typed leave them out; the file tree and
/// search by name list them like any other.
pub(crate) struct KeptFiles {
    /// The folder of each Orb's file.
    orb_homes: HashSet<String>,
}

impl KeptFiles {
    pub(crate) fn of(engine: &WorkspaceEngine, root: &str) -> Result<Self, AppError> {
        let orbs = engine
            .query_object_summaries(&ObjectSummaryQuery {
                object_type: Some(orb::ORB_TYPE.to_owned()),
                limit: Some(u32::MAX),
                ..ObjectSummaryQuery::default()
            })
            .map_err(|error| AppError::from_core(error, root, Access::ReadWorkspace))?;
        let homes = orbs
            .iter()
            .map(|orb| orb::orb_home(&orb.relative_path).to_owned());
        Ok(Self {
            orb_homes: homes.collect(),
        })
    }

    /// Whether the file at `path` is an Orb's memory, heartbeat checklist or
    /// run record, or a message of a chat.
    fn holds(&self, path: &str) -> bool {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        if name == orb::MEMORY_FILE || name == orb::HEARTBEAT_FILE {
            return self.is_orb_home(folder);
        }
        self.is_run_or_message(folder)
    }

    /// Whether Noura alone writes the file at `path`: a chat, one of its
    /// messages or a run record.
    pub(crate) fn is_record(&self, path: &str) -> bool {
        let Some((folder, name)) = path.rsplit_once('/') else {
            return false;
        };
        self.is_run_or_message(folder)
            || (name == "chat.md"
                && folder
                    .rsplit_once('/')
                    .is_some_and(|(top, _)| top == chat_files::CHATS_FOLDER))
    }

    /// Whether `folder` holds an Orb's runs or a chat's messages.
    fn is_run_or_message(&self, folder: &str) -> bool {
        // `<Orb's folder>/Runs/<date>/<run>.md` and
        // `Chats/<chat>/messages/<date>/<message>.md`.
        let Some((parent, date)) = folder.rsplit_once('/') else {
            return false;
        };
        if date.parse::<Date>().is_err() {
            return false;
        }
        let (home, kind) = parent.rsplit_once('/').unwrap_or(("", parent));
        (kind == orb::RUNS_FOLDER && self.is_orb_home(home))
            || (kind == "messages"
                && home
                    .rsplit_once('/')
                    .is_some_and(|(top, _)| top == chat_files::CHATS_FOLDER))
    }

    /// Whether an Orb's file is in `folder`, or `folder` is where Noura puts
    /// an Orb: its file may be one Noura can't read.
    fn is_orb_home(&self, folder: &str) -> bool {
        self.orb_homes.contains(folder)
            || folder
                .rsplit_once('/')
                .is_some_and(|(top, _)| top == orb::ORBS_FOLDER)
    }

    /// The `limit` newest files that aren't kept, from `newest`, which reads
    /// at most as many files as it's asked for, newest first.
    pub(crate) fn yours(
        &self,
        limit: usize,
        newest: impl Fn(usize) -> Result<Vec<RecentEntry>, AppError>,
    ) -> Result<Vec<RecentEntry>, AppError> {
        let mut asked = limit.saturating_mul(2);
        loop {
            let mut found = newest(asked)?;
            let all = found.len() < asked;
            found.retain(|entry| !self.holds(&entry.relative_path));
            if all || found.len() >= limit {
                found.truncate(limit);
                return Ok(found);
            }
            asked = asked.saturating_mul(4);
        }
    }
}

/// What the Files home page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbox {
    /// Today's greeting for the time of day.
    pub greeting: &'static str,
    /// Waiting for you, newest first: the list Orbs Home shows.
    pub waiting: Vec<crate::WaitingItem>,
    /// Workspace problems you can fix yourself, each with links to the
    /// files it names.
    pub needs_attention: Vec<Attention>,
    /// The enabled plugins' sections, in their plugins' rail order.
    pub sections: Vec<InboxSection>,
    /// The [`RECENT_NOTES`] notes whose files changed last, newest first.
    pub recent: Vec<RecentNote>,
    /// Up to [`GALLERY_NOTES`] recent notes grouped chronologically for
    /// the Files home gallery.
    pub recent_groups: Vec<RecentGroup>,
}

/// The greeting at `hour` o'clock, localized for `lang`.
pub(crate) fn greeting_in(hour: u8, lang: crate::i18n::Lang) -> &'static str {
    match hour {
        0..5 => lang.pick("Working late", "Session nocturne", "Trabajando tarde"),
        5..12 => lang.pick("Good morning", "Bonjour", "Buenos días"),
        12..18 => lang.pick("Good afternoon", "Bon après-midi", "Buenas tardes"),
        _ => lang.pick("Good evening", "Bonsoir", "Buenas noches"),
    }
}

/// How long before `now` `then` was, localized for `lang`.
pub(crate) fn ago_in(
    then: jiff::Timestamp,
    now: jiff::Timestamp,
    lang: crate::i18n::Lang,
) -> String {
    let minutes = now.duration_since(then).as_secs().max(0) / 60;
    match minutes {
        0 => lang.pick("Now", "Maintenant", "Ahora").to_owned(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        _ => {
            let days = minutes / 1440;
            let unit = lang.pick("d", "j", "d");
            format!("{days} {unit}")
        }
    }
}

/// A plugin's section in the Inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxSection {
    /// The plugin the section belongs to.
    pub plugin_id: String,
    /// The section's ID within its plugin, which a press in it names.
    pub section_id: String,
    /// The section's heading, such as "Due today".
    pub title: String,
    /// What the section shows, or why it couldn't load or draw, in words.
    /// A plugin's section shares its view with the frame it came from.
    pub content: Arc<Result<View, String>>,
}

/// The running plugins' `sections`, in their plugins' rail order, given
/// as `rail`. A section whose plugin has no page in the rail comes after
/// the others, by plugin.
pub(crate) fn ordered(rail: &[&Page], sections: Vec<PluginSection>) -> Vec<InboxSection> {
    let place = |page_id: Option<&str>| {
        page_id
            .and_then(|page_id| rail.iter().position(|page| page.id == page_id))
            .unwrap_or(usize::MAX)
    };
    let mut sections: Vec<(usize, InboxSection)> = sections
        .into_iter()
        .map(|section| {
            let place = place(section.page_id.as_deref());
            let section = InboxSection {
                plugin_id: section.plugin_id,
                section_id: section.section_id,
                title: section.title,
                content: section.content,
            };
            (place, section)
        })
        .collect();
    sections.sort_by_key(|(place, _)| *place);
    sections.into_iter().map(|(_, section)| section).collect()
}

/// A view of one text node per line.
#[cfg(feature = "test-hooks")]
pub(crate) fn lines_view(lines: &[String]) -> Result<View, String> {
    let mut nodes = vec![Node {
        id: "section".to_owned(),
        kind: NodeKind::Panel(None),
        children: Vec::new(),
    }];
    for (index, line) in lines.iter().enumerate() {
        nodes[0]
            .children
            .push(u32::try_from(index + 1).unwrap_or(u32::MAX));
        nodes.push(Node {
            id: format!("line-{index}"),
            kind: NodeKind::Text(line.clone()),
            children: Vec::new(),
        });
    }
    View::from_nodes(nodes).map_err(|error| error.to_string())
}

/// A workspace problem in Needs attention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    /// The problem in plain words.
    pub message: String,
    /// A link to each file or folder the problem names.
    pub links: Vec<FileLink>,
}

/// A link to a file or folder in the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLink {
    /// What the link says, naming its file or folder.
    pub label: String,
    /// The file or folder, or empty when the problem names none.
    pub relative_path: String,
    pub action: LinkAction,
}

/// What following a [`FileLink`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkAction {
    /// Open the file in a tab.
    Open,
    /// Show the file or folder in the file manager, for problems you fix
    /// in another app, such as a name Noura can't represent.
    Reveal,
    /// Open Settings at this section, where sync asks for your choice.
    Settings(&'static str),
}

impl Attention {
    /// What sync can't settle without you, or why it stopped for good. A
    /// connection that comes and goes isn't here: sync catches up alone.
    pub(crate) fn of_sync(
        screen: &crate::folder_sync::FolderSyncScreen,
        removed: bool,
        lang: crate::i18n::Lang,
    ) -> Vec<Self> {
        let at = |message: String, label: &str, section, path: &str| Self {
            message,
            links: vec![FileLink {
                label: label.to_owned(),
                relative_path: path.to_owned(),
                action: LinkAction::Settings(section),
            }],
        };
        let asks =
            |message, label, path: &str| at(message, label, crate::settings_section::SYNC, path);
        let choose = lang.pick("Choose", "Choisir", "Elegir");
        let settings = lang.pick(
            "Sync settings",
            "Réglages de synchronisation",
            "Ajustes de sincronización",
        );
        let stopped = if removed {
            let message = lang.pick(
                "Another of your devices removed this computer. It stopped syncing.",
                "Un autre de vos appareils a retiré cet ordinateur. Il a arrêté de se synchroniser.",
                "Otro de tus dispositivos quitó este equipo. Dejó de sincronizarse.",
            );
            let section = crate::settings_section::SYNC_ACCOUNT;
            Some(at(message.to_owned(), settings, section, ""))
        } else {
            let ended = screen.ended.clone();
            ended.map(|message| asks(message, settings, ""))
        };
        let mut found: Vec<Self> = stopped.into_iter().collect();
        found.extend(screen.conflicts.iter().map(|conflict| {
            let message = crate::format_in!(
                lang,
                "{} has two versions.",
                "{} a deux versions.",
                "{} tiene dos versiones.",
                conflict.path
            );
            asks(message, choose, &conflict.path)
        }));
        found.extend(screen.held.iter().map(|held| {
            let message = if held.copy {
                crate::format_in!(
                    lang,
                    "{} may contain something from a restricted folder.",
                    "{} contient peut-être des éléments d\u{2019}un dossier restreint.",
                    "{} puede tener contenido de una carpeta restringida.",
                    held.path
                )
            } else {
                crate::format_in!(
                    lang,
                    "{} differs from the synced version.",
                    "{} diffère de la version synchronisée.",
                    "{} difiere de la versión sincronizada.",
                    held.path
                )
            };
            asks(message, choose, &held.path)
        }));
        found.extend(screen.stopped_notes.iter().map(|note| {
            let message = crate::format_in!(
                lang,
                "{} stopped syncing on this computer.",
                "{} ne se synchronise plus sur cet ordinateur.",
                "{} dejó de sincronizarse en este equipo.",
                note.path
            );
            asks(message, choose, &note.path)
        }));
        found.extend(screen.held_roots.iter().map(|root| {
            let message = crate::format_in!(
                lang,
                "Files in {} wait until you confirm who sees them.",
                "Les fichiers de {} attendent que vous confirmiez qui les voit.",
                "Los archivos de {} esperan a que confirmes quién los ve.",
                root.folder
            );
            asks(message, choose, &root.folder)
        }));
        found
    }

    pub(crate) fn of(problem: &Problem, platform: Platform) -> Self {
        let reveals = matches!(
            problem.code.as_str(),
            "unsupported_path" | "unreadable_file" | "unreadable_folder"
        );
        let action = if reveals {
            LinkAction::Reveal
        } else {
            LinkAction::Open
        };
        let links = problem
            .paths
            .iter()
            .map(|path| FileLink {
                label: if reveals {
                    reveal_label(path, platform)
                } else {
                    format!("Open {path}")
                },
                relative_path: path.clone(),
                action,
            })
            .collect();
        Self {
            message: problem.message.clone(),
            links,
        }
    }
}

/// "Show Notes in Finder", in the words of the platform's file manager.
fn reveal_label(path: &str, platform: Platform) -> String {
    let manager = match platform {
        Platform::MacOs => "Finder",
        Platform::Windows => "Explorer",
        Platform::Linux => "the file manager",
        Platform::Ios => "the Files app",
        Platform::Android => "the file manager",
    };
    format!("Show {path} in {manager}")
}

/// A file in Recent and in the Files home gallery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentNote {
    /// The file's display name: Markdown notes omit `.md`, other files keep
    /// their full name.
    pub title: String,
    pub relative_path: String,
    /// Kind of workspace file, used to choose a thumbnail preview style.
    pub file_kind: FileKind,
    /// Lowercase file extension with a leading dot (such as `".pdf"` or
    /// `".docx"`), or `None` when the file name has no extension.
    pub extension: Option<String>,
    /// Whether another file in the list has the same title, such as
    /// `Plan.md` and `Ideas/Plan.md`, so the card shows its path to tell
    /// them apart.
    pub shares_title: bool,
    /// Immediate parent folder name, or `None` when the file sits at the
    /// workspace root.
    pub folder: Option<String>,
    /// When the file was last modified.
    pub modified: Timestamp,
    /// Raw file modification time in nanoseconds, used as a preview cache key.
    pub mtime_ns: i64,
    /// Concise date or time label formatted relative to now.
    pub date_label: String,
    /// Bounded plain-text preview for Markdown notes; empty for other files.
    pub preview: String,
}

/// Chronological bucket for grouping recent notes on the Files home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeBucket {
    Today,
    Yesterday,
    Previous7Days,
    Previous30Days,
    Month { year: i16, month: i8 },
    Year(i16),
}

impl TimeBucket {
    /// The chronological bucket `date` falls into relative to `today`.
    pub fn of(date: Date, today: Date) -> Self {
        let days_ago = today
            .since(date)
            .map(|span| i64::from(span.get_days()))
            .unwrap_or(0);
        match days_ago {
            ..=0 => Self::Today,
            1 => Self::Yesterday,
            2..=7 => Self::Previous7Days,
            8..=30 => Self::Previous30Days,
            _ if date.year() == today.year() => Self::Month {
                year: date.year(),
                month: date.month(),
            },
            _ => Self::Year(date.year()),
        }
    }

    /// Section heading text for this bucket (English default).
    pub fn label(self) -> String {
        self.label_in(crate::i18n::Lang::En)
    }

    /// Section heading text for this bucket, localized for `lang`.
    pub fn label_in(self, lang: crate::i18n::Lang) -> String {
        match self {
            Self::Today => lang.pick("Today", "Aujourd'hui", "Hoy").to_owned(),
            Self::Yesterday => lang.pick("Yesterday", "Hier", "Ayer").to_owned(),
            Self::Previous7Days => lang
                .pick("Previous 7 Days", "7 derniers jours", "Últimos 7 días")
                .to_owned(),
            Self::Previous30Days => lang
                .pick("Previous 30 Days", "30 derniers jours", "Últimos 30 días")
                .to_owned(),
            Self::Month { month, .. } => lang.month_heading(month),
            Self::Year(year) => year.to_string(),
        }
    }
}

/// One chronological group of recent notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentGroup {
    pub bucket: TimeBucket,
    pub label: String,
    pub notes: Vec<RecentNote>,
}

fn timestamp_from_mtime_ns(mtime_ns: i64) -> Timestamp {
    Timestamp::from_nanosecond(i128::from(mtime_ns)).unwrap_or(Timestamp::UNIX_EPOCH)
}

/// Immediate parent folder name of `relative_path`, or `None` at the
/// workspace root.
pub(crate) fn folder_name(relative_path: &str) -> Option<String> {
    let (parent, _) = relative_path.rsplit_once('/')?;
    let name = parent.rsplit('/').next().unwrap_or(parent);
    (!name.is_empty()).then(|| name.to_owned())
}

/// Concise date or time label for a recent note card, as the locale `tag`
/// writes them.
pub(crate) fn format_date_label_in(
    modified: Timestamp,
    now: Timestamp,
    zone: &TimeZone,
    tag: &str,
) -> String {
    let lang = crate::i18n::Lang::from_tag(tag);
    let local = modified.to_zoned(zone.clone());
    let date = local.date();
    let today = now.to_zoned(zone.clone()).date();
    let days_ago = today
        .since(date)
        .map(|span| i64::from(span.get_days()))
        .unwrap_or(0);
    match days_ago {
        0 => crate::i18n::time_in(tag, local.hour(), local.minute()),
        1 => lang.pick("Yesterday", "Hier", "Ayer").to_owned(),
        _ if date.year() == today.year() => lang.format_short_date(date.month(), date.day()),
        _ => lang.format_short_date_year(date.year(), date.month(), date.day()),
    }
}

impl RecentNote {
    /// The notes from `entries`, as the locale `tag` writes their dates.
    pub(crate) fn list_in(
        entries: &[RecentEntry],
        now: Timestamp,
        zone: &TimeZone,
        tag: &str,
    ) -> Vec<Self> {
        let titles: Vec<String> = entries
            .iter()
            .map(|entry| {
                let name = entry
                    .relative_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.relative_path);
                shown_name(name, EntryKind::File)
            })
            .collect();
        entries
            .iter()
            .zip(&titles)
            .map(|(entry, title)| {
                let name = entry
                    .relative_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.relative_path);
                let modified = timestamp_from_mtime_ns(entry.mtime_ns);
                Self {
                    title: title.clone(),
                    relative_path: entry.relative_path.clone(),
                    file_kind: entry.file_kind,
                    extension: lowercase_extension(name),
                    shares_title: titles.iter().filter(|other| *other == title).count() > 1,
                    folder: folder_name(&entry.relative_path),
                    modified,
                    mtime_ns: entry.mtime_ns,
                    date_label: format_date_label_in(modified, now, zone, tag),
                    preview: entry.preview.clone(),
                }
            })
            .collect()
    }
}

impl RecentGroup {
    /// Group `entries` (ordered newest-first) into chronological sections
    /// relative to `now` in `zone` (English default).
    #[cfg(test)]
    pub(crate) fn list(entries: &[RecentEntry], now: Timestamp, zone: &TimeZone) -> Vec<Self> {
        Self::list_in(entries, now, zone, "en-GB")
    }

    /// Group `entries` into chronological sections, as the locale `tag`
    /// writes their dates.
    pub(crate) fn list_in(
        entries: &[RecentEntry],
        now: Timestamp,
        zone: &TimeZone,
        tag: &str,
    ) -> Vec<Self> {
        let lang = crate::i18n::Lang::from_tag(tag);
        let today = now.to_zoned(zone.clone()).date();
        let notes = RecentNote::list_in(entries, now, zone, tag);
        let mut groups: Vec<Self> = Vec::new();
        for note in notes {
            let date = note.modified.to_zoned(zone.clone()).date();
            let bucket = TimeBucket::of(date, today);
            if let Some(group) = groups.iter_mut().find(|group| group.bucket == bucket) {
                group.notes.push(note);
            } else {
                groups.push(Self {
                    bucket,
                    label: bucket.label_in(lang),
                    notes: vec![note],
                });
            }
        }
        groups
    }
}

/// Plain-text preview of a Markdown note body with YAML frontmatter and
/// common Markdown syntax stripped, bounded to 6 lines and 240 characters.
pub fn extract_preview(body: &str) -> String {
    extract_preview_for(body, None)
}

/// [`extract_preview`], also skipping a leading `# Title` heading line when
/// it matches `title` (case-insensitively) so the thumbnail doesn't repeat
/// the note's title right below it.
pub(crate) fn extract_preview_for(body: &str, title: Option<&str>) -> String {
    let text = body.strip_prefix('\u{feff}').unwrap_or(body);
    let normalized: Cow<'_, str> = if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    };
    let mut rest = normalized.as_ref();
    if rest.starts_with("---\n")
        && let Some(end) = local_core::frontmatter_end(rest)
    {
        rest = &rest[end..];
    }

    let mut out = String::new();
    let mut lines_kept = 0_usize;
    let mut chars_kept = 0_usize;
    let mut saw_content = false;

    for raw_line in rest.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("```")
            || trimmed.starts_with("~~~")
            || is_horizontal_rule(trimmed)
        {
            continue;
        }
        let is_h1 = trimmed.starts_with("# ") || trimmed.starts_with("#\t");
        let stripped = strip_block_prefixes(trimmed);
        let cleaned = clean_inline_markdown(stripped);
        if cleaned.is_empty() {
            continue;
        }
        if !saw_content {
            saw_content = true;
            if is_h1 && title.is_some_and(|t| cleaned.eq_ignore_ascii_case(t)) {
                continue;
            }
        }
        let separator_chars = usize::from(lines_kept > 0);
        let budget = PREVIEW_MAX_CHARS.saturating_sub(chars_kept + separator_chars);
        if budget == 0 {
            break;
        }
        if lines_kept > 0 {
            out.push('\n');
            chars_kept += 1;
        }
        let line_chars = cleaned.chars().count();
        if line_chars <= budget {
            out.push_str(&cleaned);
            chars_kept += line_chars;
            lines_kept += 1;
            if lines_kept >= PREVIEW_MAX_LINES || chars_kept >= PREVIEW_MAX_CHARS {
                break;
            }
        } else {
            out.push_str(truncate_at_chars(&cleaned, budget));
            break;
        }
    }
    out
}

fn is_horizontal_rule(line: &str) -> bool {
    let mut marker: Option<char> = None;
    let mut count = 0_usize;
    for ch in line.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if !matches!(ch, '-' | '*' | '_') {
            return false;
        }
        match marker {
            None => {
                marker = Some(ch);
                count = 1;
            }
            Some(prev) if prev == ch => count += 1,
            Some(_) => return false,
        }
    }
    count >= 3
}

fn strip_block_prefixes(mut line: &str) -> &str {
    loop {
        let before = line;
        line = line.trim_start();
        if let Some(after) = line.strip_prefix('>') {
            line = after.trim_start();
            continue;
        }
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) {
            let after = &line[hashes..];
            if after.is_empty() || after.starts_with([' ', '\t']) {
                line = after.trim_start();
                continue;
            }
        }
        for checkbox in [
            "- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "* [X] ", "+ [ ] ", "+ [x] ",
            "+ [X] ",
        ] {
            if let Some(after) = line.strip_prefix(checkbox) {
                line = after;
                break;
            }
        }
        if line != before {
            continue;
        }
        for bullet in ["- ", "* ", "+ ", "-\t", "*\t", "+\t"] {
            if let Some(after) = line.strip_prefix(bullet) {
                line = after;
                break;
            }
        }
        if line != before {
            continue;
        }
        let digits = line.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 {
            let after = &line[digits..];
            if let Some(rest) = after
                .strip_prefix(". ")
                .or_else(|| after.strip_prefix(") "))
            {
                line = rest;
                continue;
            }
        }
        break;
    }
    line.trim()
}

fn clean_inline_markdown(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut prev_space = true;
    let mut prev_alnum = false;

    let push_char = |out: &mut String, ch: char, prev_space: &mut bool, prev_alnum: &mut bool| {
        if ch.is_whitespace() {
            if !*prev_space {
                out.push(' ');
                *prev_space = true;
                *prev_alnum = false;
            }
        } else {
            out.push(ch);
            *prev_space = false;
            *prev_alnum = ch.is_alphanumeric();
        }
    };

    while i < bytes.len() {
        // Embedded wikilink or wikilink: ![[target|alias]], [[target|alias]], or target
        let link_prefix = if bytes[i..].starts_with(b"![[") {
            3
        } else if bytes[i..].starts_with(b"[[") {
            2
        } else {
            0
        };
        if link_prefix > 0
            && let Some(end_rel) = input[i + link_prefix..].find("]]")
        {
            let inner = &input[i + link_prefix..i + link_prefix + end_rel];
            let shown = inner
                .split_once('|')
                .map_or(inner, |(_, alias)| alias)
                .trim();
            for ch in shown.chars() {
                push_char(&mut out, ch, &mut prev_space, &mut prev_alnum);
            }
            i += link_prefix + end_rel + 2;
            continue;
        }
        // Image: ![alt](url) -> alt
        if bytes[i..].starts_with(b"![")
            && let Some((label, consumed)) = parse_md_link(&input[i + 1..])
        {
            let cleaned = clean_inline_markdown(label);
            for ch in cleaned.chars() {
                push_char(&mut out, ch, &mut prev_space, &mut prev_alnum);
            }
            i += 1 + consumed;
            continue;
        }
        // Link: [label](url) -> label
        if bytes[i] == b'['
            && let Some((label, consumed)) = parse_md_link(&input[i..])
        {
            let cleaned = clean_inline_markdown(label);
            for ch in cleaned.chars() {
                push_char(&mut out, ch, &mut prev_space, &mut prev_alnum);
            }
            i += consumed;
            continue;
        }
        // Strikethrough ~~
        if bytes[i..].starts_with(b"~~") {
            i += 2;
            continue;
        }
        // Emphasis/code markers: `*` and `` ` ``
        if matches!(bytes[i], b'*' | b'`') {
            i += 1;
            continue;
        }
        // Underscore emphasis, preserving snake_case identifiers.
        if bytes[i] == b'_' {
            let next_alnum = input[i + 1..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
            if prev_alnum && next_alnum {
                push_char(&mut out, '_', &mut prev_space, &mut prev_alnum);
            }
            i += 1;
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        push_char(&mut out, ch, &mut prev_space, &mut prev_alnum);
        i += ch.len_utf8();
    }
    out.trim().to_owned()
}

fn parse_md_link(input: &str) -> Option<(&str, usize)> {
    let rest = input.strip_prefix('[')?;
    let close_bracket = rest.find("](")?;
    let label = &rest[..close_bracket];
    let after_open = &rest[close_bracket + 2..];
    let close_paren = after_open.find(')')?;
    let consumed = 1 + close_bracket + 2 + close_paren + 1;
    Some((label, consumed))
}

fn truncate_at_chars(text: &str, max_chars: usize) -> &str {
    let mut end = text.len();
    for (count, (index, _)) in text.char_indices().enumerate() {
        if count == max_chars {
            end = index;
            break;
        }
    }
    let slice = &text[..end];
    if end < text.len()
        && let Some(space) = slice.rfind(char::is_whitespace)
        && space > slice.len() / 2
    {
        return slice[..space].trim_end();
    }
    slice.trim_end()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn entry(path: &str, instant: &str, preview: &str) -> RecentEntry {
        let ts: Timestamp = instant.parse().unwrap();
        RecentEntry {
            relative_path: path.to_owned(),
            mtime_ns: i64::try_from(ts.as_nanosecond()).unwrap(),
            preview: preview.to_owned(),
            file_kind: FileKind::from_path(path),
        }
    }

    #[test]
    fn a_file_that_may_quote_a_restricted_folder_says_so() {
        let held = |path: &str, copy| crate::folder_sync::HeldEntry {
            rid: sync_protocol::types::Id([1; 16]),
            path: path.to_owned(),
            copy,
            shown: crate::folder_sync::Shown::default(),
        };
        let screen = crate::folder_sync::FolderSyncScreen {
            held: vec![held("Bonus.md", true), held("Plan.md", false)],
            ..Default::default()
        };
        let messages: Vec<String> = Attention::of_sync(&screen, false, crate::i18n::Lang::En)
            .into_iter()
            .map(|line| line.message)
            .collect();
        assert_eq!(
            messages,
            [
                "Bonus.md may contain something from a restricted folder.",
                "Plan.md differs from the synced version."
            ]
        );
    }

    #[test]
    fn file_kind_and_lowercase_extension_classify_workspace_files() {
        assert_eq!(
            FileKind::of("markdown", "Notes/Plan.md"),
            FileKind::Markdown
        );
        assert_eq!(FileKind::of("file", "Docs/Report.PDF"), FileKind::Pdf);
        assert_eq!(FileKind::of("file", "Docs/Brief.docx"), FileKind::Document);
        assert_eq!(FileKind::of("file", "Docs/Legacy.doc"), FileKind::Document);
        assert_eq!(FileKind::of("file", "Docs/Memo.rtf"), FileKind::Document);
        assert_eq!(
            FileKind::of("file", "Slides/Deck.PPTX"),
            FileKind::Presentation
        );
        assert_eq!(
            FileKind::of("file", "Slides/Talk.key"),
            FileKind::Presentation
        );
        assert_eq!(
            FileKind::of("file", "Data/Budget.xlsx"),
            FileKind::Spreadsheet
        );
        assert_eq!(
            FileKind::of("file", "Data/Export.CSV"),
            FileKind::Spreadsheet
        );
        assert_eq!(FileKind::of("file", "Media/Photo.PNG"), FileKind::Image);
        assert_eq!(FileKind::of("file", "Media/Vector.svg"), FileKind::Image);
        assert_eq!(FileKind::of("file", "Notes/readme.txt"), FileKind::Other);
        assert_eq!(FileKind::of("file", "Makefile"), FileKind::Other);

        assert_eq!(lowercase_extension("Report.PDF").as_deref(), Some(".pdf"));
        assert_eq!(lowercase_extension("Deck.PPTX").as_deref(), Some(".pptx"));
        assert_eq!(lowercase_extension("Makefile"), None);
        assert_eq!(lowercase_extension(".env"), None);

        let pdf = RecentEntry::from_file_summary(local_core::RecentFileSummary {
            relative_path: "Docs/Report.PDF".to_owned(),
            kind: "file".to_owned(),
            mtime_ns: 0,
            body_excerpt: "ignored".to_owned(),
        });
        assert_eq!(pdf.file_kind, FileKind::Pdf);
        assert!(pdf.preview.is_empty());
    }

    #[test]
    fn time_buckets_classify_dates_across_ranges_and_year_boundaries() {
        let today = date(2026, 12, 18);
        assert_eq!(TimeBucket::of(date(2026, 12, 19), today), TimeBucket::Today);
        assert_eq!(TimeBucket::of(date(2026, 12, 18), today), TimeBucket::Today);
        assert_eq!(
            TimeBucket::of(date(2026, 12, 17), today),
            TimeBucket::Yesterday
        );
        assert_eq!(
            TimeBucket::of(date(2026, 12, 16), today),
            TimeBucket::Previous7Days
        );
        assert_eq!(
            TimeBucket::of(date(2026, 12, 11), today),
            TimeBucket::Previous7Days
        );
        assert_eq!(
            TimeBucket::of(date(2026, 12, 10), today),
            TimeBucket::Previous30Days
        );
        assert_eq!(
            TimeBucket::of(date(2026, 11, 18), today),
            TimeBucket::Previous30Days
        );
        assert_eq!(
            TimeBucket::of(date(2026, 11, 17), today),
            TimeBucket::Month {
                year: 2026,
                month: 11
            }
        );
        assert_eq!(
            TimeBucket::of(date(2026, 1, 5), today),
            TimeBucket::Month {
                year: 2026,
                month: 1
            }
        );
        assert_eq!(
            TimeBucket::of(date(2025, 12, 31), today),
            TimeBucket::Year(2025)
        );
        assert_eq!(
            TimeBucket::of(date(2024, 6, 1), today),
            TimeBucket::Year(2024)
        );

        assert_eq!(TimeBucket::Today.label(), "Today");
        assert_eq!(TimeBucket::Yesterday.label(), "Yesterday");
        assert_eq!(TimeBucket::Previous7Days.label(), "Previous 7 Days");
        assert_eq!(TimeBucket::Previous30Days.label(), "Previous 30 Days");
        assert_eq!(
            TimeBucket::Month {
                year: 2026,
                month: 11
            }
            .label(),
            "November"
        );
        assert_eq!(TimeBucket::Year(2025).label(), "2025");

        // Early January still groups late December into Previous 7 / 30 Days
        // before falling back to the earlier year bucket.
        let jan = date(2026, 1, 5);
        assert_eq!(
            TimeBucket::of(date(2025, 12, 30), jan),
            TimeBucket::Previous7Days
        );
        assert_eq!(
            TimeBucket::of(date(2025, 12, 15), jan),
            TimeBucket::Previous30Days
        );
        assert_eq!(
            TimeBucket::of(date(2025, 12, 1), jan),
            TimeBucket::Year(2025)
        );
    }

    #[test]
    fn recent_groups_bucket_notes_format_dates_and_disambiguate_across_groups() {
        let now: Timestamp = "2026-12-18T19:00:00Z".parse().unwrap();
        let zone = TimeZone::UTC;
        let entries = vec![
            entry("Plan.md", "2026-12-18T14:32:00Z", "Today plan"),
            entry("Daily/Log.md", "2026-12-17T09:00:00Z", "Yesterday log"),
            entry("Work/Q4/Draft.md", "2026-12-14T11:00:00Z", "Draft"),
            entry("Notes/Review.md", "2026-12-01T11:00:00Z", "Review"),
            entry("Archive/Plan.md", "2026-10-12T11:00:00Z", "Old plan"),
            entry("Legacy.md", "2025-08-03T11:00:00Z", "Last year"),
        ];

        let groups = RecentGroup::list(&entries, now, &zone);
        let labels: Vec<&str> = groups.iter().map(|group| group.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Today",
                "Yesterday",
                "Previous 7 Days",
                "Previous 30 Days",
                "October",
                "2025",
            ]
        );
        assert_eq!(groups[0].notes[0].date_label, "14:32");
        assert_eq!(groups[0].notes[0].folder, None);
        assert!(groups[0].notes[0].shares_title);
        assert_eq!(groups[1].notes[0].date_label, "Yesterday");
        assert_eq!(groups[1].notes[0].folder.as_deref(), Some("Daily"));
        assert!(!groups[1].notes[0].shares_title);
        assert_eq!(groups[2].notes[0].date_label, "Dec 14");
        assert_eq!(groups[2].notes[0].folder.as_deref(), Some("Q4"));
        assert_eq!(groups[3].notes[0].date_label, "Dec 1");
        assert_eq!(groups[4].notes[0].date_label, "Oct 12");
        assert!(groups[4].notes[0].shares_title);
        assert_eq!(groups[5].notes[0].date_label, "Aug 3, 2025");
    }

    #[test]
    fn extract_preview_strips_frontmatter_and_markdown_syntax_and_bounds_length() {
        let md = "\
---
id: note_01k00000000000000000000001
type: note
---

# Plan

> - **Buy** *fresh* seeds for `bed_north`
- [ ] Water [tomatoes](https://example.com/t)
1. Check [[Garden/Compost|compost bin]]
---
```rust
let x = 1;
```
![Photo](garden.png) ready for ~~winter~~ spring.
";
        assert_eq!(
            extract_preview_for(md, Some("Plan")),
            "Buy fresh seeds for bed_north\n\
             Water tomatoes\n\
             Check compost bin\n\
             let x = 1;\n\
             Photo ready for winter spring."
        );
        assert_eq!(extract_preview("# Plan\n\nBody text."), "Plan\nBody text.");
        assert_eq!(extract_preview_for("# Plan\n", Some("Plan")), "");

        // Line cap (6 lines) and char cap (240 chars) with multi-byte UTF-8.
        let many_lines = (1..=10)
            .map(|n| format!("Line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            extract_preview(&many_lines),
            "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6"
        );
        let long_utf8 = "café ".repeat(80);
        let truncated = extract_preview(&long_utf8);
        assert!(truncated.chars().count() <= PREVIEW_MAX_CHARS);
        assert!(truncated.ends_with("café"));
    }

    #[test]
    fn extract_preview_formats_embedded_wikilinks_without_leading_bang() {
        assert_eq!(extract_preview("![[Small note]]"), "Small note");
        assert_eq!(
            extract_preview("See ![[Small note|Alias]] here."),
            "See Alias here."
        );
        assert_eq!(extract_preview("![[photo.png]]"), "photo.png");
    }

    #[test]
    fn folder_name_returns_immediate_parent_or_none_at_root() {
        assert_eq!(folder_name("Plan.md"), None);
        assert_eq!(folder_name("Ideas/Plan.md").as_deref(), Some("Ideas"));
        assert_eq!(folder_name("Work/2026/Q4/Plan.md").as_deref(), Some("Q4"));
    }
}
