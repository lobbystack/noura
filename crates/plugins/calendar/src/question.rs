//! The question a change to one date of a series asks: for this one, for
//! this one and the following, or for all. The change waits here until you
//! answer, and the grid draws the date where you put it meanwhile. Closing
//! the question puts it back.

use jiff::civil::Date;
use plugin_sdk::{
    Error, View,
    locale::{self, Lang},
    navigation,
    objects::{self, Changes, NewObject, Object},
};
use repeats::{Rule, when::Span};
use serde_json::{Map, Value as Json};

use crate::{
    dates::Now,
    details,
    entries::Entry,
    names,
    period::split,
    series::{Plan, Scope, Series},
    types::EVENT,
};

/// The question's node ID.
pub(crate) const POPOVER: &str = "question";

/// The answers, by the IDs of their buttons, in the order they show.
const ANSWERS: [(Scope, &str); 3] = [
    (Scope::One, "answer-one"),
    (Scope::Following, "answer-following"),
    (Scope::All, "answer-all"),
];

/// The answer the button `node` gives.
pub(crate) fn answer(node: &str) -> Option<Scope> {
    ANSWERS
        .iter()
        .find_map(|(scope, id)| (*id == node).then_some(*scope))
}

/// What you did to one date of a series.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    /// It happens at another time.
    Time(Span),
    /// It has the title you typed, which its file already holds for this
    /// date alone: what you type is never only here.
    Title(String),
    Delete,
    /// It repeats by another rule, or no more. That's never for one date.
    Repeat(Option<Rule>),
}

/// A change to one date of a series that waits for its answer.
#[derive(Debug, Clone)]
pub(crate) struct Asking {
    /// The date as its file has it.
    pub(crate) entry: Entry,
    /// Where the file was then.
    path: String,
    change: Change,
    /// The answers you can give.
    scopes: Vec<Scope>,
    /// You made the change in the date's details, which show again after
    /// your answer.
    pub(crate) in_details: bool,
}

/// What a change to one date came to.
pub(crate) enum Asked {
    /// It waits for an answer.
    Waits(Box<Asking>),
    /// It could only be for this date, so its file has it. Its details show
    /// next, unless it's gone.
    Written(Option<String>),
}

/// Where the date `entry` goes with the start and end `new`, or none when
/// that's where it is. A date without an end gets one only when it lasts
/// longer or shorter than before.
pub(crate) fn placed(now: &Now, entry: &Entry, new: details::Span) -> Option<Span> {
    let old = details::Span::shown(entry)?;
    if new == old {
        return None;
    }
    let (start, end) = new.written(now);
    let end = end.filter(|_| entry.end.is_some() || new.length() != old.length());
    Span::parse(&start, end.as_deref(), None, &now.zone)
}

/// The properties the file of `object` holds.
fn held(object: &Object) -> Map<String, Json> {
    serde_json::from_str(&object.properties).unwrap_or_default()
}

/// Make `change` to the date `entry`, or ask which dates it's for unless
/// `all` says it's for all of them. Fails
/// when its file has other properties by now: another app may have written
/// them since.
pub(crate) fn ask(
    now: &Now,
    entry: &Entry,
    change: Change,
    in_details: bool,
    all: bool,
) -> Result<Asked, Error> {
    let id = &entry.source_id;
    let latest = objects::get(id)?;
    if held(&latest) != *entry.properties {
        return Err(Error::RevisionConflict(id.clone()));
    }
    let asking = Asking::new(entry.clone(), latest.path, change, in_details);
    // Once you said all, each part of a rule you change next is for all too.
    if all && asking.scopes.contains(&Scope::All) {
        return asking.write(now, Scope::All).map(Asked::Written);
    }
    match asking.scopes[..] {
        // A rule that ends before it starts changes nothing.
        [] => Ok(Asked::Written(Some(asking.entry.key))),
        [only] => asking.write(now, only).map(Asked::Written),
        _ => Ok(Asked::Waits(Box::new(asking))),
    }
}

/// Ask which other dates get the title `title`, which the file of `entry`
/// just took for this one. None when it can only be this one.
pub(crate) fn ask_title(entry: Entry, path: String, title: String) -> Option<Asking> {
    let asking = Asking::new(entry, path, Change::Title(title), false);
    (asking.scopes.len() > 1).then_some(asking)
}

