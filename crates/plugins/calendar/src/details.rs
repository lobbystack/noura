//! The popover beside the entry you select. An event of yours edits in
//! place, each change written to its file as you make it: its title, its
//! day and times or its days, All day, its calendar and its notes, with
//! Delete under them. Any other entry shows what it is, when, a field or
//! two such as a meeting's attendees or a task's status, and Open.
//!
//! Times step by 15 minutes and read on a 24-hour clock, as the Inbox's
//! do. An end on another day than the start names its weekday.

use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Time},
};
use plugin_sdk::{
    Color, EditableStyle, Error, Value, View, controls as ui_controls,
    locale::{self, Lang},
    navigation,
    objects::{self, Changes, NewObject, Object},
};
use repeats::{
    Rule,
    controls::{self, Controls, Held},
    reminder::{self, Kind as ReminderKind, Reminder},
    when::When,
};
use serde_json::{Map, Value as Json, json};

use crate::{
    calendars::{self, Own},
    dates::{Now, add_days, day_name},
    entries::Entry,
    names,
    series::{Scope, Series},
    types::EVENT,
};

/// The popover's node ID, and the IDs of what it holds.
pub(crate) const POPOVER: &str = "details";
pub(crate) const TITLE: &str = "event-title";
pub(crate) const DAY: &str = "event-day";
pub(crate) const LAST: &str = "event-last";
pub(crate) const START: &str = "event-start";
pub(crate) const END: &str = "event-end";
pub(crate) const ALL_DAY: &str = "event-all-day";
pub(crate) const REMINDER: &str = "event-reminder";
pub(crate) const CALENDAR: &str = "event-calendar";
pub(crate) const NOTES: &str = "event-notes";

/// What the IDs of the controls that say how it repeats start with, before
/// the names `repeats` gives them.
const REPEAT: &str = "event-";

/// The control of [`repeats::controls`] the node `node` is, by its name.
pub(crate) fn repeat_control(node: &str) -> Option<&str> {
    let name = node.strip_prefix(REPEAT)?;
    (name == controls::PICKER || name.starts_with(controls::ROW)).then_some(name)
}

/// The controls that say how the event `entry` repeats, as the date it
/// shows has them, or none without a start Noura can read.
pub(crate) fn repeating(now: &Now, entry: &Entry) -> Option<Controls> {
    let text = |key: &str| entry.properties.get(key).and_then(Json::as_str);
    let held = match (&entry.series, text("repeat")) {
        (Some(series), _) => Held::Every(series.rule.clone()),
        (None, Some(rule)) if !rule.trim().is_empty() => Held::Unreadable,
        _ => Held::Never,
    };
    Some(Controls {
        date: When::parse(&entry.start, text("time_zone"), &now.zone)?,
        held,
        from_done: None,
    })
}

/// What an event's details show besides its entry: its file's path and
/// notes, your own calendars, the ID of the one it's in, what its fields
/// name it, and whether the rows that make a rule show.
pub(crate) type EventParts<'a> = (
    (&'a str, &'a str),
    &'a [Own],
    Option<&'a str>,
    &'a str,
    bool,
);
pub(crate) const DELETE: &str = "delete-event";
pub(crate) const OPEN: &str = "open";

/// The title a new event takes, and the calendar Noura makes for your
/// first event when you have none.
fn new_event_title() -> &'static str {
    locale::lang().pick("New event", "Nouvel événement", "Nuevo evento")
}

fn first_calendar_title() -> &'static str {
    locale::lang().pick("Calendar", "Calendrier", "Calendario")
}

/// The key of the entry a new event draws before it has a file.
pub(crate) const DRAFT: &str = "new-event:start";

/// A new event you haven't changed yet: it shows on the grid with its
/// popover, and gets its file with your first change. Closing the popover
/// before that leaves nothing behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) day: Date,
    /// The calendar it goes to, or none while you have none.
    pub(crate) calendar: Option<String>,
}

impl Draft {
    /// From 9:00 to 10:00 on its day.
    fn span(&self, now: &Now) -> Span {
        Span::AllDay {
            first: self.day,
            after: add_days(self.day, 1),
        }
        .all_day(now, false)
    }

    /// The entry the grid and the popover show.
    pub(crate) fn entry(&self, now: &Now) -> Entry {
        let (start, end) = self.span(now).written(now);
        let mut properties = Map::new();
        properties.insert("start".into(), json!(start));
        properties.insert("end".into(), json!(end));
        if let Some(calendar) = &self.calendar {
            properties.insert("calendar".into(), json!(calendar));
        }
        Entry {
            key: DRAFT.to_owned(),
            source_id: String::new(),
            shared_id: false,
            source_type: EVENT.to_owned(),
            title: new_event_title().to_owned(),
            property: "start".to_owned(),
            start,
            end,
            properties: properties.into(),
            series: None,
            date: None,
        }
    }

    /// Create the event as `edit`, your first change, makes it, and return
    /// its stable ID, or none when `edit` changes nothing. An event with no
    /// calendar takes your first, which Noura makes when you have none.
    pub(crate) fn create(
        self,
        now: &Now,
        edit: Edit,
        own: &[Own],
    ) -> Result<Option<String>, String> {
        let mut title = new_event_title().to_owned();
        let mut body = String::new();
        let mut calendar = self.calendar.clone();
        let mut span = self.span(now);
        let mut repeat = None;
        let mut reminder = None;
        match edit {
            Edit::Title(typed) => {
                let typed = names::file_name(&typed);
                if typed.is_empty() || typed == title {
                    return Ok(None);
                }
                title = typed;
            }
            Edit::Calendar(chosen) => calendar = Some(chosen),
            Edit::Notes(notes) => body = notes,
            Edit::Repeat(None) => return Ok(None),
            Edit::Repeat(Some(rule)) => repeat = Some(rule),
            Edit::Reminder(chosen) => reminder = Some(chosen),
            edit => span = edit.moves(span, now).unwrap_or(span),
        }
        let calendar = match calendar.or_else(|| own.first().map(|calendar| calendar.id.clone())) {
            Some(id) => id,
            None => {
                calendars::create(first_calendar_title(), own).map_err(|error| problem(&error))?
            }
        };
        let (start, end) = span.written(now);
        let mut properties = json!({ "calendar": calendar, "start": start });
        if let Some(end) = end {
            properties["end"] = json!(end);
        }
        if let (Some(chosen), Some(when)) = (reminder, When::parse(&start, None, &now.zone))
            && let Some(value) = chosen.property_value(ReminderKind::Event, &when)
        {
            properties["reminder"] = json!(value);
        }
        if let (Some(rule), Json::Object(properties)) = (repeat, &mut properties) {
            let repeats = repeating_by(now, properties, &rule);
            properties.extend(repeats);
        }
        // Noura numbers the name after one that's taken.
        objects::create(&NewObject {
            object_type: EVENT.to_owned(),
            title,
            path: None,
            body,
            properties: properties.to_string(),
        })
        .map(|object| Some(object.id))
        .map_err(|error| problem(&error))
    }
}

