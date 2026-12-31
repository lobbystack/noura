//! Host-side `.ics` calendar import and shared Calendar object helpers.
//!
//! Reads a user-picked `.ics` file with strict size and file-type checks,
//! parses it through `ics-import`, and creates canonical Markdown `calendar`
//! and `event` objects via `local-core`'s schema-checked durable writes.

use std::collections::{BTreeMap, HashSet};
use std::io::Read as _;
use std::path::Path;

use ics_import::{
    ImportError, ImportOptions, ImportedEvent, ImportedTask, MAX_ICS_BYTES, import_ics_bytes,
};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use local_core::{CreateObjectInput, WorkspaceEngine, WorkspaceObject};
use serde_json::{Map, Value, json};
use workspace_format::{MAX_FILE_NAME_CHARS, ObjectTypeRegistry};

use crate::AppError;
use crate::i18n::Lang;

/// Schema for Noura's `calendar` object type (`docs/workspace-format/v1.md`).
pub(crate) const CALENDAR_SCHEMA: &str = r#"{"properties":[
  {"name":"color","kind":{"enum":["red","orange","yellow","green","blue","purple","brown","gray"]},"default":"blue"}
]}"#;

/// Schema for Noura's `event` object type (`docs/workspace-format/v1.md`).
pub(crate) const EVENT_SCHEMA: &str = r#"{"properties":[
  {"name":"calendar","kind":{"id":"calendar"}},
  {"name":"start","kind":"date"},
  {"name":"end","kind":"date","nullable":true}
]}"#;

/// Schema for Noura's `task` object type (`docs/workspace-format/v1.md`).
pub(crate) const TASK_SCHEMA: &str = r#"{"properties":[
  {"name":"status","kind":{"enum":["todo","in-progress","done","cancelled"]},"default":"todo"},
  {"name":"priority","kind":{"enum":["low","medium","high","urgent"]},"default":"medium"},
  {"name":"assignee","kind":"string","nullable":true},
  {"name":"project","kind":{"reference":"project"},"nullable":true},
  {"name":"source","kind":{"reference":"*"},"nullable":true},
  {"name":"due","kind":"date","nullable":true},
  {"name":"kanban_order","kind":"string"}
]}"#;

/// Summary returned after importing an `.ics` file into a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarImportSummary {
    pub imported: usize,
    pub skipped: usize,
    pub calendar_id: String,
}

/// Build an [`ObjectTypeRegistry`] with the canonical `calendar`, `event`, and `task` schemas.
pub(crate) fn calendar_types_registry() -> ObjectTypeRegistry {
    let mut registry = ObjectTypeRegistry::new();
    let calendar_schema = serde_json::from_str(CALENDAR_SCHEMA).expect("valid calendar schema");
    let event_schema = serde_json::from_str(EVENT_SCHEMA).expect("valid event schema");
    let task_schema = serde_json::from_str(TASK_SCHEMA).expect("valid task schema");
    registry
        .register("calendar", calendar_schema)
        .expect("register calendar schema");
    registry
        .register("event", event_schema)
        .expect("register event schema");
    registry
        .register("task", task_schema)
        .expect("register task schema");
    registry
}

/// Localized fallback title for an event that has no `SUMMARY`.
pub(crate) fn untitled_event(lang: Lang) -> &'static str {
    lang.pick(
        "Untitled event",
        "Événement sans titre",
        "Evento sin título",
    )
}

/// Localized fallback title for a task that has no `SUMMARY`.
pub(crate) fn untitled_task(lang: Lang) -> &'static str {
    lang.pick("Untitled task", "Tâche sans titre", "Tarea sin título")
}

/// Return the first free workspace-relative path for a synced task in `Tasks/`.
pub(crate) fn free_task_path(
    engine: &WorkspaceEngine,
    title: &str,
    fallback_title: &str,
) -> String {
    engine.free_object_path_in("Tasks", title, fallback_title)
}

