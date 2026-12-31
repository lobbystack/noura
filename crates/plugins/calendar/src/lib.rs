//! The Calendar plugin. It reads the workspace and places every object
//! with a due date, a date, or a start and end on month, week and day
//! views, whichever plugin owns the object's type, and the Inbox gains a
//! Next 7 days section.
//!
//! Each entry belongs to a calendar and draws in its color. Your
//! calendars are files of the `calendar` type, and your events files of
//! the `event` type that name their calendar by ID. Every other type with
//! dates gets a built-in calendar of its own, such as Tasks. The sidebar
//! lists them all with a checkbox that hides a calendar's entries in every
//! view, and the workspace's settings keep what you hid. Selecting an
//! entry opens a popover beside it: an event of yours edits in place
//! there, and any other entry shows what it is and when, with Open.
//! Calendar writes only files of its own types and its settings. On the
//! grid you can move an event of yours, and its end, by drag or with the
//! keyboard.
//!
//! The rules that pick and order a range's entries are the kernel's,
//! moved here from `workspace-format` in [`rules`].
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `calendar_plugin.wasm`.

mod calendars;
mod dates;
mod details;
mod entries;
mod names;
mod period;
mod question;
mod rules;
mod series;
mod sidebar;
mod types;

use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::Mutex,
};

use jiff::{Timestamp, ToSpan, civil::Date};
use plugin_sdk::{
    CalendarMode, Color, Command, EntryChange, Error, Event, Icon, InboxSection, Node, ObjectType,
    Page, Plugin, Reminder as HostReminder, Target, Value, View,
    buttons::Icon as ButtonIcon,
    config::{self, ConfigError, Scope as ConfigScope},
    locale::{self, Lang},
    navigation::{self, Placement},
    objects,
};
use repeats::{
    controls,
    reminder::{Kind as ReminderKind, Reminder as Trigger},
    when::When,
};
use serde_json::{Value as Json, json};

use calendars::{Key, Own, Settings, built_in, key_of};
use dates::{Now, add_days};
use details::{Draft, Edit};
use entries::{Entries, Entry};
use period::{Period, find, period};
use question::{Asked, Asking, Change};
use series::{Scope, Series};
use types::{CALENDAR, EVENT};

/// The Calendar page.
const PAGE: &str = "calendar";

/// The Inbox section's button that opens the Calendar page.
const OPEN_CALENDAR: &str = "open-calendar";

/// The Inbox section.
const SECTION: &str = "next-7-days";

/// How many entries the Inbox section lists.
const UPCOMING: usize = 5;

/// The most entries one grid draws. A view holds at most 10,000 nodes.
const MOST_SHOWN: usize = 5_000;

/// The period a grid shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Month,
    Week,
    Day,
}

impl Mode {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Month, "month", "Month"),
        (Self::Week, "week", "Week"),
        (Self::Day, "day", "Day"),
    ];

    fn id(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(mode, _, _)| *mode == self)
            .map_or("month", |(_, id, _)| id)
    }

    fn named(id: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, known, _)| *known == id)
            .map(|(mode, _, _)| *mode)
    }

    fn grid(self) -> CalendarMode {
        match self {
            Self::Month => CalendarMode::Month,
            Self::Week => CalendarMode::Week,
            Self::Day => CalendarMode::Day,
        }
    }

    /// The first day the grid shows around `focus`, and how many days: six
    /// weeks from the Sunday on or before the first of the month, Sunday
    /// to Saturday, or the day alone.
    fn days(self, focus: Date) -> (Date, i64) {
        let sunday_before =
            |day: Date| add_days(day, -i64::from(day.weekday().to_sunday_zero_offset()));
        match self {
            Self::Month => (sunday_before(focus.first_of_month()), 42),
            Self::Week => (sunday_before(focus), 7),
            Self::Day => (focus, 1),
        }
    }

    /// The day Previous or Next moves `focus` to: the first of the month
    /// before or after, or a week or a day away.
    fn step(self, focus: Date, forward: bool) -> Date {
        let sign = if forward { 1 } else { -1 };
        match self {
            Self::Month => focus
                .first_of_month()
                .checked_add((sign).months())
                .unwrap_or(focus),
            Self::Week => add_days(focus, 7 * sign),
            Self::Day => add_days(focus, sign),
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Month => lang.pick("Month", "Mois", "Mes"),
            Self::Week => lang.pick("Week", "Semaine", "Semana"),
            Self::Day => lang.pick("Day", "Jour", "Día"),
        }
    }

    /// The labels of Previous and Next.
    fn steps(self, lang: Lang) -> (&'static str, &'static str) {
        match self {
            Self::Month => (
                lang.pick("Previous month", "Mois précédent", "Mes anterior"),
                lang.pick("Next month", "Mois suivant", "Mes siguiente"),
            ),
            Self::Week => (
                lang.pick("Previous week", "Semaine précédente", "Semana anterior"),
                lang.pick("Next week", "Semaine suivante", "Semana siguiente"),
            ),
            Self::Day => (
                lang.pick("Previous day", "Jour précédent", "Día anterior"),
                lang.pick("Next day", "Jour suivant", "Día siguiente"),
            ),
        }
    }
}

/// What the page shows, between calls.
pub(crate) struct State {
    mode: Mode,
    /// The day the grid shows the period of, or none for today.
    focus: Option<Date>,
    /// The key of the entry whose popover shows.
    selected: Option<String>,
    /// The new event whose popover shows, until its first change.
    draft: Option<Draft>,
    /// The number of the last new event you started, which names its fields:
    /// a random one, so none comes back after a restart.
    drafts: u64,
    /// The last new event that got its file: its number and its stable ID.
    /// Its fields keep their names, so you can go on typing in them.
    made: Option<(u64, String)>,
    /// The event the popover showed last, by its stable ID, as its file had
    /// it.
    read: Option<(String, details::Read)>,
    /// Why the last change in the popover failed.
    problem: Option<String>,
    /// Why the last Open or New event failed.
    notice: Option<String>,
    /// The event that didn't take the text you typed in it last.
    unsaved: Option<Unsaved>,
    /// The calendar you selected in the sidebar, which new events go to.
    pub(crate) calendar: Option<String>,
    /// Whether the sidebar shows a name field for a new calendar.
    pub(crate) naming_calendar: bool,
    /// The calendar whose name field shows in its place.
    pub(crate) renaming: Option<String>,
    /// The calendar whose deletion waits for you to confirm it.
    deleting: Option<String>,
    /// Why the last change to a calendar failed.
    pub(crate) sidebar_notice: Option<String>,
    entries: Entries,
    /// The grid's entries you can move, as last drawn.
    movable: Vec<Entry>,
    /// The change to a date of a series that waits for you to say which
    /// dates it's for.
    asking: Option<Asking>,
    /// Whether the details show the rows that make a rule.
    repeat_rows: bool,
    /// The series, by its stable ID, whose new rule you said is for all its
    /// dates, while its details show. A rule takes a few controls to make,
    /// and each writes.
    repeat_all: Option<String>,
}