/// What an event whose file holds `properties` holds too once it repeats by
/// `rule`: the rule, and the time zone that keeps its time when the clocks
/// change, this device's unless it names one.
fn repeating_by(now: &Now, properties: &Map<String, Json>, rule: &Rule) -> Map<String, Json> {
    let mut held = Map::new();
    held.insert("repeat".into(), json!(rule.text()));
    let start = properties.get("start").and_then(Json::as_str);
    let timed = start.is_some_and(|start| start.len() > 10);
    if timed
        && !properties.get("time_zone").is_some_and(Json::is_string)
        && let Some(zone) = now.zone.iana_name()
    {
        held.insert("time_zone".into(), json!(zone));
    }
    held
}

/// How far apart the times to pick from are, and how long an event
/// without an end lasts, as the grid draws it.
const STEP: i64 = 15;
const POINT: i64 = 30;

/// When an event happens, as its file holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Span {
    /// Its first day and the day after its last.
    AllDay {
        first: Date,
        after: Date,
    },
    Timed {
        start: Timestamp,
        end: Timestamp,
    },
}

impl Span {
    /// The span of an event whose file holds `properties`, or none
    /// without a start of either form. An end that isn't after the start
    /// takes one day, or 30 minutes.
    pub(crate) fn of(properties: &Map<String, Json>) -> Option<Self> {
        let text = |key: &str| properties.get(key).and_then(Json::as_str);
        Self::between(text("start")?, text("end"))
    }

    /// The span of the date `entry` shows, which isn't its file's own for
    /// the later ones of a series.
    pub(crate) fn shown(entry: &Entry) -> Option<Self> {
        Self::between(&entry.start, entry.end.as_deref())
    }

    /// The span from `start` to `end`, as [`Self::of`] reads them.
    pub(crate) fn between(start: &str, end: Option<&str>) -> Option<Self> {
        if start.len() == 10 {
            let first: Date = start.parse().ok()?;
            let after = end
                .and_then(|end| end.parse::<Date>().ok())
                .filter(|after| *after > first)
                .unwrap_or_else(|| add_days(first, 1));
            return Some(Self::AllDay { first, after });
        }
        let start: Timestamp = start.parse().ok()?;
        let end = end
            .and_then(|end| end.parse::<Timestamp>().ok())
            .filter(|end| *end > start)
            .unwrap_or_else(|| start + SignedDuration::from_mins(POINT));
        Some(Self::Timed { start, end })
    }

    /// The `start` and `end` the file holds. A one-day event holds no
    /// end.
    pub(crate) fn written(self, now: &Now) -> (String, Option<String>) {
        match self {
            Self::AllDay { first, after } => (
                first.to_string(),
                (after > add_days(first, 1)).then(|| after.to_string()),
            ),
            Self::Timed { start, end } => (now.stamp(start), Some(now.stamp(end))),
        }
    }

    /// How long it lasts, in days or on the clock.
    pub(crate) fn length(self) -> SignedDuration {
        match self {
            Self::AllDay { first, after } => {
                SignedDuration::from_hours(24 * i64::from((after - first).get_days()))
            }
            Self::Timed { start, end } => start.duration_until(end),
        }
    }

    /// The first and the last day it covers. An end at midnight ends the
    /// day before.
    pub(crate) fn days(self, now: &Now) -> (Date, Date) {
        match self {
            Self::AllDay { first, after } => (first, add_days(after, -1)),
            Self::Timed { start, end } => {
                let first = now.local(start).date();
                let last = now.local(end - SignedDuration::from_nanos(1)).date();
                (first, last.max(first))
            }
        }
    }

    /// The span moved to start on `day`, as long as before, at the same
    /// time of day.
    fn on_day(self, now: &Now, day: Date) -> Self {
        match self {
            Self::AllDay { first, after } => {
                let length = (after - first).get_days();
                Self::AllDay {
                    first: day,
                    after: add_days(day, i64::from(length)),
                }
            }
            Self::Timed { start, end } => {
                let moved = at(now, day, now.local(start).time()).unwrap_or(start);
                Self::Timed {
                    start: moved,
                    end: moved + start.duration_until(end),
                }
            }
        }
    }

    /// An all-day span that ends on `last`, or on its first day when
    /// `last` is none or before it.
    fn ending(self, last: Option<Date>) -> Self {
        match self {
            Self::AllDay { first, .. } => Self::AllDay {
                first,
                after: add_days(last.filter(|last| *last >= first).unwrap_or(first), 1),
            },
            timed => timed,
        }
    }

    /// A timed span that starts at `time` on its day, as long as before.
    fn starting_at(self, now: &Now, time: Time) -> Self {
        match self {
            Self::Timed { start, end } => {
                let day = now.local(start).date();
                let moved = at(now, day, time).unwrap_or(start);
                Self::Timed {
                    start: moved,
                    end: moved + start.duration_until(end),
                }
            }
            all_day => all_day,
        }
    }

    /// A timed span that ends `minutes` after it starts.
    fn lasting(self, minutes: i64) -> Self {
        match self {
            Self::Timed { start, .. } if minutes > 0 => Self::Timed {
                start,
                end: start + SignedDuration::from_mins(minutes),
            },
            span => span,
        }
    }