impl Asking {
    fn new(entry: Entry, path: String, change: Change, in_details: bool) -> Self {
        let mut asking = Self {
            entry,
            path,
            change,
            scopes: Vec::new(),
            in_details,
        };
        let first = match (&asking.entry.series, asking.entry.date) {
            (Some(series), Some(date)) => series.leads(date),
            _ => false,
        };
        // The last date left takes the file with it, as all of them do.
        let last = matches!(asking.change, Change::Delete)
            && asking.plan(Scope::One).is_some_and(|plan| plan.trash);
        asking.scopes = ANSWERS
            .iter()
            .map(|(scope, _)| *scope)
            .filter(|scope| match scope {
                Scope::One => !last,
                // From the first date on, that's all of them.
                Scope::Following => !first && !last,
                Scope::All => true,
            })
            .filter(|scope| asking.plan(*scope).is_some())
            .collect();
        asking
    }

    /// What the change does to the files for `scope`, or none when Noura
    /// can't make it.
    fn plan(&self, scope: Scope) -> Option<Plan> {
        let series = self.entry.series.as_ref()?;
        let date = self.entry.date?;
        let properties = &self.entry.properties;
        match &self.change {
            Change::Time(to) => series.change_to(properties, date, scope, to).ok(),
            Change::Delete => Some(series.delete(date, scope)),
            // The file has it already.
            Change::Title(_) if scope == Scope::One => Some(Plan::default()),
            // For more dates it names a file.
            Change::Title(title) if names::file_name(title).is_empty() => None,
            Change::Title(_) => series.rename(properties, date, scope, None),
            Change::Repeat(_) if scope == Scope::One => None,
            Change::Repeat(rule) => series.repeat_by(properties, date, scope, rule.as_ref()),
        }
    }

    /// The date as the grid shows it while the question waits, when that
    /// isn't how its file has it. It stands for no series.
    pub(crate) fn shown(&self) -> Option<Entry> {
        let Change::Time(to) = &self.change else {
            return None;
        };
        Some(Entry {
            start: to.start.text(),
            end: to.end.as_ref().map(|end| end.text()),
            series: None,
            ..self.entry.clone()
        })
    }

    /// Write the change for `scope`, and give the key of the date after it,
    /// if there is one. The new file comes before the old one ends: if Noura
    /// stops in between, dates show twice and none are lost. Fails and leaves
    /// both alone when the file moved or has other properties than when it
    /// asked.
    pub(crate) fn write(&self, now: &Now, scope: Scope) -> Result<Option<String>, Error> {
        let id = &self.entry.source_id;
        let key = &self.entry.key;
        if scope == Scope::One && matches!(self.change, Change::Title(_)) {
            return Ok(Some(key.clone()));
        }
        let mut latest = objects::get(id)?;
        if latest.path != self.path || held(&latest) != *self.entry.properties {
            return Err(Error::RevisionConflict(id.clone()));
        }
        let plan = self
            .plan(scope)
            .ok_or_else(|| Error::NotFound(id.clone()))?;
        if plan.trash {
            return navigation::trash_object(id).map(|()| None);
        }
        let title = match &self.change {
            Change::Title(title) => names::file_name(title),
            _ => latest.title.clone(),
        };
        let made = match plan.create {
            Some(properties) => Some(create_beside(&latest, &title, properties)?),
            None => {
                if title != latest.title {
                    let to = names::renamed(&latest.path, &title);
                    latest = objects::move_to(id, &latest.revision, &to)?;
                }
                None
            }
        };
        let changes = Changes {
            body: None,
            properties: Json::Object(plan.set).to_string(),
            remove: plan.remove,
        };
        let written = objects::update(id, &latest.revision, &changes);
        let written = match (written, &made) {
            (Err(error), made) => {
                if let Some(made) = made {
                    // The old series still has these dates.
                    let _ = objects::delete(&made.id, &made.revision);
                }
                return Err(error);
            }
            (Ok(written), _) => written,
        };
        let (base, _) = split(key);
        Ok(match (&self.change, made) {
            (Change::Delete, _) => None,
            (_, Some(made)) => Some(format!("{}:start", made.id)),
            (Change::Time(to), None) if scope == Scope::All => {
                // Moved to another day, its series names it after that one.
                let series = Series::read(&held(&written), &now.zone);
                let date = series.and_then(|series| series.starting(&to.start));
                Some(date.map_or_else(|| base.to_owned(), |date| format!("{base}@{date}")))
            }
            (Change::Repeat(_), None) => {
                // The new rule may not give this date.
                let series = Series::read(&held(&written), &now.zone);
                let date = series.zip(self.entry.date).and_then(|(series, date)| {
                    let same = series.occurrence(date).or_else(|| series.next(date));
                    same.map(|found| found.date)
                });
                Some(date.map_or_else(|| base.to_owned(), |date| format!("{base}@{date}")))
            }
            _ => Some(key.clone()),
        })
    }