/// An event that didn't take the text you typed in it. The click that left
/// its field often closed its popover too, so the page says it, until you
/// open the event again or an event takes your text.
struct Unsaved {
    /// What the entries' keys start with: the event's stable ID, or
    /// `details::DRAFT` for a new event with no file.
    event: String,
    /// What the page says.
    notice: String,
    /// Why, which its popover says.
    why: String,
}

impl Unsaved {
    /// Whether the entry `key` is the event's.
    fn is(&self, key: &str) -> bool {
        key.strip_prefix(&self.event)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    mode: Mode::Month,
    focus: None,
    selected: None,
    draft: None,
    drafts: 0,
    made: None,
    read: None,
    problem: None,
    notice: None,
    unsaved: None,
    calendar: None,
    naming_calendar: false,
    renaming: None,
    deleting: None,
    sidebar_notice: None,
    entries: Entries::new(),
    movable: Vec::new(),
    asking: None,
    repeat_rows: false,
    repeat_all: None,
});

impl State {
    /// Show the popover of the entry `key`, or none. A new event you
    /// haven't changed goes away unless `key` is its own. So does a change
    /// that asks which dates it's for, unless `key` is the date it asks
    /// about: the question then stays in the popover's place.
    fn select(&mut self, key: Option<String>) {
        if let Some(asking) = &self.asking
            && key.as_ref() == Some(&asking.entry.key)
        {
            return;
        }
        self.asking = None;
        if key.as_deref() != Some(details::DRAFT) {
            self.draft = None;
        }
        // A date of one series leads to another of it.
        let object = |key: &String| period::split(key).0.to_owned();
        if key.as_ref().map(object) != self.selected.as_ref().map(object) {
            self.repeat_rows = false;
            self.repeat_all = None;
        }
        self.selected = key;
    }

    /// Show the details of the entry `key` after the change you made in the
    /// ones of `before`, as they were, whichever file holds it now.
    fn go_on(&mut self, before: String, key: Option<String>) {
        let rows = self.repeat_rows;
        self.selected = Some(before);
        self.select(key);
        self.repeat_rows = rows && self.selected.is_some();
    }

    /// The event `entry` as its file has it. While Noura can't read the file,
    /// as when a copy of it has its ID too, the event stays as it was: with
    /// other text in a field, what you typed there would be gone.
    fn read(&mut self, entry: &Entry) -> details::Read {
        let id = &entry.source_id;
        if let Some(read) = details::read(id) {
            self.read = Some((id.clone(), read));
        }
        self.read
            .as_ref()
            .filter(|(event, _)| event == id)
            .map_or_else(
                || details::Read {
                    title: entry.title.clone(),
                    ..details::Read::default()
                },
                |(_, read)| read.clone(),
            )
    }

    /// What the fields of the event `entry` call it: its stable ID, or its
    /// number when you made it here and no other since.
    fn owner(&self, entry: &Entry) -> String {
        match &self.made {
            _ if entry.key == details::DRAFT => draft_name(self.drafts),
            Some((number, id)) if *id == entry.source_id => draft_name(*number),
            _ => entry.source_id.clone(),
        }
    }

    /// The stable ID of the event the field name `owner` stands for, or
    /// none when it's a new event with no file.
    fn owned(&self, owner: &str) -> Option<String> {
        match &self.made {
            Some((number, id)) if draft_name(*number) == owner => Some(id.clone()),
            _ if owner.starts_with(DRAFT_NAME) => None,
            _ => Some(owner.to_owned()),
        }
    }
}

/// What the fields of a new event call it starts with, before its number: a
/// stable ID, so its fields are its own, from the first instant of 1970, so no
/// event has it.
const DRAFT_NAME: &str = "event_0000000000";

fn draft_name(number: u64) -> String {
    format!("{DRAFT_NAME}{number:016x}")
}

/// Write `text`, which you typed in the field `name` of the event `owner`
/// names. A new event gets its file with it, and one that closed before it
/// had a file takes nothing. A title goes to the date `owner` names in a
/// series, and then a question asks for which others it is.
fn write_text(name: &str, owner: &str, text: Value) {
    let Some(edit) = Edit::of(name, text) else {
        return;
    };
    let (owner, date) = period::split(owner);
    let (draft, id) = {
        let state = state();
        let open = draft_name(state.drafts) == owner;
        (state.draft.clone().filter(|_| open), state.owned(owner))
    };
    let event = if let Some(draft) = draft {
        create(draft, edit);
        details::DRAFT.to_owned()
    } else if let Some(id) = id {
        let shown = {
            let state = state();
            let read = state.read.as_ref().filter(|(event, _)| *event == id);
            read.map(|(_, read)| read.clone())
        };
        let none = serde_json::Map::new();
        let now = Now::read();
        let dated = match (&edit, date) {
            (Edit::Title(title), Some(date)) => {
                details::rename_date(&now, &id, date, shown.as_ref(), title).transpose()
            }
            _ => None,
        };
        let mut news = None;
        let written = match dated {
            Some(dated) => dated.map(|(read, title)| {
                news = title;
                read
            }),
            None => details::apply(&now, &id, &none, shown.as_ref(), edit),
        };
        if let (Some(title), Some(date), Ok(read)) = (news, date, &written) {
            ask_title(&format!("{id}:start@{date}"), &read.path, title);
        }
        let mut state = state();
        state.problem = match written {
            // What you type next goes over this.
            Ok(read) => {
                if shown.is_some() {
                    state.read = Some((id.clone(), read));
                }
                None
            }
            Err(problem) => Some(problem),
        };
        id
    } else {
        return;
    };
    let Some(why) = state().problem.clone() else {
        state().unsaved = None;
        return;
    };
    // A file that is gone, or a new event without one, has no name to say.
    let notice = objects::get(&event).map_or_else(
        |_| why.clone(),
        |event| {
            let title = event.title;
            match locale::lang() {
                Lang::En => format!("\u{201c}{title}\u{201d} wasn't saved."),
                Lang::Fr => format!("«\u{a0}{title}\u{a0}» n'a pas été enregistré."),
                Lang::Es => format!("«{title}» no se guardó."),
            }
        },
    );
    state().unsaved = Some(Unsaved { event, notice, why });
}