    /// The span all day on the days it covers, or from 9:00 to 10:00 on
    /// its first day.
    fn all_day(self, now: &Now, all_day: bool) -> Self {
        match (self, all_day) {
            (Self::Timed { start, end }, true) => {
                let first = now.local(start).date();
                // An end at midnight ends the day before.
                let last = now
                    .local(end - SignedDuration::from_nanos(1))
                    .date()
                    .max(first);
                Self::AllDay {
                    first,
                    after: add_days(last, 1),
                }
            }
            (Self::AllDay { first, .. }, false) => {
                let nine = Time::constant(9, 0, 0, 0);
                let start = at(now, first, nine).unwrap_or(Timestamp::UNIX_EPOCH);
                Self::Timed {
                    start,
                    end: start + SignedDuration::from_hours(1),
                }
            }
            (span, _) => span,
        }
    }
}

/// The instant `time` on `day` in the device's time zone.
fn at(now: &Now, day: Date, time: Time) -> Option<Timestamp> {
    day.to_datetime(time)
        .to_zoned(now.zone.clone())
        .ok()
        .map(|at| at.timestamp())
}

/// `at` on the device's clock, as people there write a time.
fn clock(now: &Now, at: Timestamp) -> String {
    let at = now.local(at);
    locale::time(at.hour(), at.minute())
}

/// The ID a picker of start times gives `time`.
fn start_id(time: Time) -> String {
    time.strftime("%H:%M").to_string()
}

/// The times an event that starts at `start` can start at on its day, by
/// their `HH:MM`, with its own among them.
fn start_times(now: &Now, start: Timestamp) -> Vec<(String, String)> {
    let own = now.local(start).time();
    let mut times: Vec<Time> = (0..24 * 60 / STEP)
        .filter_map(|step| {
            let minutes = step * STEP;
            Time::new((minutes / 60) as i8, (minutes % 60) as i8, 0, 0).ok()
        })
        .collect();
    let own = own
        .with()
        .second(0)
        .subsec_nanosecond(0)
        .build()
        .unwrap_or(own);
    if !times.contains(&own) {
        times.push(own);
        times.sort();
    }
    times
        .into_iter()
        .map(|time| {
            let label = locale::time(time.hour(), time.minute());
            (start_id(time), label)
        })
        .collect()
}

/// The ends an event that starts at `start` can take: every 15 minutes
/// for a day, by the minutes after the start, with its own end among
/// them. An end on another day names its weekday.
fn end_times(now: &Now, start: Timestamp, end: Timestamp) -> Vec<(String, String)> {
    let lang = locale::lang();
    let first = now.local(start).date();
    let mut lengths: Vec<i64> = (1..=24 * 60 / STEP).map(|step| step * STEP).collect();
    let own = start.duration_until(end).as_mins();
    if own > 0 && !lengths.contains(&own) {
        lengths.push(own);
        lengths.sort_unstable();
    }
    lengths
        .into_iter()
        .map(|minutes| {
            let at = start + SignedDuration::from_mins(minutes);
            let local = now.local(at);
            let label = if local.date() == first {
                clock(now, at)
            } else {
                let day = lang.short_sunday_weekday_name(
                    usize::try_from(local.weekday().to_sunday_zero_offset()).unwrap_or(0),
                );
                format!("{day} {}", clock(now, at))
            };
            (format!("{minutes}"), label)
        })
        .collect()
}

/// The ID of the field `name` you type in for the event `owner` names, as
/// [`crate::State::owner`] gives it. It names the event, so your text goes
/// to the event you typed it in, whichever one shows by the time the text
/// arrives.
fn field(name: &str, owner: &str) -> String {
    format!("{name}:{owner}")
}

/// Draw the popover of the entry `entry` beside it: the editable details
/// of an event of yours, whose file holds `body`, with `own` as the
/// calendars to choose from, or what any other entry is.
pub(crate) fn render(
    view: &mut View,
    now: &Now,
    entry: &Entry,
    event: Option<EventParts<'_>>,
    notice: Option<&str>,
) {
    let popover = view.popover(View::ROOT, POPOVER, &entry.title, &entry.key);
    match event {
        Some(parts) => event_details(view, popover, now, entry, parts),
        None => entry_details(view, popover, now, entry),
    }
    if let Some(notice) = notice {
        view.text(popover, "details-notice", notice);
    }
}

