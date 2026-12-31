//! Which tasks each view and filter keeps, the order lists show them in,
//! when a task is overdue and how its due date reads. The rules come from
//! the legacy app's task list and date helpers.

use std::{borrow::Borrow, cmp::Ordering};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use plugin_sdk::{
    clock,
    locale::{self, Lang},
};

use crate::task::{Due, Task};

/// The day it is in this device's time zone, and that zone.
pub(crate) struct Now {
    pub(crate) instant: Timestamp,
    pub(crate) zone: TimeZone,
    pub(crate) today: Date,
}

impl Now {
    /// The device's clock, which the host gives: plugins have no other.
    pub(crate) fn read() -> Self {
        let reading = clock::now();
        let instant = reading.instant.parse().unwrap_or(Timestamp::UNIX_EPOCH);
        let zone = zone(&reading.time_zone);
        let today = instant.to_zoned(zone.clone()).date();
        Self {
            instant,
            zone,
            today,
        }
    }

    /// The first instant of tomorrow. A task due before it is due by the
    /// end of today.
    fn tomorrow(&self) -> Timestamp {
        self.today
            .tomorrow()
            .ok()
            .and_then(|tomorrow| tomorrow.to_zoned(self.zone.clone()).ok())
            .map_or(Timestamp::MAX, |start| start.timestamp())
    }
}

/// The time zone the host names: an IANA name, or an offset such as
/// `-04:00` for a zone without one. Anything else reads as UTC.
fn zone(name: &str) -> TimeZone {
    if let Some(sign) = name.chars().next().filter(|sign| matches!(sign, '+' | '-')) {
        let (hours, minutes) = name[1..].split_once(':').unwrap_or((&name[1..], "0"));
        let seconds =
            hours.parse::<i32>().unwrap_or(0) * 3600 + minutes.parse::<i32>().unwrap_or(0) * 60;
        let seconds = if sign == '-' { -seconds } else { seconds };
        return jiff::tz::Offset::from_seconds(seconds).map_or(TimeZone::UTC, TimeZone::fixed);
    }
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

/// A list of tasks the sidebar offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    Today,
    /// Due from today through the next six days, or overdue.
    Week,
    All,
    /// Done or cancelled.
    Completed,
    /// The tasks of the project with this stable ID.
    Project(String),
    /// The tasks in this direct subfolder under the tasks root folder.
    List(String),
}

/// The views the sidebar lists first, by node ID and name.
pub(crate) const VIEWS: [(Choice, &str, &str); 4] = [
    (Choice::Today, "view:today", "Today"),
    (Choice::Week, "view:week", "Next 7 days"),
    (Choice::All, "view:all", "All"),
    (Choice::Completed, "view:completed", "Completed"),
];

pub(crate) fn view_label(choice: &Choice, lang: Lang) -> Option<&'static str> {
    match choice {
        Choice::Today => Some(lang.pick("Today", "Aujourd'hui", "Hoy")),
        Choice::Week => Some(lang.pick("Next 7 days", "7 prochains jours", "Próximos 7 días")),
        Choice::All => Some(lang.pick("All", "Toutes", "Todas")),
        Choice::Completed => Some(lang.pick("Completed", "Terminées", "Completadas")),
        Choice::Project(_) | Choice::List(_) => None,
    }
}

/// Which project the project filter keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProjectFilter {
    Any,
    /// Tasks that name no project.
    Without,
    /// The tasks of the project with this stable ID.
    Is(String),
}

/// Whose tasks the assignee filter keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AssigneeFilter {
    Any,
    /// Tasks that name no one.
    Without,
    /// The tasks assigned to this name, ignoring case.
    Is(String),
}

/// Which list the list filter keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListFilter {
    Any,
    /// Tasks directly in the tasks root or outside any list subfolder.
    Without,
    /// Tasks inside this list subfolder.
    Is(String),
}

/// The filters that narrow the current view. They combine.
#[derive(Debug, Clone)]
pub(crate) struct Filters {
    pub(crate) status: Option<String>,
    pub(crate) project: ProjectFilter,
    pub(crate) assignee: AssigneeFilter,
    pub(crate) list: ListFilter,
    /// Tasks due on or before this day.
    pub(crate) due_by: Option<Date>,
}

impl Filters {
    pub(crate) const NONE: Self = Self {
        status: None,
        project: ProjectFilter::Any,
        assignee: AssigneeFilter::Any,
        list: ListFilter::Any,
        due_by: None,
    };