    /// Whether it changes how the series repeats.
    pub(crate) fn repeats(&self) -> bool {
        matches!(self.change, Change::Repeat(_))
    }

    /// What the change does, in a word.
    fn heading(&self, lang: Lang) -> &'static str {
        match &self.change {
            Change::Time(to) if to.start.text() == self.entry.start => {
                lang.pick("Change", "Modifier", "Cambiar")
            }
            Change::Time(_) => lang.pick("Move", "Déplacer", "Mover"),
            Change::Title(_) => lang.pick("Rename", "Renommer", "Cambiar nombre"),
            Change::Delete => lang.pick("Delete", "Supprimer", "Eliminar"),
            Change::Repeat(_) => lang.pick("Repeat", "Répéter", "Repetir"),
        }
    }
}

/// Create the event `title` with `properties` and the notes of `from`, in
/// the first free place beside it.
fn create_beside(
    from: &Object,
    title: &str,
    properties: Map<String, Json>,
) -> Result<Object, Error> {
    let first = properties
        .get("start")
        .and_then(Json::as_str)
        .and_then(|start| start.get(..10)?.parse::<Date>().ok())
        .ok_or_else(|| Error::NotFound(from.id.clone()))?;
    let mut new = NewObject {
        object_type: EVENT.to_owned(),
        title: title.to_owned(),
        path: None,
        body: from.body.clone(),
        properties: Json::Object(properties).to_string(),
    };
    for path in names::beside(&from.path, title, first) {
        new.path = Some(path);
        match objects::create(&new) {
            Err(Error::AlreadyExists(_)) => {}
            created => return created,
        }
    }
    Err(Error::AlreadyExists(from.path.clone()))
}