fn event_details(
    view: &mut View,
    popover: u32,
    now: &Now,
    entry: &Entry,
    ((path, body), own, calendar, owner, rows): EventParts<'_>,
) {
    let lang = locale::lang();
    // A date of a series can have a title of its own.
    let titled = entry
        .date
        .map_or_else(|| owner.to_owned(), |date| format!("{owner}@{date}"));
    view.editable(
        popover,
        &field(TITLE, &titled),
        lang.pick("Title", "Titre", "Título"),
        &entry.title,
        EditableStyle::Title,
        // A new event is ready for its name.
        entry.key == DRAFT,
    );
    let span = Span::shown(entry);
    match span {
        Some(Span::AllDay { first, after }) => {
            view.date_picker(
                popover,
                DAY,
                lang.pick("Starts", "Début", "Inicio"),
                Some(&first.to_string()),
            );
            let last = add_days(after, -1);
            view.date_picker(
                popover,
                LAST,
                lang.pick("Ends", "Fin", "Fin"),
                Some(&last.to_string()),
            );
        }
        Some(Span::Timed { start, end }) => {
            let day = now.local(start).date().to_string();
            view.date_picker(popover, DAY, lang.pick("Date", "Date", "Fecha"), Some(&day));
            let starts = start_times(now, start);
            let starts: Vec<(&str, &str, Option<Color>)> = starts
                .iter()
                .map(|(id, label)| (id.as_str(), label.as_str(), None))
                .collect();
            view.picker(
                popover,
                START,
                lang.pick("Starts", "Début", "Inicio"),
                &starts,
                Some(&start_id(now.local(start).time())),
            );
            let ends = end_times(now, start, end);
            let ends: Vec<(&str, &str, Option<Color>)> = ends
                .iter()
                .map(|(id, label)| (id.as_str(), label.as_str(), None))
                .collect();
            let length = start.duration_until(end).as_mins().to_string();
            view.picker(
                popover,
                END,
                lang.pick("Ends", "Fin", "Fin"),
                &ends,
                Some(&length),
            );
        }
        None => {}
    }
    let all_day = matches!(span, Some(Span::AllDay { .. }));
    view.input(
        popover,
        ALL_DAY,
        lang.pick("All day", "Toute la journée", "Todo el día"),
        Value::Checkbox(all_day),
    );
    if let Some(repeating) = repeating(now, entry) {
        let schedule = view.add_panel(popover, "event-schedule", None);
        let raw_reminder = entry.properties.get("reminder").and_then(Json::as_str);
        let active_reminder = Reminder::resolve(raw_reminder, ReminderKind::Event, &repeating.date);
        reminder::picker(view, schedule, REMINDER, active_reminder, &repeating.date);

        let name = |name: &str| format!("{REPEAT}{name}");
        let picker_id = name(controls::PICKER);
        repeating.picker(view, schedule, &picker_id);
        if matches!(repeating.held, Held::Unreadable) {
            view.text(popover, "event-repeat-problem", controls::unreadable(lang));
        }
        if rows || repeating.wordless() {
            repeating.rows(view, popover, &name);
            ui_controls::attach_popover(&picker_id, &name("repeat-rows"));
        }
    }
    if !own.is_empty() {
        let options: Vec<(&str, &str, Option<Color>)> = own
            .iter()
            .map(|calendar| {
                (
                    calendar.id.as_str(),
                    calendar.name.as_str(),
                    Some(calendar.color),
                )
            })
            .collect();
        let chosen = calendar
            .filter(|id| own.iter().any(|calendar| calendar.id == *id))
            .unwrap_or(own[0].id.as_str());
        view.picker(
            popover,
            CALENDAR,
            lang.pick("Calendar", "Calendrier", "Calendario"),
            &options,
            Some(chosen),
        );
    }
    view.editable(
        popover,
        &field(NOTES, owner),
        lang.pick("Notes", "Notes", "Notas"),
        body,
        EditableStyle::Body,
        false,
    );
    if !path.is_empty() {
        let _ = plugin_sdk::navigation::links_from(&field(NOTES, owner), path);
    }
    view.button(
        popover,
        DELETE,
        lang.pick("Delete", "Supprimer", "Eliminar"),
    );
}

/// What the entry is, as its popover names it: a meeting, a task's due
/// date, or its type's name.
fn kind(entry: &Entry) -> String {
    let lang = locale::lang();
    match (entry.source_type.as_str(), entry.property.as_str()) {
        ("transcription", _) => lang.pick("Meeting", "Réunion", "Reunión").to_owned(),
        ("task", "due") => lang
            .pick("Task due", "Échéance de tâche", "Vencimiento de tarea")
            .to_owned(),
        (object_type, _) => {
            let mut letters = object_type.chars();
            letters.next().map_or_else(String::new, |first| {
                format!("{}{}", first.to_uppercase(), letters.as_str()).replace('-', " ")
            })
        }
    }
}

/// When the entry happens, in words: its day or days, and its times.
fn when(now: &Now, entry: &Entry) -> Option<String> {
    let lang = locale::lang();
    let to = lang.pick("to", "au", "al");
    let day = |day: Date| day_name(day, now.today);
    Some(match Span::shown(entry)? {
        Span::AllDay { first, after } if after == add_days(first, 1) => day(first),
        Span::AllDay { first, after } => {
            format!("{} {to} {}", day(first), day(add_days(after, -1)))
        }
        Span::Timed { start, .. } if entry.end.is_none() => {
            format!("{}, {}", day(now.local(start).date()), clock(now, start))
        }
        Span::Timed { start, end } => {
            let (first, last) = (now.local(start).date(), now.local(end).date());
            let range = lang.pick("to", "à", "a");
            if first == last {
                format!(
                    "{}, {} {range} {}",
                    day(first),
                    clock(now, start),
                    clock(now, end)
                )
            } else {
                format!(
                    "{}, {} {range} {}, {}",
                    day(first),
                    clock(now, start),
                    day(last),
                    clock(now, end)
                )
            }
        }
    })
}

fn status_label(status: &str, lang: Lang) -> Option<&'static str> {
    Some(match status {
        "todo" => lang.pick("To do", "À faire", "Por hacer"),
        "in-progress" => lang.pick("In progress", "En cours", "En curso"),
        "done" => lang.pick("Done", "Terminé", "Hecho"),
        "cancelled" => lang.pick("Cancelled", "Annulé", "Cancelado"),
        "active" => lang.pick("Active", "Actif", "Activo"),
        "archived" => lang.pick("Archived", "Archivé", "Archivado"),
        _ => return None,
    })
}

fn entry_details(view: &mut View, popover: u32, now: &Now, entry: &Entry) {
    let lang = locale::lang();
    view.section_heading(popover, "entry-title", &entry.title, None);
    view.text(popover, "entry-kind", &kind(entry));
    if let Some(when) = when(now, entry) {
        view.text(popover, "entry-when", &when);
    }
    let attendees: Vec<&str> = entry
        .properties
        .get("attendees")
        .and_then(Json::as_array)
        .map(|names| names.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    if !attendees.is_empty() {
        let with = match lang {
            Lang::En => format!("With {}", join(&attendees)),
            Lang::Fr => format!("Avec {}", join(&attendees)),
            Lang::Es => format!("Con {}", join(&attendees)),
        };
        view.text(popover, "entry-attendees", &with);
    }
    let status = entry
        .properties
        .get("status")
        .and_then(Json::as_str)
        .and_then(|status| status_label(status, lang));
    if let Some(status) = status {
        view.text(popover, "entry-status", status);
    }
    if entry.shared_id {
        // Open goes by stable ID, which names either file.
        view.text(
            popover,
            "entry-shared-id",
            lang.pick(
                "Another file has the same ID, so Open might show that file.",
                "Un autre fichier porte le même identifiant : Ouvrir pourrait afficher ce fichier.",
                "Otro archivo tiene el mismo ID, por lo que Abrir podría mostrar ese archivo.",
            ),
        );
    }
    view.button(popover, OPEN, lang.pick("Open", "Ouvrir", "Abrir"));
}

/// `names` as a sentence lists them: `Ada`, `Ada and Grace`, or `Ada,
/// Grace and Alan`.
fn join(names: &[&str]) -> String {
    let and = locale::lang().pick("and", "et", "y");
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
    }
}