/// Build synced frontmatter properties for an [`ImportedTask`], leaving
/// local-only fields (`project`, `assignee`, `source`, `kanban_order`,
/// `repeat_from`, `repeat_log`) untouched when applying patches.
pub(crate) fn task_properties_from_imported(
    task: &ImportedTask,
    include_uid: bool,
) -> (BTreeMap<String, Value>, Vec<String>) {
    let mut properties = BTreeMap::new();
    let mut remove = Vec::new();
    properties.insert(
        "status".to_owned(),
        Value::String(task.status.as_noura_str().to_owned()),
    );
    properties.insert(
        "priority".to_owned(),
        Value::String(task.priority.as_noura_str().to_owned()),
    );
    if let Some(due) = task.due {
        properties.insert("due".to_owned(), Value::String(due.to_noura_string()));
    } else {
        remove.push("due".to_owned());
    }
    if let Some(tz) = &task.time_zone {
        properties.insert("time_zone".to_owned(), Value::String(tz.clone()));
    } else {
        remove.push("time_zone".to_owned());
    }
    if let Some(repeat) = &task.repeat {
        properties.insert("repeat".to_owned(), Value::String(repeat.clone()));
    } else {
        remove.push("repeat".to_owned());
    }
    if !task.repeat_except.is_empty() {
        properties.insert(
            "repeat_except".to_owned(),
            json!(
                task.repeat_except
                    .iter()
                    .map(Date::to_string)
                    .collect::<Vec<_>>()
            ),
        );
    } else {
        remove.push("repeat_except".to_owned());
    }
    if let Some(reminder) = &task.reminder {
        properties.insert("reminder".to_owned(), Value::String(reminder.clone()));
    } else {
        remove.push("reminder".to_owned());
    }
    if include_uid && let Some(uid) = &task.uid {
        properties.insert("uid".to_owned(), Value::String(uid.clone()));
    }
    (properties, remove)
}

/// Localized fallback title for a newly created calendar.
pub(crate) fn default_calendar_name(lang: Lang) -> &'static str {
    lang.pick("Calendar", "Calendrier", "Calendario")
}

/// Return the first free workspace-relative path for an imported event:
/// `Events/<Title>.md`, then `Events/<YYYY-MM-DD>/<Title>.md`, then
/// `Events/<YYYY-MM-DD>/<Title> 1.md`, etc.
pub(crate) fn free_event_path(
    engine: &WorkspaceEngine,
    title: &str,
    first_date: Date,
    fallback_title: &str,
) -> String {
    let base = workspace_format::normalize_file_name(title);
    let fallback = workspace_format::normalize_file_name(fallback_title);
    let fallback = if fallback.is_empty() {
        "Event"
    } else {
        &fallback
    };
    let stem_base = if base.is_empty() { fallback } else { &base };
    let root = engine.root();

    let first = format!("Events/{stem_base}.md");
    if is_free_event_path(root, &first) {
        return first;
    }

    for number in 0u32..10_000 {
        let suffix = match number {
            0 => String::new(),
            _ => format!(" {number}"),
        };
        let room = MAX_FILE_NAME_CHARS.saturating_sub(suffix.chars().count());
        let stem: String = stem_base.chars().take(room).collect();
        let name = format!("{}{suffix}", stem.trim_end());
        let candidate = format!("Events/{first_date}/{name}.md");
        if is_free_event_path(root, &candidate) {
            return candidate;
        }
    }

    format!("Events/{first_date}/{stem_base}.md")
}

fn is_free_event_path(root: &Path, relative: &str) -> bool {
    !workspace_format::is_instruction_path(relative)
        && std::fs::symlink_metadata(root.join(relative)).is_err()
}

/// Convert an [`ImportedEvent`] into canonical Noura event frontmatter properties.
pub(crate) fn event_properties_from_imported(
    calendar_id: &str,
    event: &ImportedEvent,
    include_uid: bool,
) -> BTreeMap<String, Value> {
    let mut properties = BTreeMap::new();
    properties.insert("calendar".to_owned(), Value::String(calendar_id.to_owned()));
    properties.insert("start".to_owned(), Value::String(event.start_string()));
    properties.insert(
        "end".to_owned(),
        event.end_string().map_or(Value::Null, Value::String),
    );
    if let Some(tz) = &event.time_zone {
        properties.insert("time_zone".to_owned(), Value::String(tz.clone()));
    }
    if let Some(repeat) = &event.repeat {
        properties.insert("repeat".to_owned(), Value::String(repeat.clone()));
    }
    if !event.repeat_except.is_empty() {
        properties.insert(
            "repeat_except".to_owned(),
            json!(
                event
                    .repeat_except
                    .iter()
                    .map(Date::to_string)
                    .collect::<Vec<_>>()
            ),
        );
    }
    if !event.repeat_changes.is_empty() {
        let changes: Vec<Value> = event
            .repeat_changes
            .iter()
            .map(|change| {
                let mut map = Map::new();
                map.insert("date".to_owned(), Value::String(change.date.to_string()));
                map.insert(
                    "start".to_owned(),
                    Value::String(change.start.to_noura_string()),
                );
                if let Some(end) = change.end {
                    map.insert("end".to_owned(), Value::String(end.to_noura_string()));
                }
                if let Some(title) = &change.title {
                    map.insert("title".to_owned(), Value::String(title.clone()));
                }
                Value::Object(map)
            })
            .collect();
        properties.insert("repeat_changes".to_owned(), Value::Array(changes));
    }
    if let Some(reminder) = &event.reminder {
        properties.insert("reminder".to_owned(), Value::String(reminder.clone()));
    }
    if let Some(location) = &event.location {
        properties.insert("location".to_owned(), Value::String(location.clone()));
    }
    if include_uid && let Some(uid) = &event.uid {
        properties.insert("uid".to_owned(), Value::String(uid.clone()));
    }
    properties
}