/// Draw the question beside the date it's about.
pub(crate) fn render(view: &mut View, asking: &Asking) {
    let lang = locale::lang();
    let heading = asking.heading(lang);
    let popover = view.popover(View::ROOT, POPOVER, heading, &asking.entry.key);
    view.section_heading(popover, "question-title", heading, None);
    for (scope, id) in ANSWERS {
        if !asking.scopes.contains(&scope) {
            continue;
        }
        let label = match scope {
            Scope::One => lang.pick("This one", "Celui-ci", "Solo este"),
            Scope::Following => lang.pick(
                "This and the following",
                "Celui-ci et les suivants",
                "Este y los siguientes",
            ),
            Scope::All => lang.pick("All", "Tous", "Todos"),
        };
        view.button(popover, id, label);
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;
    use serde_json::json;

    use super::*;
    use crate::period::find;

    fn toronto() -> Now {
        Now {
            zone: TimeZone::get("America/Toronto").unwrap(),
            today: "2026-12-21".parse().unwrap(),
        }
    }

    /// The date `date` of Planning, whose file holds `properties`.
    fn planning(properties: Json, date: &str) -> Entry {
        let properties = properties.as_object().unwrap().clone();
        let entry = Entry::of_event("a", "Planning", properties, &toronto().zone);
        find(std::iter::once(&entry), &format!("a:start@{date}")).unwrap()
    }

    fn mondays(rule: &str) -> Json {
        json!({
            "start": "2026-12-21T09:00:00-05:00",
            "end": "2026-12-21T10:00:00-05:00",
            "time_zone": "America/Toronto",
            "repeat": rule,
        })
    }

    fn placed(entry: &Entry, start: &str, end: &str) -> Option<Span> {
        let new = details::Span::between(start, Some(end)).unwrap();
        super::placed(&toronto(), entry, new)
    }

    fn asks(entry: &Entry, change: Change) -> Asking {
        Asking::new(entry.clone(), "Events/Planning.md".into(), change, false)
    }

    fn moved(entry: &Entry, start: &str, end: &str) -> Asking {
        asks(entry, Change::Time(placed(entry, start, end).unwrap()))
    }

    #[test]
    fn a_question_offers_only_the_answers_that_differ_and_that_noura_can_write() {
        let (start, end) = ("2026-12-29T09:00:00-05:00", "2026-12-29T10:00:00-05:00");
        let weekly = mondays("FREQ=WEEKLY;BYDAY=MO");
        let later = moved(&planning(weekly.clone(), "2026-12-28"), start, end);
        assert_eq!(later.scopes, [Scope::One, Scope::Following, Scope::All]);
        let first = moved(&planning(weekly, "2026-12-21"), start, end);
        assert_eq!(first.scopes, [Scope::One, Scope::All]);
        // No simple rule gives the day after the last Monday or Tuesday.
        let fixed = mondays("FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1");
        let fixed = moved(
            &planning(fixed, "2026-12-29"),
            start,
            "2026-12-29T11:00:00-05:00",
        );
        assert_eq!(fixed.scopes, [Scope::One, Scope::Following, Scope::All]);
        let fixed = mondays("FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1");
        let fixed = moved(
            &planning(fixed, "2026-12-29"),
            "2026-12-30T09:00:00-05:00",
            "2026-12-30T10:00:00-05:00",
        );
        assert_eq!(fixed.scopes, [Scope::One]);
    }

    #[test]
    fn deleting_and_renaming_offer_what_differs_too() {
        let all = [Scope::One, Scope::Following, Scope::All];
        let weekly = mondays("FREQ=WEEKLY;BYDAY=MO");
        let title = |title: &str| Change::Title(title.to_owned());
        let later = planning(weekly.clone(), "2026-12-28");
        assert_eq!(asks(&later, Change::Delete).scopes, all);
        assert_eq!(asks(&later, title("Review")).scopes, all);
        // No file can have this name, so only this date does.
        assert_eq!(asks(&later, title("??")).scopes, [Scope::One]);
        let first = planning(weekly, "2026-12-21");
        assert_eq!(
            asks(&first, Change::Delete).scopes,
            [Scope::One, Scope::All]
        );
        let mut two = mondays("FREQ=WEEKLY;BYDAY=MO;COUNT=2");
        two["repeat_except"] = json!(["2026-12-21"]);
        let left = planning(two, "2026-12-28");
        assert_eq!(asks(&left, Change::Delete).scopes, [Scope::All]);
    }

    #[test]
    fn a_new_rule_is_never_for_one_date() {
        let weekly = mondays("FREQ=WEEKLY;BYDAY=MO");
        let daily = || Change::Repeat(Rule::parse("FREQ=DAILY"));
        let later = planning(weekly.clone(), "2026-12-28");
        let both = [Scope::Following, Scope::All];
        assert_eq!(asks(&later, daily()).scopes, both);
        assert_eq!(asks(&later, Change::Repeat(None)).scopes, both);
        // It ends before this date, so there are none from here on.
        let ended = Change::Repeat(Rule::parse("FREQ=WEEKLY;BYDAY=MO;UNTIL=20261222"));
        assert_eq!(asks(&later, ended).scopes, [Scope::All]);
        let first = planning(weekly, "2026-12-21");
        assert_eq!(asks(&first, daily()).scopes, [Scope::All]);
    }

    #[test]
    fn a_date_shows_where_you_put_it_under_its_own_key() {
        let entry = planning(mondays("FREQ=WEEKLY;BYDAY=MO"), "2026-12-28");
        let asking = moved(
            &entry,
            "2026-12-29T14:00:00-05:00",
            "2026-12-29T15:00:00-05:00",
        );
        let shown = asking.shown().unwrap();
        assert_eq!(shown.key, "a:start@2026-12-28");
        assert_eq!(shown.start, "2026-12-29T14:00:00-05:00");
        assert!(details::movable(&shown), "you can move it again");
        assert_eq!(asking.heading(Lang::En), "Move");
        let longer = moved(
            &entry,
            "2026-12-28T09:00:00-05:00",
            "2026-12-28T11:00:00-05:00",
        );
        assert_eq!(longer.heading(Lang::En), "Change");
    }

    #[test]
    fn a_date_put_back_asks_nothing_and_one_without_an_end_gets_none() {
        let entry = planning(mondays("FREQ=WEEKLY;BYDAY=MO"), "2026-12-28");
        // The same time as the grid says it.
        assert_eq!(
            placed(&entry, "2026-12-28T14:00:00Z", "2026-12-28T15:00:00Z"),
            None
        );
        let point = planning(
            json!({ "start": "2026-12-21T09:00:00-05:00", "repeat": "FREQ=DAILY" }),
            "2026-12-22",
        );
        let to = |end: &str| placed(&point, "2026-12-22T10:00:00-05:00", end).unwrap();
        assert_eq!(to("2026-12-22T10:30:00-05:00").end, None);
        assert!(to("2026-12-22T10:45:00-05:00").end.is_some());
        let day = planning(
            json!({ "start": "2026-12-21", "repeat": "FREQ=DAILY" }),
            "2026-12-22",
        );
        let to = placed(&day, "2026-12-23", "2026-12-24").unwrap();
        assert_eq!((to.start.text(), to.end), ("2026-12-23".to_owned(), None));
    }
}