/// A change you made in an event's popover.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    Title(String),
    Day(Date),
    Last(Option<Date>),
    Start(Time),
    /// The minutes the event lasts.
    Length(i64),
    AllDay(bool),
    Calendar(String),
    Notes(String),
    /// It repeats by this rule, or no more.
    Repeat(Option<Rule>),
    /// Its reminder trigger, or none.
    Reminder(Reminder),
}

impl Edit {
    /// The change the popover's control `node` sends with `value`.
    pub(crate) fn of(node: &str, value: Value) -> Option<Self> {
        match (node, value) {
            (TITLE, Value::Text(title)) => Some(Self::Title(title)),
            (DAY, Value::Date(Some(day))) => day.parse().ok().map(Self::Day),
            (LAST, Value::Date(day)) => Some(Self::Last(day.and_then(|day| day.parse().ok()))),
            (START, Value::Choice(Some(time))) => time.parse().ok().map(Self::Start),
            (END, Value::Choice(Some(minutes))) => minutes.parse().ok().map(Self::Length),
            (ALL_DAY, Value::Checkbox(all_day)) => Some(Self::AllDay(all_day)),
            (REMINDER, Value::Choice(Some(choice))) => {
                reminder::choose(&choice).map(Self::Reminder)
            }
            (CALENDAR, Value::Choice(Some(calendar))) => Some(Self::Calendar(calendar)),
            (NOTES, Value::Multiline(notes) | Value::Text(notes)) => Some(Self::Notes(notes)),
            _ => None,
        }
    }

    /// `span` as the change makes it, or none when it changes something
    /// else.
    pub(crate) fn moves(&self, span: Span, now: &Now) -> Option<Span> {
        match self {
            Self::Day(day) => Some(span.on_day(now, *day)),
            Self::Last(last) => Some(span.ending(*last)),
            Self::Start(time) => Some(span.starting_at(now, *time)),
            Self::Length(minutes) => Some(span.lasting(*minutes)),
            Self::AllDay(all_day) => Some(span.all_day(now, *all_day)),
            Self::Title(_)
            | Self::Calendar(_)
            | Self::Notes(_)
            | Self::Repeat(_)
            | Self::Reminder(_) => None,
        }
    }
}

/// Write `edit` to the file of the event `id`, which holds `properties`, and
/// return the event as its file has it then. A title or notes go in only
/// over the ones in `shown`, as the popover last drew them: another app may
/// have written others since.
pub(crate) fn apply(
    now: &Now,
    id: &str,
    properties: &Map<String, Json>,
    shown: Option<&Read>,
    edit: Edit,
) -> Result<Read, String> {
    let latest = objects::get(id).map_err(|error| problem(&error))?;
    if shown.is_some_and(|shown| match &edit {
        Edit::Title(_) => shown.title != latest.title,
        Edit::Notes(_) => shown.notes != latest.body,
        _ => false,
    }) {
        return Err(problem(&Error::RevisionConflict(id.to_owned())));
    }
    if let Edit::Repeat(_) = &edit {
        // A rule fits the date it was chosen for.
        let held: Map<String, Json> = serde_json::from_str(&latest.properties).unwrap_or_default();
        if held != *properties {
            return Err(problem(&Error::RevisionConflict(id.to_owned())));
        }
    }
    let moved = Span::of(properties).and_then(|span| edit.moves(span, now));
    let changes = match edit {
        Edit::Title(title) => {
            let title = names::file_name(&title);
            if title.is_empty() || title == latest.title {
                return Ok(latest.into());
            }
            return objects::move_to(id, &latest.revision, &names::renamed(&latest.path, &title))
                .map(Read::from)
                .map_err(|error| problem(&error));
        }
        Edit::Calendar(calendar) => Changes {
            body: None,
            properties: json!({ "calendar": calendar }).to_string(),
            remove: Vec::new(),
        },
        Edit::Notes(notes) => Changes {
            body: Some(notes),
            properties: "{}".to_owned(),
            remove: Vec::new(),
        },
        Edit::Repeat(Some(rule)) => Changes {
            body: None,
            properties: Json::Object(repeating_by(now, properties, &rule)).to_string(),
            remove: Vec::new(),
        },
        Edit::Repeat(None) => Changes {
            body: None,
            properties: "{}".to_owned(),
            remove: ["repeat", "repeat_except", "repeat_changes", "time_zone"]
                .map(str::to_owned)
                .to_vec(),
        },
        Edit::Reminder(chosen) => {
            let start = properties.get("start").and_then(Json::as_str);
            let zone = properties.get("time_zone").and_then(Json::as_str);
            let Some(when) = start.and_then(|s| When::parse(s, zone, &now.zone)) else {
                return Ok(latest.into());
            };
            match chosen.property_value(ReminderKind::Event, &when) {
                Some(value) => Changes {
                    body: None,
                    properties: json!({ "reminder": value }).to_string(),
                    remove: Vec::new(),
                },
                None => Changes {
                    body: None,
                    properties: "{}".to_owned(),
                    remove: vec!["reminder".to_owned()],
                },
            }
        }
        _ => {
            let Some(span) = moved else {
                return Ok(latest.into());
            };
            let (start, end) = span.written(now);
            let mut set = json!({ "start": start });
            if let Some(end) = &end {
                set["end"] = json!(end);
            }
            Changes {
                body: None,
                properties: set.to_string(),
                remove: if end.is_none() {
                    vec!["end".to_owned()]
                } else {
                    Vec::new()
                },
            }
        }
    };
    objects::update(id, &latest.revision, &changes)
        .map(Read::from)
        .map_err(|error| problem(&error))
}