/// Read a user-picked `.ics` file safely: refuse symlinks, non-regular files,
/// and files exceeding `MAX_ICS_BYTES`.
pub(crate) fn read_ics_file_safely(path: &Path, lang: Lang) -> Result<Vec<u8>, AppError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| {
        AppError::new(
            "ics_read_failed",
            lang.pick(
                "Noura couldn't read that calendar file.",
                "Noura n'a pas pu lire ce fichier de calendrier.",
                "Noura no pudo leer ese archivo de calendario.",
            ),
        )
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(AppError::new(
            "ics_invalid_file",
            lang.pick(
                "Choose a regular .ics file, not a link or folder.",
                "Choisissez un fichier .ics ordinaire, pas un lien ni un dossier.",
                "Elige un archivo .ics normal, no un enlace ni una carpeta.",
            ),
        ));
    }
    if meta.len() > MAX_ICS_BYTES as u64 {
        return Err(import_error_to_app(ImportError::TooLarge, lang));
    }
    let file = std::fs::File::open(path).map_err(|_| {
        AppError::new(
            "ics_read_failed",
            lang.pick(
                "Noura couldn't read that calendar file.",
                "Noura n'a pas pu lire ce fichier de calendrier.",
                "Noura no pudo leer ese archivo de calendario.",
            ),
        )
    })?;
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0).min(MAX_ICS_BYTES));
    file.take(MAX_ICS_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| {
            AppError::new(
                "ics_read_failed",
                lang.pick(
                    "Noura couldn't read that calendar file.",
                    "Noura n'a pas pu lire ce fichier de calendrier.",
                    "Noura no pudo leer ese archivo de calendario.",
                ),
            )
        })?;
    if bytes.len() > MAX_ICS_BYTES {
        return Err(import_error_to_app(ImportError::TooLarge, lang));
    }
    Ok(bytes)
}

fn import_error_to_app(error: ImportError, lang: Lang) -> AppError {
    let (code, message) = match error {
        ImportError::TooLarge => (
            "ics_too_large",
            lang.pick(
                "The calendar file is larger than 16 MB.",
                "Le fichier de calendrier dépasse 16 Mo.",
                "El archivo de calendario supera los 16 MB.",
            ),
        ),
        ImportError::TooManyEvents => (
            "ics_too_many_events",
            lang.pick(
                "The calendar file has more than 10,000 events.",
                "Le fichier de calendrier contient plus de 10 000 événements.",
                "El archivo de calendario tiene más de 10 000 eventos.",
            ),
        ),
        ImportError::InvalidUtf8 => (
            "ics_invalid_utf8",
            lang.pick(
                "The calendar file isn't valid UTF-8 text.",
                "Le fichier de calendrier n'est pas en UTF-8 valide.",
                "El archivo de calendario no es texto UTF-8 válido.",
            ),
        ),
        ImportError::InvalidCalendar => (
            "ics_invalid_calendar",
            lang.pick(
                "That file isn't a valid .ics calendar.",
                "Ce fichier n'est pas un calendrier .ics valide.",
                "Ese archivo no es un calendario .ics válido.",
            ),
        ),
    };
    AppError::new(code, message)
}

/// Ensure a target calendar object exists and return its stable ID.
pub(crate) fn ensure_calendar_for_import(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    requested_id: Option<&str>,
    suggested_name: Option<&str>,
    lang: Lang,
) -> Result<String, AppError> {
    let existing = engine
        .list_objects("calendar")
        .map_err(|error| AppError::from_change(error, "Calendars"))?;

    if let Some(id) = requested_id {
        if existing.iter().any(|cal| cal.id == id) {
            return Ok(id.to_owned());
        }
        return Err(AppError::new(
            "calendar_not_found",
            lang.pick(
                "The selected calendar no longer exists.",
                "Le calendrier sélectionné n'existe plus.",
                "El calendario seleccionado ya no existe.",
            ),
        ));
    }

    if let Some(name) = suggested_name.map(str::trim).filter(|n| !n.is_empty()) {
        if let Some(found) = existing
            .iter()
            .find(|cal| cal.title.eq_ignore_ascii_case(name))
        {
            return Ok(found.id.clone());
        }
        return create_calendar(engine, registry, name, "blue", &existing);
    }

    if let Some(first) = existing.first() {
        return Ok(first.id.clone());
    }

    create_calendar(
        engine,
        registry,
        default_calendar_name(lang),
        "blue",
        &existing,
    )
}

