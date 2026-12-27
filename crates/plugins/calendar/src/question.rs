//! The question a change to one date of a series asks: for this one, for
//! this one and the following, or for all. The change waits here until you
//! answer, and the grid draws the date where you put it meanwhile. Closing
//! the question puts it back.

use jiff::civil::Date;
use plugin_sdk::{
    Error, View,
    locale::{self, Lang},
    objects::{self, Changes, NewObject, Object},
};
use repeats::when::Span;
use serde_json::{Map, Value as Json};

use crate::{
    dates::Now,
    details,
    entries::Entry,
    names,
    series::{Fixed, Plan, Scope},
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
}

/// What a change to one date came to.
pub(crate) enum Asked {
    /// It waits for an answer.
    Waits(Asking),
    /// It could only be for this date, so its file has it.
    Written,
}

/// Where the grid put the date `entry`, from `start` to `end` as it says
/// them, or none when that's where it is. A date without an end gets one
/// only when it lasts longer or shorter than before.
pub(crate) fn placed(now: &Now, entry: &Entry, start: &str, end: &str) -> Option<Span> {
    let old = details::Span::between(&entry.start, entry.end.as_deref())?;
    let new = details::Span::between(start, Some(end))?;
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

/// Make `change` to the date `entry`, or ask which dates it's for. Fails
/// when its file has other properties by now: another app may have written
/// them since.
pub(crate) fn ask(entry: &Entry, change: Change) -> Result<Asked, Error> {
    let id = &entry.source_id;
    let latest = objects::get(id)?;
    if held(&latest) != *entry.properties {
        return Err(Error::RevisionConflict(id.clone()));
    }
    let asking = Asking::new(entry.clone(), latest.path, change);
    match asking.scopes[..] {
        [] => Err(Error::NotFound(id.clone())),
        [only] => asking.write(only).map(|()| Asked::Written),
        _ => Ok(Asked::Waits(asking)),
    }
}

impl Asking {
    fn new(entry: Entry, path: String, change: Change) -> Self {
        let mut asking = Self {
            entry,
            path,
            change,
            scopes: Vec::new(),
        };
        let first = match (&asking.entry.series, asking.entry.date) {
            (Some(series), Some(date)) => date <= series.first(),
            _ => false,
        };
        asking.scopes = ANSWERS
            .iter()
            .map(|(scope, _)| *scope)
            // From the first date on, that's all of them.
            .filter(|scope| !first || *scope != Scope::Following)
            .filter(|scope| asking.plan(*scope).is_ok())
            .collect();
        asking
    }

    /// What the change does to the files for `scope`.
    fn plan(&self, scope: Scope) -> Result<Plan, Fixed> {
        let series = self.entry.series.as_ref().ok_or(Fixed)?;
        let date = self.entry.date.ok_or(Fixed)?;
        match &self.change {
            Change::Time(to) => series.change_to(&self.entry.properties, date, scope, to, None),
        }
    }

    /// The date as the grid shows it while the question waits, when that
    /// isn't how its file has it. It stands for no series.
    pub(crate) fn shown(&self) -> Option<Entry> {
        match &self.change {
            Change::Time(to) => Some(Entry {
                start: to.start.text(),
                end: to.end.as_ref().map(|end| end.text()),
                series: None,
                ..self.entry.clone()
            }),
        }
    }

    /// Write the change for `scope`. The new file comes before the old one
    /// ends: if Noura stops in between, dates show twice and none are lost.
    /// Fails and leaves both alone when the file moved or has other
    /// properties than when it asked.
    pub(crate) fn write(&self, scope: Scope) -> Result<(), Error> {
        let id = &self.entry.source_id;
        let latest = objects::get(id)?;
        if latest.path != self.path || held(&latest) != *self.entry.properties {
            return Err(Error::RevisionConflict(id.clone()));
        }
        let plan = self
            .plan(scope)
            .map_err(|Fixed| Error::NotFound(id.clone()))?;
        let made = match plan.create {
            Some(properties) => Some(create_beside(&latest, &latest.title, properties)?),
            None => None,
        };
        let changes = Changes {
            body: None,
            properties: Json::Object(plan.set).to_string(),
            remove: plan.remove,
        };
        let written = objects::update(id, &latest.revision, &changes);
        if let (Err(_), Some(made)) = (&written, &made) {
            // The old series still has these dates.
            let _ = objects::delete(&made.id, &made.revision);
        }
        written.map(drop)
    }

    /// What the change does, in a word.
    fn heading(&self, lang: Lang) -> &'static str {
        match &self.change {
            Change::Time(to) if to.start.text() == self.entry.start => {
                lang.pick("Change", "Modifier", "Cambiar")
            }
            Change::Time(_) => lang.pick("Move", "Déplacer", "Mover"),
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

    fn moved(entry: &Entry, start: &str, end: &str) -> Asking {
        let to = placed(&toronto(), entry, start, end).unwrap();
        Asking::new(entry.clone(), "Events/Planning.md".into(), Change::Time(to))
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
        let now = toronto();
        let entry = planning(mondays("FREQ=WEEKLY;BYDAY=MO"), "2026-12-28");
        // The same time as the grid says it.
        assert_eq!(
            placed(&now, &entry, "2026-12-28T14:00:00Z", "2026-12-28T15:00:00Z"),
            None
        );
        let point = planning(
            json!({ "start": "2026-12-21T09:00:00-05:00", "repeat": "FREQ=DAILY" }),
            "2026-12-22",
        );
        let to = |end: &str| placed(&now, &point, "2026-12-22T10:00:00-05:00", end).unwrap();
        assert_eq!(to("2026-12-22T10:30:00-05:00").end, None);
        assert!(to("2026-12-22T10:45:00-05:00").end.is_some());
        let day = planning(
            json!({ "start": "2026-12-21", "repeat": "FREQ=DAILY" }),
            "2026-12-22",
        );
        let to = placed(&now, &day, "2026-12-23", "2026-12-24").unwrap();
        assert_eq!((to.start.text(), to.end), ("2026-12-23".to_owned(), None));
    }
}