/// Ask which other dates get the title `title`, which the date `key` of the
/// file at `path` just took. The question takes the place of its details.
fn ask_title(key: &str, path: &str, title: String) {
    let mut state = state();
    let entry = all_entries(&mut state)
        .ok()
        .and_then(|entries| find(entries.iter(), key));
    let Some(mut asking) =
        entry.and_then(|entry| question::ask_title(entry, path.to_owned(), title))
    else {
        return;
    };
    asking.in_details = state.selected.as_deref() == Some(key);
    if state.selected.is_none() || asking.in_details {
        state.selected = None;
        state.asking = Some(asking);
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct Calendar;

impl Plugin for Calendar {
    fn object_types() -> Vec<ObjectType> {
        types::DECLARED
            .iter()
            .map(|(name, schema)| ObjectType {
                name: (*name).into(),
                schema: (*schema).into(),
            })
            .collect()
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: locale::lang()
                .pick("Calendar", "Calendrier", "Calendario")
                .into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        page()
    }

    fn sidebar(_page: String) -> Vec<Node> {
        sidebar_nodes()
    }

    fn handle_event(_page: String, event: Event) {
        handle(event);
    }

    fn changeable_entries(_page: String, _node: String) -> Vec<String> {
        let state = state();
        state
            .movable
            .iter()
            .map(|entry| entry.key.clone())
            .collect()
    }

    fn entry_changed(_page: String, change: EntryChange) -> Result<(), Error> {
        move_event(&change)
    }

    fn render_panel(object: String) -> Vec<Node> {
        let lang = locale::lang();
        let mut view = View::panel(
            "event-panel",
            Some(lang.pick("Event", "Événement", "Evento")),
        );
        if objects::get(&object)
            .ok()
            .is_some_and(|item| item.object_type == EVENT)
        {
            view.button(
                View::ROOT,
                "open-event",
                lang.pick("Open event", "Ouvrir l'événement", "Abrir evento"),
            );
        }
        view.into_nodes()
    }

    fn handle_panel_event(object: String, event: Event) {
        if matches!(event, Event::Pressed(ref node) if node == "open-event") {
            let now = Now::read();
            let mut target_date = None;
            let mut key = format!("{object}:start");
            if let Ok(item) = objects::get(&object)
                && let Ok(props) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(
                    &item.properties,
                )
            {
                for prop in ["start", "date", "due"] {
                    if let Some(raw) = props.get(prop).and_then(serde_json::Value::as_str)
                        && raw.len() >= 10
                        && let Ok(date) = raw[..10].parse::<Date>()
                    {
                        target_date = Some(date);
                        key = format!("{object}:{prop}");
                        // One that repeats opens at its next date.
                        let next = Series::read(&props, &now.zone)
                            .filter(|_| prop == "start")
                            .and_then(|series| series.next(now.today));
                        if let Some(next) = next {
                            target_date = Some(now.day(&next.span.start));
                            key = format!("{key}@{}", next.date);
                        }
                        break;
                    }
                }
            }
            let mut state = state();
            if let Some(date) = target_date {
                state.focus = Some(date);
            }
            state.select(Some(key));
            state.problem = None;
            state.notice = None;
            drop(state);
            let _ = navigation::open_page(PAGE);
        }
    }

    fn inbox_sections() -> Vec<InboxSection> {
        vec![InboxSection {
            id: SECTION.into(),
            title: locale::lang()
                .pick("Next 7 days", "7 prochains jours", "Próximos 7 días")
                .into(),
        }]
    }

    fn render_inbox_section(_section: String) -> Vec<Node> {
        next_seven_days()
    }

    fn handle_inbox_event(_section: String, event: Event) {
        match event {
            Event::Activated(Target { item, .. }) => open(&item),
            Event::Pressed(node)
                if node == OPEN_CALENDAR && navigation::open_page(PAGE).is_err() =>
            {
                state().notice = Some(
                    locale::lang()
                        .pick(
                            "Noura couldn't open the calendar.",
                            "Noura n'a pas pu ouvrir le calendrier.",
                            "Noura no pudo abrir el calendario.",
                        )
                        .to_owned(),
                );
            }
            _ => {}
        }
    }

    fn commands() -> Vec<Command> {
        vec![Command {
            id: "new-event".into(),
            title: locale::lang()
                .pick("New event", "Nouvel événement", "Nuevo evento")
                .into(),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        let lang = locale::lang();
        match id.as_str() {
            "new-event" => {
                new_event();
                navigation::open_page(PAGE).map_err(|_| {
                    lang.pick(
                        "Noura couldn't open the calendar.",
                        "Noura n'a pas pu ouvrir le calendrier.",
                        "Noura no pudo abrir el calendario.",
                    )
                    .to_owned()
                })?;
                Ok(String::new())
            }
            _ => Err(match lang {
                Lang::En => format!("Calendar has no command {id}."),
                Lang::Fr => format!("Calendrier n'a aucune commande {id}."),
                Lang::Es => format!("Calendario no tiene el comando {id}."),
            }),
        }
    }

    fn settings_page() -> Option<String> {
        Some(
            locale::lang()
                .pick("Calendar", "Calendrier", "Calendario")
                .to_owned(),
        )
    }

    fn render_settings() -> Vec<Node> {
        let lang = locale::lang();
        let mut view = View::panel(
            "calendar-settings",
            Some(lang.pick("Calendar", "Calendrier", "Calendario")),
        );
        view.input(
            View::ROOT,
            "reminders-enabled",
            lang.pick("Reminders", "Rappels", "Recordatorios"),
            Value::Checkbox(reminders_enabled()),
        );
        view.into_nodes()
    }

    fn handle_settings_event(event: Event) {
        if let Event::Changed(field) = event
            && field.node == "reminders-enabled"
            && let Value::Checkbox(on) = field.value
        {
            set_reminders_enabled(on);
        }
    }

    fn upcoming_reminders(from: String, to: String) -> Vec<HostReminder> {
        upcoming_event_reminders(&from, &to)
    }

    fn reminder_acted(id: String, object: String, action: Option<String>) {
        if action.is_none() {
            let mut state = state();
            if let Some((_, start)) = id.split_once('@')
                && let Ok(day) = start.get(..10).unwrap_or("").parse::<Date>()
            {
                state.focus = Some(day);
            }
            state.selected = Some(object);
            drop(state);
            let _ = navigation::open_page(PAGE);
        }
    }
}

/// Device-scoped Calendar reminders switch (defaults to on).
fn reminders_enabled() -> bool {
    let Ok(Some(raw)) = config::load(ConfigScope::Device) else {
        return true;
    };
    let Ok(value) = serde_json::from_str::<Json>(&raw) else {
        return true;
    };
    value
        .get("reminders")
        .and_then(Json::as_bool)
        .unwrap_or(true)
}

fn set_reminders_enabled(on: bool) {
    let mut map = config::load(ConfigScope::Device)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<serde_json::Map<String, Json>>(&raw).ok())
        .unwrap_or_default();
    map.insert("reminders".to_owned(), json!(on));
    let _ = config::save(ConfigScope::Device, &Json::Object(map).to_string());
}

fn upcoming_event_reminders(from: &str, to: &str) -> Vec<HostReminder> {
    if !reminders_enabled() {
        return Vec::new();
    }
    let (Ok(from), Ok(to)) = (from.parse::<Timestamp>(), to.parse::<Timestamp>()) else {
        return Vec::new();
    };
    let now = Now::read();
    let mut st = state();
    let Ok(all) = all_entries(&mut st) else {
        return Vec::new();
    };
    let first = add_days(from.to_zoned(now.zone.clone()).date(), -1);
    let last = add_days(to.to_zoned(now.zone.clone()).date(), 2);
    let days = (last - first).get_days().max(1);
    let events_only: Vec<(Entry, Color)> = all
        .into_iter()
        .filter(|entry| entry.source_type == EVENT)
        .map(|entry| (entry, Color::Blue))
        .collect();
    let expanded = period(events_only, &now, first, days, MOST_SHOWN);
    let mut out = Vec::new();
    for (entry, _) in expanded.entries {
        let text = |key: &str| entry.properties.get(key).and_then(Json::as_str);
        let Some(when) = When::parse(&entry.start, text("time_zone"), &now.zone) else {
            continue;
        };
        let trigger = Trigger::resolve(text("reminder"), ReminderKind::Event, &when);
        let Some(fire_at) = trigger.fire_at(&when, &now.zone) else {
            continue;
        };
        if fire_at < from || fire_at >= to {
            continue;
        }
        let body = match &when {
            When::At(at) => {
                let local = at.with_time_zone(now.zone.clone());
                locale::time(local.hour(), local.minute())
            }
            When::Day(_) => String::new(),
        };
        out.push(HostReminder {
            id: format!("{}@{}", entry.source_id, entry.start),
            at: fire_at.to_string(),
            title: entry.title,
            body,
            object: entry.source_id,
            actions: Vec::new(),
        });
    }
    out
}

/// Every dated entry in the workspace, or why it couldn't be read.
fn all_entries(state: &mut State) -> Result<Vec<Entry>, String> {
    state.entries.all(&Now::read().zone).map_err(|_| {
        locale::lang()
            .pick(
                "Noura couldn't read the workspace.",
                "Noura n'a pas pu lire l'espace.",
                "Noura no pudo leer el espacio.",
            )
            .to_owned()
    })
}

/// The calendars, what you hid, and the entries of the calendars you
/// show, each with its calendar's color.
struct Shown {
    own: Vec<Own>,
    entries: Vec<(Entry, Color)>,
}

/// The entries of `all` whose calendars you show, each with its
/// calendar's color.
fn visible(all: Vec<Entry>, own: &[Own], settings: &Settings) -> Vec<(Entry, Color)> {
    all.into_iter()
        .filter_map(|entry| {
            let key = key_of(&entry.source_type, &entry.properties, own);
            if settings.hides(&key) {
                return None;
            }
            let color = match &key {
                // A task you're done with steps back behind what's left.
                Key::Type(_) if entry.closed() => Color::Gray,
                Key::Own(id) => own
                    .iter()
                    .find(|calendar| calendar.id == *id)
                    .map_or(Color::Blue, |calendar| calendar.color),
                Key::Type(object_type) => built_in(object_type).1,
            };
            Some((entry, color))
        })
        .collect()
}

/// Every entry of the calendars you show, or why the workspace couldn't
/// be read.
fn shown(state: &mut State) -> Result<Shown, String> {
    let all = all_entries(state)?;
    let own = calendars::own(state.entries.of_type(CALENDAR));
    let settings = Settings::read();
    Ok(Shown {
        entries: visible(all, &own, &settings),
        own,
    })
}

/// Your calendars, read with the workspace's dated entries. None when
/// the workspace can't be read.
fn own_calendars(state: &mut State) -> Vec<Own> {
    if all_entries(state).is_err() {
        return Vec::new();
    }
    calendars::own(state.entries.of_type(CALENDAR))
}

/// The calendar new events go to: the one you selected, or your first.
fn default_calendar(state: &State, own: &[Own]) -> Option<String> {
    state
        .calendar
        .as_ref()
        .filter(|id| own.iter().any(|calendar| calendar.id == **id))
        .cloned()
        .or_else(|| own.first().map(|calendar| calendar.id.clone()))
}

/// What the `count` days from `first` hold of `all`, for a view that draws
/// the first `most`.
fn within(
    all: Vec<(Entry, Color)>,
    now: &Now,
    first: Date,
    count: i64,
    most: usize,
) -> Result<Period, String> {
    period(all, now, (first, count), most).map_err(|_| {
        locale::lang()
            .pick(
                "The period has no days.",
                "La période ne contient aucun jour.",
                "El período no tiene días.",
            )
            .to_owned()
    })
}

impl rules::CalendarItem for (Entry, Color) {
    fn start(&self) -> &str {
        self.0.start()
    }
    fn end(&self) -> Option<&str> {
        self.0.end()
    }
    fn all_day(&self) -> bool {
        self.0.all_day()
    }
    fn title(&self) -> &str {
        self.0.title()
    }
    fn source_id(&self) -> &str {
        self.0.source_id()
    }
    fn property(&self) -> &str {
        self.0.property()
    }
}

/// The Calendar page: Previous, Today and Next, the mode, the grid, and
/// the selected entry's popover.
fn page() -> Vec<Node> {
    let now = Now::read();
    let mut state = state();
    let focus = state.focus.unwrap_or(now.today);
    let mode = state.mode;
    let (first, count) = mode.days(focus);
    let mut all = shown(&mut state);
    let own = all.as_ref().map(|all| all.own.clone()).unwrap_or_default();
    // A new event shows even while its calendar is hidden.
    if let (Some(draft), Ok(all)) = (&state.draft, &mut all) {
        let color = own
            .iter()
            .find(|calendar| Some(&calendar.id) == draft.calendar.as_ref())
            .map_or(Color::Blue, |calendar| calendar.color);
        all.entries.push((draft.entry(&now), color));
    }
    let selected = match (&state.selected, &all) {
        (Some(key), Ok(all)) => {
            let found = find(all.entries.iter().map(|(entry, _)| entry), key);
            match &found {
                // An event that starts or stops repeating changes its key.
                Some(found) => state.selected = Some(found.key.clone()),
                // Its date or its object went away, or you hid its
                // calendar.
                None => {
                    state.select(None);
                    // What failed there says so on the page.
                    if let Some(problem) = state.problem.take() {
                        state.notice = Some(problem);
                    }
                }
            }
            found
        }
        _ => None,
    };
    let asked = state.asking.as_ref().zip(all.as_mut().ok());
    let asked = asked.and_then(|(asking, all)| {
        let key = &asking.entry.key;
        find(all.entries.iter().map(|(entry, _)| entry), key)?;
        let (base, _) = period::split(key);
        let (_, color) = all.entries.iter().find(|(entry, _)| entry.key == base)?;
        let color = *color;
        let shown = asking.shown();
        let moved = shown.is_some();
        all.entries.extend(shown.map(|shown| (shown, color)));
        Some((key.clone(), moved))
    });
    if asked.is_none() {
        // Its date or its event went away, or you hid its calendar.
        state.asking = None;
    }
    let shown = all.and_then(|all| within(all.entries, &now, first, count, MOST_SHOWN));

    let lang = locale::lang();
    let mut view = View::panel("root", None);
    // The title is the period the page shows, the month in bold and the
    // year after it, or the day: the tab and the rail already say
    // Calendar. Its buttons are the mode, Previous, Today and Next, then
    // New event at its end.
    let period = match mode {
        Mode::Month | Mode::Week => lang.month_heading(focus.month()),
        Mode::Day => match lang {
            Lang::En => format!("{} {},", lang.month_name(focus.month()), focus.day()),
            Lang::Fr | Lang::Es => lang.format_day_month(focus.day(), focus.month()),
        },
    };
    let year = focus.strftime("%Y").to_string();
    let heading = view.period_heading(View::ROOT, "title", &period, Some(&year));
    // New event comes first, so it stands out, as New task does; the
    // page header puts it at its far end.
    view.icon_button(
        heading,
        "new-event",
        lang.pick("New event", "Nouvel événement", "Nuevo evento"),
        ButtonIcon::Create,
    );
    let modes: Vec<(&str, &str)> = Mode::ALL
        .iter()
        .map(|(m, id, _)| (*id, m.label(lang)))
        .collect();
    view.choice_input(
        heading,
        "mode",
        lang.pick("View", "Vue", "Vista"),
        &modes,
        Some(mode.id()),
    );
    let (previous, next) = mode.steps(lang);
    view.icon_button(heading, "previous", previous, ButtonIcon::Previous);
    view.button(heading, "today", lang.pick("Today", "Aujourd'hui", "Hoy"));
    view.icon_button(heading, "next", next, ButtonIcon::Next);
    if let Some(notice) = &state.notice {
        view.text(View::ROOT, "notice", notice);
    }
    if let Some(unsaved) = &state.unsaved
        && !state.selected.as_ref().is_some_and(|key| unsaved.is(key))
    {
        view.text(View::ROOT, "unsaved", &unsaved.notice);
    }
    let Period { mut entries, count } = shown.unwrap_or_else(|problem| {
        view.text(View::ROOT, "problem", &problem);
        Period {
            entries: Vec::new(),
            count: 0,
        }
    });
    if let Some((key, true)) = &asked {
        // It shows only where you put it.
        entries.retain(|(entry, _)| entry.key != *key || entry.series.is_none());
    }
    if count > MOST_SHOWN {
        let msg = match lang {
            Lang::En => format!("Showing the first 5,000 of {count} entries."),
            Lang::Fr => format!("Affichage des 5 000 premières entrées sur {count}."),
            Lang::Es => format!("Mostrando las primeras 5.000 de {count} entradas."),
        };
        view.text(View::ROOT, "too-many", &msg);
    }
    let grid = view.calendar(
        View::ROOT,
        "calendar",
        lang.pick("Calendar", "Calendrier", "Calendario"),
        mode.grid(),
        &focus.to_string(),
    );
    let mut drawn = false;
    let mut asks = false;
    state.movable.clear();
    for (entry, color) in entries.iter().take(MOST_SHOWN) {
        if details::movable(entry) {
            state.movable.push(entry.clone());
        }
        if let Some((start, end)) = entry.span() {
            let node = view.entry(grid, &entry.key, &entry.title, &start, end.as_deref());
            view.color(node, *color);
            drawn |= selected
                .as_ref()
                .is_some_and(|selected| selected.key == entry.key);
            asks |= asked.as_ref().is_some_and(|(key, _)| *key == entry.key);
        }
    }
    if let Some(asking) = state.asking.as_ref().filter(|_| asks) {
        question::render(&mut view, asking);
        return view.into_nodes();
    }
    // The popover points at its entry, so it shows only while the grid
    // draws the entry.
    if let Some(entry) = selected.as_ref().filter(|_| drawn) {
        if entry.source_type == EVENT {
            let calendar = match key_of(&entry.source_type, &entry.properties, &own) {
                Key::Own(id) => Some(id),
                Key::Type(_) => None,
            };
            let mut entry = entry.clone();
            let mut read = details::Read::default();
            if entry.key != details::DRAFT {
                read = state.read(&entry);
                entry.title = read.title_on(entry.date, &now);
            }
            details::render(
                &mut view,
                &now,
                &entry,
                Some((
                    (&read.path, &read.notes),
                    &own,
                    calendar.as_deref(),
                    &state.owner(&entry),
                    state.repeat_rows,
                )),
                state.problem.as_deref(),
            );
        } else {
            details::render(&mut view, &now, entry, None, state.problem.as_deref());
        }
    }
    view.into_nodes()
}

/// The sidebar: your calendars, then the built-in ones of the types whose
/// objects have dates.
fn sidebar_nodes() -> Vec<Node> {
    let mut state = state();
    let all = all_entries(&mut state).unwrap_or_default();
    let own = calendars::own(state.entries.of_type(CALENDAR));
    let settings = Settings::read();
    let mut types: Vec<String> = all
        .iter()
        .filter_map(
            |entry| match key_of(&entry.source_type, &entry.properties, &own) {
                Key::Type(object_type) => Some(object_type),
                Key::Own(_) => None,
            },
        )
        .collect();
    types.sort();
    types.dedup();
    sidebar::render(&state, &own, &types, &settings)
}

fn handle(event: Event) {
    if let Event::Pressed(node) = &event
        && let Some(scope) = question::answer(node)
    {
        answer_question(scope);
        return;
    }
    match event {
        Event::Pressed(node) => match node.as_str() {
            "new-event" => new_event(),
            details::DELETE if state().draft.is_some() => state().select(None),
            details::DELETE => {
                if let Some(entry) = selected_entry() {
                    if entry.date.is_some() {
                        change_date(&entry, Change::Delete);
                        return;
                    }
                    let deleted = details::delete(&entry.source_id);
                    let mut state = state();
                    match deleted {
                        Ok(()) => {
                            state.select(None);
                            state.problem = None;
                        }
                        Err(problem) => state.problem = Some(problem),
                    }
                }
            }
            sidebar::NEW => {
                let mut state = state();
                state.naming_calendar = true;
                state.renaming = None;
                state.sidebar_notice = None;
            }
            sidebar::CONFIRM_DELETE => {
                let id = state().deleting.take();
                if let Some(id) = id {
                    delete_calendar(&id);
                }
            }
            sidebar::KEEP => state().deleting = None,
            "previous" | "next" => {
                let today = Now::read().today;
                let mut state = state();
                let focus = state.focus.unwrap_or(today);
                state.focus = Some(state.mode.step(focus, node == "next"));
                state.select(None);
            }
            "today" => {
                let mut state = state();
                state.focus = None;
                state.select(None);
            }
            details::OPEN => {
                let selected = state().selected.clone();
                if let Some(key) = selected {
                    open(&key);
                }
            }
            _ => {}
        },
        Event::Cancelled(node) if node == sidebar::ASK_DELETE => state().deleting = None,
        Event::Cancelled(node) if node == question::POPOVER => state().asking = None,
        Event::Cancelled(node) if node == details::POPOVER => {
            let mut state = state();
            if let Some(asking) = &mut state.asking {
                // The title you left asks now, and nothing comes after it.
                asking.in_details = false;
            } else {
                state.select(None);
            }
            state.problem = None;
        }
        Event::Changed(field) if field.node.starts_with("event-") => {
            if let Some((name, owner)) = field.node.split_once(':') {
                write_text(name, owner, field.value);
                return;
            }
            if let Some(control) = details::repeat_control(&field.node) {
                change_repeat(control, &field.value);
                return;
            }
            let Some(edit) = Edit::of(&field.node, field.value) else {
                return;
            };
            let draft = state().draft.clone();
            if let Some(draft) = draft {
                create(draft, edit);
                return;
            }
            let Some(entry) = selected_entry().filter(|entry| entry.source_type == EVENT) else {
                return;
            };
            let now = Now::read();
            if entry.date.is_some()
                && let Some(span) = details::Span::shown(&entry)
                && let Some(span) = edit.moves(span, &now)
            {
                match question::placed(&now, &entry, span) {
                    Some(to) => change_date(&entry, Change::Time(to)),
                    None => state().problem = None,
                }
                return;
            }
            let written = details::apply(&now, &entry.source_id, &entry.properties, None, edit);
            state().problem = written.err();
        }
        Event::Checked(check) if check.node == sidebar::LIST => {
            if let Some(key) = Key::of_node(&check.item) {
                let notice = Settings::set_hidden(&key, !check.checked)
                    .err()
                    .map(|error| {
                        let lang = locale::lang();
                        match error {
                            ConfigError::SettingsInvalid(_) => lang
                                .pick(
                                    "Noura couldn't save which calendars show. The settings file can't be read.",
                                    "Noura n'a pas pu enregistrer les calendriers affichés. Le fichier de réglages est illisible.",
                                    "Noura no pudo guardar qué calendarios se muestran. No se puede leer el archivo de ajustes.",
                                )
                                .to_owned(),
                            _ => lang
                                .pick(
                                    "Noura couldn't save which calendars show. Try again.",
                                    "Noura n'a pas pu enregistrer les calendriers affichés. Réessayez.",
                                    "Noura no pudo guardar qué calendarios se muestran. Inténtalo de nuevo.",
                                )
                                .to_owned(),
                        }
                    });
                state().sidebar_notice = notice;
            }
        }
        Event::Selected(Target { node, item }) if node == sidebar::LIST => {
            if let Some(Key::Own(id)) = Key::of_node(&item) {
                state().calendar = Some(id);
            }
        }
        Event::Activated(Target { node, .. }) if node == sidebar::LIST => {}
        Event::Named(naming) if naming.node == sidebar::NEW_NAME => {
            if !state().naming_calendar {
                return;
            }
            let own = own_calendars(&mut state());
            let created = calendars::create(&naming.name, &own);
            let mut state = state();
            state.naming_calendar = false;
            match created {
                Ok(id) => {
                    state.calendar = Some(id);
                    state.sidebar_notice = None;
                }
                Err(error) => state.sidebar_notice = Some(calendar_problem(&error)),
            }
        }
        Event::Cancelled(node) if node == sidebar::NEW_NAME => state().naming_calendar = false,
        Event::Named(naming) if naming.node.starts_with(sidebar::RENAME) => {
            let id = &naming.node[sidebar::RENAME.len()..];
            let renamed = calendars::rename(id, &naming.name);
            let mut state = state();
            match renamed {
                Ok(()) => {
                    if state.renaming.as_deref() == Some(id) {
                        state.renaming = None;
                    }
                    state.sidebar_notice = None;
                }
                Err(error) => state.sidebar_notice = Some(calendar_problem(&error)),
            }
        }
        Event::Cancelled(node) if node.starts_with(sidebar::RENAME) => {
            let mut state = state();
            state.renaming = None;
            state.sidebar_notice = None;
        }
        Event::Chosen(node) => choose(&node),
        Event::Changed(field) if field.node == "mode" => {
            if let Value::Choice(Some(id)) = field.value
                && let Some(mode) = Mode::named(&id)
            {
                let mut state = state();
                if state.mode != mode {
                    state.mode = mode;
                    state.select(None);
                }
            }
        }
        Event::Selected(Target { item, .. }) => {
            let mut state = state();
            state.problem = state
                .unsaved
                .take_if(|unsaved| unsaved.is(&item))
                .map(|unsaved| unsaved.why);
            state.select(Some(item));
            state.notice = None;
        }
        Event::Activated(Target { item, .. }) => {
            state().select(Some(item.clone()));
            open(&item);
        }
        _ => {}
    }
}

/// The entry whose popover shows, as the workspace holds it now. While a
/// title you left asks, that's still its date: a click on another control of
/// its details brings both.
fn selected_entry() -> Option<Entry> {
    let mut state = state();
    let asking = state.asking.as_ref().map(|asking| &asking.entry.key);
    let key = state.selected.as_ref().or(asking).cloned()?;
    find(all_entries(&mut state).ok()?.iter(), &key)
}

/// Move the event you dropped on the grid, or its end. A date of a series
/// first asks which dates the move is for.
fn move_event(change: &EntryChange) -> Result<(), Error> {
    let entry = {
        let state = state();
        // One that asks already is where its file has it.
        let asks = state.asking.as_ref().map(|asking| &asking.entry);
        asks.into_iter()
            .chain(&state.movable)
            .find(|entry| entry.key == change.entry)
            .cloned()
            .ok_or_else(|| Error::NotFound(change.entry.clone()))?
    };
    let now = Now::read();
    let covered = if entry.date.is_some() {
        move_date(&now, &entry, change)?
    } else {
        details::move_to(&now, &entry, &change.start, &change.end)?
    };
    let mut state = state();
    state.problem = None;
    if let Some(days) = covered {
        follow(&mut state, &now, days);
    }
    Ok(())
}

/// Show the period an entry that covers the days from `first` to `last`
/// went to when it left the one that shows, as one the keyboard moves can.
fn follow(state: &mut State, now: &Now, (first, last): (Date, Date)) {
    let (shows, count) = state.mode.days(state.focus.unwrap_or(now.today));
    if last < shows || first >= add_days(shows, count) {
        state.focus = Some(first);
    }
}

/// Put the date `entry` of a series where you dropped it, and ask which
/// dates that's for. One you put back where it was asks nothing. Returns
/// the first and the last day it covers there.
fn move_date(
    now: &Now,
    entry: &Entry,
    change: &EntryChange,
) -> Result<Option<(Date, Date)>, Error> {
    state().asking = None;
    let Some(span) = details::Span::between(&change.start, Some(&change.end)) else {
        return Ok(None);
    };
    let Some(to) = question::placed(now, entry, span) else {
        return Ok(None);
    };
    let asked = question::ask(now, entry, Change::Time(to), false, false)?;
    let mut state = state();
    state.select(None);
    if let Asked::Waits(asking) = asked {
        state.asking = Some(asking);
    }
    Ok(Some(span.days(now)))
}

/// Make `change` to the date `entry`, as its details say, or ask which
/// dates it's for in their place.
fn change_date(entry: &Entry, change: Change) {
    let all = matches!(change, Change::Repeat(_))
        && state().repeat_all.as_ref() == Some(&entry.source_id);
    let asked = question::ask(&Now::read(), entry, change, true, all);
    let mut state = state();
    state.asking = None;
    state.problem = None;
    match asked {
        Ok(Asked::Waits(asking)) => {
            state.selected = None;
            state.asking = Some(asking);
        }
        Ok(Asked::Written(next)) => state.go_on(entry.key.clone(), next),
        Err(error) => {
            state.select(Some(entry.key.clone()));
            state.problem = Some(details::problem(&error));
        }
    }
}

/// Have the event whose details show repeat as their control `name` says
/// with `value`. Custom only shows the rows of one that repeats already.
fn change_repeat(name: &str, value: &Value) {
    let now = Now::read();
    let draft = state().draft.clone();
    let entry = match &draft {
        Some(draft) => Some(draft.entry(&now)),
        None => selected_entry().filter(|entry| entry.source_type == EVENT),
    };
    let Some(entry) = entry else {
        return;
    };
    let Some(repeating) = details::repeating(&now, &entry) else {
        return;
    };
    let repeat = match value {
        Value::Choice(Some(choice)) if name == controls::PICKER => {
            state().repeat_rows = choice == controls::CUSTOM;
            repeating.choose(choice)
        }
        _ => repeating.change(name, value),
    };
    let rule = match repeat {
        Some(controls::Repeat::By(rule, _)) => Some(rule),
        Some(controls::Repeat::Never) => None,
        None => return,
    };
    if let Some(draft) = draft {
        create(draft, Edit::Repeat(rule));
    } else if entry.date.is_some() {
        change_date(&entry, Change::Repeat(rule));
    } else {
        let edit = Edit::Repeat(rule);
        let written = details::apply(&now, &entry.source_id, &entry.properties, None, edit);
        state().problem = written.err();
    }
}

/// Make the change that waits for the dates `scope` says. When it can't
/// be, the date's popover says why.
fn answer_question(scope: Scope) {
    let Some(asking) = state().asking.take() else {
        return;
    };
    let written = asking.write(&Now::read(), scope);
    let mut state = state();
    state.problem = None;
    match written {
        Ok(next) if asking.in_details => {
            state.go_on(asking.entry.key.clone(), next);
            if asking.repeats() && scope == Scope::All {
                state.repeat_all = Some(asking.entry.source_id);
            }
        }
        Ok(_) => {}
        Err(error) => {
            state.select(Some(asking.entry.key));
            state.problem = Some(details::problem(&error));
        }
    }
}

/// Show a new event on the day the grid shows, in the calendar you
/// selected or your first, with its popover open. Its first change makes
/// its file.
fn new_event() {
    let today = Now::read().today;
    let mut state = state();
    let own = own_calendars(&mut state);
    let draft = Draft {
        day: state.focus.unwrap_or(today),
        calendar: default_calendar(&state, &own),
    };
    state.draft = Some(draft);
    state.drafts = RandomState::new().build_hasher().finish();
    state.selected = Some(details::DRAFT.to_owned());
    state
        .unsaved
        .take_if(|unsaved| unsaved.event == details::DRAFT);
    state.problem = None;
    state.notice = None;
}

/// Create the event `draft` as `edit`, its first change, makes it, and
/// keep its popover open. A failed create keeps the draft and says why.
fn create(draft: Draft, edit: Edit) {
    let own = own_calendars(&mut state());
    let created = draft.create(&Now::read(), edit, &own);
    let mut state = state();
    match created {
        Ok(Some(id)) => {
            state.made = Some((state.drafts, id.clone()));
            state.go_on(details::DRAFT.to_owned(), Some(format!("{id}:start")));
            state.problem = None;
        }
        Ok(None) => state.problem = None,
        Err(problem) => state.problem = Some(problem),
    }
}

/// Answer a choice in a calendar's menu: rename it, recolor it, or delete
/// it, after asking when it holds events.
fn choose(node: &str) {
    if let Some(id) = node.strip_prefix(sidebar::RENAME_ITEM) {
        let mut state = state();
        state.renaming = Some(id.to_owned());
        state.naming_calendar = false;
        state.sidebar_notice = None;
    } else if let Some(rest) = node.strip_prefix(sidebar::COLOR_ITEM) {
        let Some((color, id)) = rest.split_once(':') else {
            return;
        };
        let Some(color) = calendars::color_named(color) else {
            return;
        };
        let notice = calendars::recolor(id, color)
            .err()
            .map(|error| calendar_problem(&error));
        state().sidebar_notice = notice;
    } else if let Some(id) = node.strip_prefix(sidebar::DELETE_ITEM) {
        match calendars::events_of(id) {
            Ok(events) if events.is_empty() => delete_calendar(id),
            Ok(_) => state().deleting = Some(id.to_owned()),
            Err(error) => state().sidebar_notice = Some(calendar_problem(&error)),
        }
    }
}

/// Move the calendar `id` and its events to the trash.
fn delete_calendar(id: &str) {
    let deleted = calendars::delete(id);
    let mut state = state();
    match deleted {
        Ok(()) => {
            if state.calendar.as_deref() == Some(id) {
                state.calendar = None;
            }
            state.sidebar_notice = None;
        }
        Err(error) => state.sidebar_notice = Some(calendar_problem(&error)),
    }
}

/// What a failed change to a calendar says, in one sentence.
fn calendar_problem(error: &plugin_sdk::Error) -> String {
    let lang = locale::lang();
    match error {
        plugin_sdk::Error::AlreadyExists(_) => lang
            .pick(
                "Another calendar has that name.",
                "Un autre calendrier porte déjà ce nom.",
                "Otro calendario ya tiene ese nombre.",
            )
            .to_owned(),
        plugin_sdk::Error::RevisionConflict(_) => lang
            .pick(
                "The calendar changed in another app. Try again.",
                "Le calendrier a été modifié dans une autre application. Réessayez.",
                "El calendario cambió en otra aplicación. Inténtalo de nuevo.",
            )
            .to_owned(),
        _ => lang
            .pick(
                "Noura couldn't change the calendar. Try again.",
                "Noura n'a pas pu modifier le calendrier. Réessayez.",
                "Noura no pudo cambiar el calendario. Inténtalo de nuevo.",
            )
            .to_owned(),
    }
}

/// Open the object of the entry `key` in a tab of its own, so the page
/// stays where it is.
fn open(key: &str) {
    let source = all_entries(&mut state())
        .ok()
        .and_then(|entries| find(entries.iter(), key))
        .map(|entry| entry.source_id);
    let Some(id) = source else {
        return;
    };
    let notice = navigation::open_object(&id, Placement::NewTab)
        .err()
        .map(|_| {
            locale::lang()
                .pick(
                    "Noura couldn't open it.",
                    "Noura n'a pas pu l'ouvrir.",
                    "Noura no pudo abrirlo.",
                )
                .to_owned()
        });
    state().notice = notice;
}

/// The Inbox's Next 7 days: up to five entries from the start of today
/// through seven days ahead, each with when it starts. They list in the
/// order they start on this device, so west of UTC an entry this evening
/// lists before tomorrow's all-day entries, which the rules order by
/// midnight in UTC.
fn next_seven_days() -> Vec<Node> {
    let lang = locale::lang();
    let title = lang.pick("Next 7 days", "7 prochains jours", "Próximos 7 días");
    let now = Now::read();
    let entries = shown(&mut state())
        .and_then(|all| within(all.entries, &now, now.today, 7, MOST_SHOWN))
        .map(|Period { mut entries, .. }| {
            // A stable sort keeps the rules' order between equal starts.
            entries.sort_by_key(|(entry, _)| now.instant(&entry.start));
            entries
        });
    let mut view = View::panel(SECTION, None);
    let heading = view.section_heading(View::ROOT, "upcoming-heading", title, Some(Icon::Calendar));
    view.button(
        heading,
        OPEN_CALENDAR,
        lang.pick("Calendar", "Calendrier", "Calendario"),
    );
    let card = view.add_panel(View::ROOT, "upcoming-card", None);
    match entries {
        Ok(entries) if entries.is_empty() => {
            view.text(
                card,
                "nothing",
                lang.pick(
                    "Nothing scheduled this week.",
                    "Rien de prévu cette semaine.",
                    "Nada programado esta semana.",
                ),
            );
        }
        Ok(entries) => {
            let list = view.list(card, "upcoming", title);
            for (entry, color) in entries.iter().take(UPCOMING) {
                let item = view.item(
                    list,
                    &entry.key,
                    &entry.title,
                    Some(&now.label(&entry.start)),
                );
                view.color(item, *color);
            }
        }
        Err(problem) => {
            view.text(View::ROOT, "problem", &problem);
        }
    }
    view.into_nodes()
}

plugin_sdk::export!(Calendar);