    /// Whether any filter narrows the view.
    pub(crate) fn active(&self) -> bool {
        self.status.is_some()
            || !matches!(self.project, ProjectFilter::Any)
            || !matches!(self.assignee, AssigneeFilter::Any)
            || !matches!(self.list, ListFilter::Any)
            || self.due_by.is_some()
    }

    /// Whether `task` passes every filter.
    pub(crate) fn keep(&self, task: &Task, now: &Now, root: &str) -> bool {
        let status = self
            .status
            .as_ref()
            .is_none_or(|status| task.status == *status);
        let project = match &self.project {
            ProjectFilter::Any => true,
            ProjectFilter::Without => task.project.is_none(),
            ProjectFilter::Is(id) => task.project.as_deref() == Some(id.as_str()),
        };
        let assignee = match &self.assignee {
            AssigneeFilter::Any => true,
            AssigneeFilter::Without => task.assignee.is_none(),
            AssigneeFilter::Is(name) => task
                .assignee
                .as_deref()
                .is_some_and(|assignee| assignee.to_lowercase() == name.to_lowercase()),
        };
        let task_list = crate::settings::list_of_path(&task.path, root);
        let list = match &self.list {
            ListFilter::Any => true,
            ListFilter::Without => task_list.is_none(),
            ListFilter::Is(name) => task_list == Some(name.as_str()),
        };
        let due = self
            .due_by
            .is_none_or(|by| task.due.is_some_and(|due| due.day(&now.zone) <= by));
        status && project && assignee && list && due
    }
}

/// Whether the view `choice` holds `task`.
pub(crate) fn holds(choice: &Choice, task: &Task, now: &Now, root: &str) -> bool {
    match choice {
        Choice::Today => !task.closed() && task.due.is_some_and(|due| due_by_today(due, now)),
        Choice::Week => !task.closed() && task.due.is_some_and(|due| within_week(due, now)),
        Choice::All => true,
        Choice::Completed => task.closed(),
        Choice::Project(id) => task.project.as_deref() == Some(id.as_str()),
        Choice::List(list) => {
            crate::settings::list_of_path(&task.path, root) == Some(list.as_str())
        }
    }
}

/// Whether `due` falls by the end of today, overdue included.
fn due_by_today(due: Due, now: &Now) -> bool {
    match due {
        Due::Day(day) => day <= now.today,
        Due::At(at) => at < now.tomorrow(),
    }
}

/// Whether `due` falls by the end of the sixth day after today, overdue
/// included.
fn within_week(due: Due, now: &Now) -> bool {
    now.today
        .checked_add(jiff::ToSpan::days(6))
        .is_ok_and(|last| due.day(&now.zone) <= last)
}

/// A group of a task list, in the order the list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Section {
    Overdue,
    Today,
    Upcoming,
    NoDate,
    Completed,
}

impl Section {
    pub(crate) const ALL: [Self; 5] = [
        Self::Overdue,
        Self::Today,
        Self::Upcoming,
        Self::NoDate,
        Self::Completed,
    ];

    /// What node IDs of the section say after `tasks-`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Overdue => "overdue",
            Self::Today => "today",
            Self::Upcoming => "upcoming",
            Self::NoDate => "no-date",
            Self::Completed => "completed",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        self.title_in(locale::lang())
    }

    pub(crate) fn title_in(self, lang: Lang) -> &'static str {
        match self {
            Self::Overdue => lang.pick("Overdue", "En retard", "Atrasadas"),
            Self::Today => lang.pick("Today", "Aujourd'hui", "Hoy"),
            Self::Upcoming => lang.pick("Upcoming", "À venir", "Próximas"),
            Self::NoDate => lang.pick("No date", "Sans date", "Sin fecha"),
            Self::Completed => lang.pick("Completed", "Terminées", "Completadas"),
        }
    }
}

/// The section a list shows `task` in: done and cancelled tasks last, the
/// rest by when they're due.
pub(crate) fn section(task: &Task, now: &Now) -> Section {
    match task.due {
        _ if task.closed() => Section::Completed,
        None => Section::NoDate,
        Some(_) if overdue(task, now) => Section::Overdue,
        Some(due) if due_by_today(due, now) => Section::Today,
        Some(_) => Section::Upcoming,
    }
}