/// Give the date `date` of the series `id` the title `typed`, and no other
/// date of it, over the title in `shown`, as the popover last drew it.
/// Returns the event as its file has it then, and the title when another
/// date could take it too: one the whole series has already is no news to
/// them. None when `id` has no such date, as once it stopped repeating.
pub(crate) fn rename_date(
    now: &Now,
    id: &str,
    date: Date,
    shown: Option<&Read>,
    typed: &str,
) -> Result<Option<(Read, Option<String>)>, String> {
    let latest = objects::get(id).map_err(|error| problem(&error))?;
    let revision = latest.revision.clone();
    let read = Read::from(latest);
    let series = Series::read(&read.properties, &now.zone);
    let Some(series) = series.filter(|series| series.occurrence(date).is_some()) else {
        return Ok(None);
    };
    let held = read.title_on(Some(date), now);
    if shown.is_some_and(|shown| shown.title_on(Some(date), now) != held) {
        return Err(problem(&Error::RevisionConflict(id.to_owned())));
    }
    let title = typed.trim();
    if title.is_empty() || title == held {
        return Ok(Some((read, None)));
    }
    let own = Some(title).filter(|title| *title != read.title);
    let Some(plan) = series.rename(&read.properties, date, Scope::One, own) else {
        return Ok(None);
    };
    let changes = Changes {
        body: None,
        properties: Json::Object(plan.set).to_string(),
        remove: plan.remove,
    };
    let written = objects::update(id, &revision, &changes).map_err(|error| problem(&error))?;
    Ok(Some((written.into(), own.map(str::to_owned))))
}

/// The properties under which calendar apps keep the rule of an event that
/// repeats. When Calendar can't follow it, a new time for the one it shows
/// could move or break the others.
const REPEATS: [&str; 6] = [
    "recurrence",
    "recurring",
    "repeat",
    "repeats",
    "rrule",
    "rdate",
];

/// Whether you can move `entry` on the grid: it's an event, one file holds
/// its ID, and it happens once or it's a date of a series.
pub(crate) fn movable(entry: &Entry) -> bool {
    entry.source_type == EVENT
        && entry.property == "start"
        && entry.key != DRAFT
        && !entry.shared_id
        && (entry.date.is_some() || !repeats(&entry.properties))
}

/// Whether an event that holds `properties` repeats. A rule left empty, or
/// `false`, repeats nothing.
fn repeats(properties: &Map<String, Json>) -> bool {
    properties.iter().any(|(key, value)| {
        REPEATS.iter().any(|name| key.eq_ignore_ascii_case(name))
            && !matches!(value, Json::Null | Json::Bool(false))
            && value.as_str() != Some("")
    })
}

/// The change to the file of an event that holds `properties` and moves to
/// `start` and `end`, as the grid says them, and its new span. A start that
/// stays keeps its bytes, and an event without an end gets one only when
/// it lasts longer or shorter than before. An end that isn't after the start
/// goes, or it would count again once the start is before it. None when the
/// grid's times don't read or change nothing.
fn moved(
    now: &Now,
    properties: &Map<String, Json>,
    start: &str,
    end: &str,
) -> Option<(Changes, Span)> {
    let old = Span::of(properties)?;
    let mut said = Map::new();
    said.insert("start".into(), json!(start));
    said.insert("end".into(), json!(end));
    let new = Span::of(&said)?;
    let (old_start, old_end) = old.written(now);
    let (new_start, new_end) = new.written(now);
    if new_start == old_start && new_end == old_end {
        return None;
    }
    let mut set = Map::new();
    let mut remove = Vec::new();
    if new_start != old_start {
        set.insert("start".into(), json!(new_start));
    }
    let has_end = properties.contains_key("end");
    let other_end = (has_end && new_end != old_end) || new.length() != old.length();
    match new_end {
        Some(end) if other_end => {
            set.insert("end".into(), json!(end));
        }
        None if has_end => remove.push("end".to_owned()),
        _ => {}
    }
    let changes = Changes {
        body: None,
        properties: Json::Object(set).to_string(),
        remove,
    };
    Some((changes, new))
}

/// Move the event of `entry`, as the grid last drew it, to `start` and
/// `end`, unless its file has other properties by now: another app may have
/// written them since. Returns the first and the last day it now covers.
pub(crate) fn move_to(
    now: &Now,
    entry: &Entry,
    start: &str,
    end: &str,
) -> Result<Option<(Date, Date)>, Error> {
    let id = &entry.source_id;
    let latest = objects::get(id)?;
    let held: Map<String, Json> = serde_json::from_str(&latest.properties).unwrap_or_default();
    if held != *entry.properties {
        return Err(Error::RevisionConflict(id.clone()));
    }
    let Some((changes, span)) = moved(now, &held, start, end) else {
        return Ok(None);
    };
    objects::update(id, &latest.revision, &changes)?;
    Ok(Some(span.days(now)))
}

/// An event as its file has it: its path, its title, its notes, which the
/// file's body holds, and its properties.
#[derive(Clone, Default)]
pub(crate) struct Read {
    pub(crate) path: String,
    pub(crate) title: String,
    pub(crate) notes: String,
    pub(crate) properties: Map<String, Json>,
}

impl Read {
    /// The title it shows on the date `date` of its series, or the file's
    /// own without one.
    pub(crate) fn title_on(&self, date: Option<Date>, now: &Now) -> String {
        let own = date.and_then(|date| {
            let series = Series::read(&self.properties, &now.zone)?;
            series.occurrence(date)?.title
        });
        own.filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| self.title.clone())
    }
}

impl From<Object> for Read {
    fn from(object: Object) -> Self {
        Self {
            path: object.path,
            title: object.title,
            notes: object.body,
            properties: serde_json::from_str(&object.properties).unwrap_or_default(),
        }
    }
}

/// The event `id`, or none when Noura can't read its file.
pub(crate) fn read(id: &str) -> Option<Read> {
    objects::get(id).ok().map(Read::from)
}

/// Move the event `id` to the trash, from where Undo brings it back.
pub(crate) fn delete(id: &str) -> Result<(), String> {
    navigation::trash_object(id).map_err(|error| problem(&error))
}