/// Create a canonical calendar file in `Calendars/`.
pub(crate) fn create_calendar(
    engine: &WorkspaceEngine,
    registry: &ObjectTypeRegistry,
    name: &str,
    color: &str,
    _existing: &[WorkspaceObject],
) -> Result<String, AppError> {
    let safe = workspace_format::normalize_file_name(name);
    let title = if safe.is_empty() { "Calendar" } else { &safe };
    let path = engine.free_object_path_in("Calendars", title, "Calendar");
    let mut properties = BTreeMap::new();
    properties.insert("color".to_owned(), Value::String(color.to_owned()));
    let created = engine
        .create_object_checked(
            CreateObjectInput {
                object_type: "calendar".to_owned(),
                title: title.to_owned(),
                body: String::new(),
                relative_path: Some(path),
                properties,
            },
            registry,
        )
        .map_err(|error| AppError::from_change(error, "Calendars"))?;
    Ok(created.value.id)
}

/// Import all supported events from the `.ics` file at `path` into `engine`.
pub fn import_ics_into(
    engine: &WorkspaceEngine,
    path: &Path,
    calendar_id: Option<&str>,
    time_zone: &TimeZone,
    lang: Lang,
) -> Result<CalendarImportSummary, AppError> {
    let bytes = read_ics_file_safely(path, lang)?;
    let parsed = import_ics_bytes(&bytes, &ImportOptions::with_time_zone(time_zone.clone()))
        .map_err(|error| import_error_to_app(error, lang))?;

    let registry = calendar_types_registry();
    let target_calendar = ensure_calendar_for_import(
        engine,
        &registry,
        calendar_id,
        parsed.calendar_name.as_deref(),
        lang,
    )?;

    // Track UIDs already present in the target calendar so re-importing is idempotent.
    let mut existing_uids: HashSet<String> = engine
        .list_objects("event")
        .map_err(|error| AppError::from_change(error, "Events"))?
        .into_iter()
        .filter(|event| {
            event.properties.get("calendar").and_then(Value::as_str)
                == Some(target_calendar.as_str())
        })
        .filter_map(|event| {
            event
                .properties
                .get("uid")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect();

    let fallback_title = untitled_event(lang);
    let mut imported = 0usize;
    let mut skipped = parsed.skipped.len();

    for event in &parsed.events {
        if let Some(uid) = &event.uid
            && !existing_uids.insert(uid.clone())
        {
            skipped += 1;
            continue;
        }
        let title = if event.title.trim().is_empty() {
            fallback_title
        } else {
            event.title.trim()
        };
        let relative_path =
            free_event_path(engine, title, event.start.local_date(), fallback_title);
        let properties = event_properties_from_imported(&target_calendar, event, true);
        let input = CreateObjectInput {
            object_type: "event".to_owned(),
            title: title.to_owned(),
            body: event.notes.clone(),
            relative_path: Some(relative_path.clone()),
            properties,
        };
        match engine.create_object_checked(input, &registry) {
            Ok(_) => imported += 1,
            Err(error) => {
                tracing::warn!(%relative_path, code = %error.code, "skipped event during .ics import");
                skipped += 1;
            }
        }
    }

    Ok(CalendarImportSummary {
        imported,
        skipped,
        calendar_id: target_calendar,
    })
}

/// Format the concise bottom-right notice shown after `.ics` import finishes.
pub(crate) fn import_notice_message(summary: &CalendarImportSummary, lang: Lang) -> String {
    match (summary.imported, summary.skipped) {
        (1, 0) => lang
            .pick(
                "Imported 1 event",
                "1 événement importé",
                "1 evento importado",
            )
            .to_owned(),
        (n, 0) => match lang {
            Lang::En => format!("Imported {n} events"),
            Lang::Fr => format!("{n} événements importés"),
            Lang::Es => format!("{n} eventos importados"),
        },
        (1, s) => match lang {
            Lang::En => format!("Imported 1 event, {s} skipped"),
            Lang::Fr => format!("1 événement importé, {s} ignorés"),
            Lang::Es => format!("1 evento importado, {s} omitidos"),
        },
        (n, s) => match lang {
            Lang::En => format!("Imported {n} events, {s} skipped"),
            Lang::Fr => format!("{n} événements importés, {s} ignorés"),
            Lang::Es => format!("{n} eventos importados, {s} omitidos"),
        },
    }
}