/// A task still open whose due day falls before today.
pub(crate) fn overdue(task: &Task, now: &Now) -> bool {
    !task.closed() && task.due.is_some_and(|due| due.day(&now.zone) < now.today)
}

/// Put `tasks` in list order: open tasks first, then by due date with
/// dated tasks before undated ones, then by priority from urgent to low,
/// then by last update, oldest first. The path settles the rest.
pub(crate) fn order<T: Borrow<Task>>(tasks: &mut [T], now: &Now) {
    tasks.sort_by(|left, right| {
        let (left, right) = (left.borrow(), right.borrow());
        left.closed()
            .cmp(&right.closed())
            .then_with(|| by_due(left, right, &now.zone))
            .then_with(|| weight(&left.priority).cmp(&weight(&right.priority)))
            .then_with(|| by_update(left, right))
            .then_with(|| left.path.cmp(&right.path))
    });
}

/// Older last updates first, compared as instants, since another app may
/// write one with its own offset or with fractions of a second. A value
/// that isn't RFC 3339 sorts after those that are, by its text.
fn by_update(left: &Task, right: &Task) -> Ordering {
    let instant = |task: &Task| task.updated.parse::<Timestamp>().ok();
    match (instant(left), instant(right)) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.updated.cmp(&right.updated),
    }
}

fn by_due(left: &Task, right: &Task, zone: &TimeZone) -> Ordering {
    match (left.due, right.due) {
        (Some(left), Some(right)) => left.instant(zone).cmp(&right.instant(zone)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Urgent first, low last. A value outside the four sorts as medium.
fn weight(priority: &str) -> u8 {
    match priority {
        "urgent" => 0,
        "high" => 1,
        "low" => 3,
        _ => 2,
    }
}

/// How a due date reads: Today, Tomorrow or Yesterday, a weekday within
/// the week ahead, or a short date, with the year when it isn't this
/// year's. A due time adds its clock time, alone when it falls today.
pub(crate) fn due_label(due: Due, now: &Now) -> String {
    let day = due.day(&now.zone);
    let named = day_name(day, now.today);
    match due {
        Due::Day(_) => named,
        Due::At(at) => {
            let at = at.to_zoned(now.zone.clone());
            let time = locale::time(at.hour(), at.minute());
            if day == now.today {
                time
            } else {
                format!("{named} {time}")
            }
        }
    }
}

fn day_name(day: Date, today: Date) -> String {
    day_name_in(day, today, locale::lang())
}

pub(crate) fn day_name_in(day: Date, today: Date, lang: Lang) -> String {
    // Subtracting dates gives a span of whole days.
    let offset = (day - today).get_days();
    lang.format_relative_day(
        offset,
        usize::try_from(day.weekday().to_monday_zero_offset()).unwrap_or(0),
        day.year(),
        day.month(),
        day.day(),
        day.year() == today.year(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_names_localize_across_en_fr_es() {
        let today: Date = "2026-11-21".parse().unwrap();
        let tomorrow: Date = "2026-11-22".parse().unwrap();
        let yesterday: Date = "2026-11-20".parse().unwrap();
        let monday: Date = "2026-11-23".parse().unwrap();
        let later: Date = "2026-12-15".parse().unwrap();
        let next_year: Date = "2027-02-05".parse().unwrap();

        assert_eq!(day_name_in(today, today, Lang::En), "Today");
        assert_eq!(day_name_in(today, today, Lang::Fr), "Aujourd'hui");
        assert_eq!(day_name_in(today, today, Lang::Es), "Hoy");
        assert_eq!(day_name_in(tomorrow, today, Lang::Fr), "Demain");
        assert_eq!(day_name_in(yesterday, today, Lang::Es), "Ayer");
        assert_eq!(day_name_in(monday, today, Lang::Fr), "Lundi");
        assert_eq!(day_name_in(monday, today, Lang::Es), "Lunes");
        assert_eq!(day_name_in(later, today, Lang::En), "Dec 15");
        assert_eq!(day_name_in(later, today, Lang::Fr), "15 déc.");
        assert_eq!(day_name_in(later, today, Lang::Es), "15 dic");
        assert_eq!(day_name_in(next_year, today, Lang::En), "Feb 5, 2027");
        assert_eq!(day_name_in(next_year, today, Lang::Fr), "5 févr. 2027");
        assert_eq!(day_name_in(next_year, today, Lang::Es), "5 feb 2027");
    }
}