/// What a failed write says, in one sentence.
pub(crate) fn problem(error: &Error) -> String {
    let lang = locale::lang();
    match error {
        Error::RevisionConflict(_) => lang
            .pick(
                "The event changed in another app. Try again.",
                "L'événement a été modifié dans une autre application. Réessayez.",
                "El evento cambió en otra aplicación. Inténtalo de nuevo.",
            )
            .to_owned(),
        Error::AlreadyExists(_) => lang
            .pick(
                "Another file in its folder has that name.",
                "Un autre fichier du dossier porte déjà ce nom.",
                "Otro archivo de esa carpeta ya tiene ese nombre.",
            )
            .to_owned(),
        Error::NotFound(_) => lang
            .pick(
                "The event isn't in the workspace anymore.",
                "L'événement n'est plus dans l'espace de travail.",
                "El evento ya no está en el espacio.",
            )
            .to_owned(),
        Error::IdentityConflict(_) => lang
            .pick(
                "Another file has the event's ID. Remove the copy, then try again.",
                "Un autre fichier porte l'identifiant de l'événement. Supprimez le doublon puis réessayez.",
                "Otro archivo tiene el ID del evento. Elimina el duplicado e inténtalo de nuevo.",
            )
            .to_owned(),
        _ => lang
            .pick(
                "Noura couldn't save the event. Try again.",
                "Noura n'a pas pu enregistrer l'événement. Réessayez.",
                "Noura no pudo guardar el evento. Inténtalo de nuevo.",
            )
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;

    fn toronto() -> Now {
        Now {
            zone: TimeZone::get("America/Toronto").unwrap(),
            today: "2026-11-21".parse().unwrap(),
        }
    }

    fn span(start: &str, end: Option<&str>) -> Span {
        let mut properties = Map::new();
        properties.insert("start".into(), json!(start));
        if let Some(end) = end {
            properties.insert("end".into(), json!(end));
        }
        Span::of(&properties).unwrap()
    }

    fn written(span: Span) -> (String, Option<String>) {
        span.written(&toronto())
    }

    #[test]
    fn a_timed_event_moves_to_another_day_at_the_same_time_and_length() {
        let now = toronto();
        let moved = span(
            "2026-11-21T09:00:00-05:00",
            Some("2026-11-21T10:30:00-05:00"),
        )
        .on_day(&now, "2026-11-24".parse().unwrap());
        assert_eq!(
            written(moved),
            (
                "2026-11-24T09:00:00-05:00".into(),
                Some("2026-11-24T10:30:00-05:00".into())
            )
        );
    }

    #[test]
    fn a_new_start_time_keeps_the_length_and_a_length_sets_the_end() {
        let now = toronto();
        let start = span(
            "2026-11-21T09:00:00-05:00",
            Some("2026-11-21T10:00:00-05:00"),
        )
        .starting_at(&now, Time::constant(14, 15, 0, 0));
        assert_eq!(
            written(start),
            (
                "2026-11-21T14:15:00-05:00".into(),
                Some("2026-11-21T15:15:00-05:00".into())
            )
        );
        let longer = start.lasting(90);
        assert_eq!(
            written(longer).1.as_deref(),
            Some("2026-11-21T15:45:00-05:00")
        );
        assert_eq!(start.lasting(0), start);
    }

    #[test]
    fn all_day_covers_the_days_and_back_to_nine_to_ten() {
        let now = toronto();
        let overnight = span(
            "2026-11-21T22:00:00-05:00",
            Some("2026-11-23T00:00:00-05:00"),
        );
        let days = overnight.all_day(&now, true);
        // An end at midnight ends the day before.
        assert_eq!(
            written(days),
            ("2026-11-21".into(), Some("2026-11-23".into()))
        );
        let timed = days.all_day(&now, false);
        assert_eq!(
            written(timed),
            (
                "2026-11-21T09:00:00-05:00".into(),
                Some("2026-11-21T10:00:00-05:00".into())
            )
        );
    }

    #[test]
    fn an_all_day_event_takes_its_last_day_and_holds_no_end_for_one_day() {
        let retreat = span("2026-11-21", Some("2026-11-24"));
        assert_eq!(
            retreat,
            Span::AllDay {
                first: "2026-11-21".parse().unwrap(),
                after: "2026-11-24".parse().unwrap()
            }
        );
        let one = retreat.ending(None);
        assert_eq!(written(one), ("2026-11-21".into(), None));
        let before = retreat.ending(Some("2026-11-20".parse().unwrap()));
        assert_eq!(before, one);
        let moved = retreat.on_day(&toronto(), "2026-12-01".parse().unwrap());
        assert_eq!(
            written(moved),
            ("2026-12-01".into(), Some("2026-12-04".into()))
        );
    }

    #[test]
    fn an_end_not_after_the_start_takes_thirty_minutes() {
        let point = span(
            "2026-11-21T09:00:00-05:00",
            Some("2026-11-21T08:00:00-05:00"),
        );
        assert_eq!(
            written(point).1.as_deref(),
            Some("2026-11-21T09:30:00-05:00")
        );
    }

    /// What a move writes over a file that holds `properties`.
    fn writes(properties: Json, start: &str, end: &str) -> Option<(Json, Vec<String>)> {
        let Json::Object(properties) = properties else {
            unreachable!()
        };
        let (changes, _) = moved(&toronto(), &properties, start, end)?;
        let set = serde_json::from_str(&changes.properties).unwrap();
        Some((set, changes.remove))
    }

    #[test]
    fn a_move_writes_only_what_changed() {
        let event = json!({
            "start": "2026-11-21T14:00:00Z",
            "end": "2026-11-21T15:00:00Z",
        });
        // The same time, as this device writes it.
        assert_eq!(
            writes(
                event.clone(),
                "2026-11-21T09:00:00-05:00",
                "2026-11-21T10:00:00-05:00"
            ),
            None
        );
        // A new end leaves the start's bytes.
        assert_eq!(
            writes(
                event.clone(),
                "2026-11-21T09:00:00-05:00",
                "2026-11-21T10:15:00-05:00"
            ),
            Some((json!({ "end": "2026-11-21T10:15:00-05:00" }), vec![]))
        );
        assert_eq!(
            writes(
                event,
                "2026-11-22T09:00:00-05:00",
                "2026-11-22T10:00:00-05:00"
            ),
            Some((
                json!({
                    "start": "2026-11-22T09:00:00-05:00",
                    "end": "2026-11-22T10:00:00-05:00",
                }),
                vec![]
            ))
        );
        // One with no end keeps none until it lasts longer.
        let point = json!({ "start": "2026-11-21T09:00:00-05:00" });
        assert_eq!(
            writes(
                point.clone(),
                "2026-11-21T09:15:00-05:00",
                "2026-11-21T09:45:00-05:00"
            ),
            Some((json!({ "start": "2026-11-21T09:15:00-05:00" }), vec![]))
        );
        assert_eq!(
            writes(
                point,
                "2026-11-21T09:00:00-05:00",
                "2026-11-21T09:45:00-05:00"
            ),
            Some((json!({ "end": "2026-11-21T09:45:00-05:00" }), vec![]))
        );
        // A one-day event holds no end.
        let day = json!({ "start": "2026-11-21" });
        assert_eq!(
            writes(day, "2026-11-22", "2026-11-23"),
            Some((json!({ "start": "2026-11-22" }), vec![]))
        );
        let days = json!({ "start": "2026-11-21", "end": "2026-11-23" });
        assert_eq!(
            writes(days, "2026-11-21", "2026-11-22"),
            Some((json!({}), vec!["end".to_owned()]))
        );
    }

    #[test]
    fn an_end_that_isnt_after_the_start_never_counts_again() {
        for end in ["2026-10-21", "2026-10-19", "2026-10-21T12:00:00Z"] {
            let day = json!({ "start": "2026-10-21", "end": end });
            for (start, after) in [("2026-10-16", "2026-10-17"), ("2026-10-26", "2026-10-27")] {
                assert_eq!(
                    writes(day.clone(), start, after),
                    Some((json!({ "start": start }), vec!["end".to_owned()])),
                    "{end}"
                );
            }
            // It lasts a day longer.
            assert_eq!(
                writes(day.clone(), "2026-10-21", "2026-10-23"),
                Some((json!({ "end": "2026-10-23" }), vec![]))
            );
            assert_eq!(writes(day, "2026-10-21", "2026-10-22"), None);
        }
        for end in ["2026-11-21T09:00:00-05:00", "2026-11-21T07:00:00-05:00"] {
            let point = json!({ "start": "2026-11-21T09:00:00-05:00", "end": end });
            for (start, until) in [
                ("2026-11-21T06:00:00-05:00", "2026-11-21T06:30:00-05:00"),
                ("2026-11-21T10:00:00-05:00", "2026-11-21T10:30:00-05:00"),
            ] {
                assert_eq!(
                    writes(point.clone(), start, until),
                    Some((json!({ "start": start, "end": until }), vec![]))
                );
            }
            let until = "2026-11-21T09:45:00-05:00";
            assert_eq!(
                writes(point.clone(), "2026-11-21T09:00:00-05:00", until),
                Some((json!({ "end": until }), vec![]))
            );
            assert_eq!(
                writes(
                    point,
                    "2026-11-21T09:00:00-05:00",
                    "2026-11-21T09:30:00-05:00"
                ),
                None
            );
        }
    }

    #[test]
    fn an_event_moves_unless_it_repeats() {
        let entry = |source_type: &str, properties: Json| {
            let Json::Object(properties) = properties else {
                unreachable!()
            };
            Entry {
                key: "event_a:start".into(),
                source_id: "event_a".into(),
                shared_id: false,
                source_type: source_type.into(),
                title: "Rowing".into(),
                property: "start".into(),
                start: "2026-11-21".into(),
                end: None,
                properties: properties.into(),
                series: None,
                date: None,
            }
        };
        let plain = json!({ "calendar": "calendar_a", "start": "2026-11-21", "end": null });
        assert!(movable(&entry(EVENT, plain.clone())));
        assert!(!movable(&entry("task", plain.clone())));
        let shared = Entry {
            shared_id: true,
            ..entry(EVENT, plain)
        };
        assert!(!movable(&shared));
        for moves in [
            json!({ "start": "2026-11-21", "location": { "room": 4 }, "tags": ["work"] }),
            json!({ "start": "2026-11-21", "repeat": null, "recurring": false, "rrule": "" }),
        ] {
            assert!(movable(&entry(EVENT, moves)));
        }
        for stays in [
            json!({ "start": "2026-11-21", "repeat": "weekly" }),
            json!({ "start": "2026-11-21", "RRULE": "FREQ=WEEKLY" }),
            json!({ "start": "2026-11-21", "recurrence": ["RRULE:FREQ=DAILY"] }),
        ] {
            assert!(!movable(&entry(EVENT, stays)));
        }
    }

    #[test]
    fn times_step_by_fifteen_minutes_and_keep_the_events_own() {
        let now = toronto();
        let start: Timestamp = "2026-11-21T14:07:00-05:00".parse().unwrap();
        let starts = start_times(&now, start);
        assert_eq!(starts.len(), 97);
        assert!(starts.iter().any(|(id, _)| id == "14:07"));
        let ends = end_times(&now, start, start + SignedDuration::from_mins(50));
        assert_eq!(ends[0], ("15".into(), "2:22 PM".into()));
        assert!(ends.iter().any(|(id, _)| id == "50"));
        // An end past midnight names its day.
        assert!(
            ends.iter()
                .any(|(id, label)| id == "600" && label == "Sun 12:07 AM")
        );
    }

    #[test]
    fn changes_come_from_the_popovers_controls() {
        assert_eq!(
            Edit::of(START, Value::Choice(Some("08:45".into()))),
            Some(Edit::Start(Time::constant(8, 45, 0, 0)))
        );
        assert_eq!(
            Edit::of(END, Value::Choice(Some("90".into()))),
            Some(Edit::Length(90))
        );
        assert_eq!(Edit::of(LAST, Value::Date(None)), Some(Edit::Last(None)));
        assert_eq!(Edit::of(DAY, Value::Date(None)), None);
    }

    #[test]
    fn attendees_read_as_a_sentence() {
        assert_eq!(join(&["Ada"]), "Ada");
        assert_eq!(join(&["Ada", "Grace"]), "Ada and Grace");
        assert_eq!(join(&["Ada", "Grace", "Alan"]), "Ada, Grace and Alan");
    }
}
