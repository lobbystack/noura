//! The controls that show and change how a task or an event repeats, in its
//! details: a picker with the usual rules for its date, and the rows that
//! make another one. A rule Noura has no control for keeps the parts it
//! can't show.

use jiff::{
    ToSpan as _,
    civil::{Date, Weekday},
};
use plugin_sdk::{
    Color, NodeKind, Value, View,
    locale::{self, Lang},
};

use crate::{
    End, Every, Rule,
    plain::{self, On, Plain, WEEKDAYS},
    when::When,
    words,
};

/// The picker of a rule, among the names of the controls.
pub const PICKER: &str = "repeat";

/// What the names of the controls in the rows start with.
pub const ROW: &str = "repeat-";

/// The option that opens the rows.
pub const CUSTOM: &str = "custom";

const NEVER: &str = "never";

/// The option for a rule that isn't one of the usual ones.
const CURRENT: &str = "current";

/// What the name of a weekday's box starts with, before its code.
const DAY: &str = "repeat-day-";

/// How many times a rule that ends after some gives at first.
const TIMES: u32 = 10;

const WORKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

/// What a file says about repeating.
#[derive(Debug, Clone)]
pub enum Held {
    Never,
    /// The file holds a rule Noura can't follow.
    Unreadable,
    Every(Rule),
}

/// What a control makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repeat {
    Never,
    /// By a rule, counted from the day it's done when that's `true`.
    By(Rule, bool),
}

/// How something repeats, for the controls that show and change it.
#[derive(Debug, Clone)]
pub struct Controls {
    /// The date it shows, which the usual rules fit.
    pub date: When,
    pub held: Held,
    /// Whether the next date counts from the day this one is done. None for
    /// what can't be done, as an event.
    pub from_done: Option<bool>,
}

/// What the details say under a rule Noura can't follow.
pub fn unreadable(lang: Lang) -> &'static str {
    lang.pick(
        "The repeat rule can't be read. Pick a new one.",
        "La règle de répétition est illisible. Choisissez-en une autre.",
        "No se puede leer la repetición. Elige otra.",
    )
}

impl Controls {
    /// It repeats by a rule that reads only "Custom", so its rows say what
    /// they can about it.
    pub fn wordless(&self) -> bool {
        matches!(&self.held, Held::Every(rule) if Plain::of(rule).is_none())
    }

    /// The usual rules for the date `day`.
    fn usual(day: Date) -> [(&'static str, Plain); 6] {
        let one = |every| Plain::on_day(every, 1, day);
        let on = |every, on| Plain {
            every,
            interval: 1,
            on,
        };
        [
            ("day", one(Every::Day)),
            ("weekdays", on(Every::Week, On::Weekdays(WORKDAYS.to_vec()))),
            ("week", one(Every::Week)),
            ("month", one(Every::Month)),
            (
                "month-nth",
                on(Every::Month, On::Nth(Plain::nth(day), day.weekday())),
            ),
            ("year", one(Every::Year)),
        ]
    }

    /// The usual rule it repeats by, if it's one.
    fn chosen(&self) -> Option<&'static str> {
        let Held::Every(rule) = &self.held else {
            return None;
        };
        if self.from_done == Some(true) || rule.end != End::Never {
            return None;
        }
        let plain = self.plain(rule)?;
        Self::usual(self.date.day())
            .into_iter()
            .find_map(|(id, usual)| (usual == plain).then_some(id))
    }

    /// The rule in the terms the rows show, with the day it leaves to the
    /// date named.
    fn plain(&self, rule: &Rule) -> Option<Plain> {
        let plain = Plain::of(rule)?;
        Some(match plain.on {
            On::Start => Plain::on_day(plain.every, plain.interval, self.date.day()),
            _ => plain,
        })
    }

    /// The picker of a rule, with the node ID `id`.
    pub fn picker(&self, view: &mut View, pane: u32, id: &str) {
        let lang = locale::lang();
        let (options, chosen) = self.options(lang);
        let options: Vec<(&str, &str, Option<Color>)> = options
            .iter()
            .map(|(id, label)| (*id, label.as_str(), None))
            .collect();
        let label = lang.pick("Repeat", "Répéter", "Repetir");
        view.picker(pane, id, label, &options, chosen);
    }

    /// The picker's options, each with its label, and the chosen one.
    fn options(&self, lang: Lang) -> (Vec<(&'static str, String)>, Option<&'static str>) {
        let mut options = Vec::new();
        if !matches!(self.held, Held::Never) {
            let never = lang.pick("Never", "Jamais", "Nunca");
            options.push((NEVER, never.to_owned()));
        }
        for (id, usual) in Self::usual(self.date.day()) {
            if let Some(rule) = usual.rule(End::Never) {
                options.push((id, words::rule(&rule, &self.date, false, lang)));
            }
        }
        let mut chosen = self.chosen();
        if let Held::Every(rule) = &self.held
            && chosen.is_none()
        {
            if self.wordless() {
                chosen = Some(CUSTOM);
            } else {
                let from_done = self.from_done == Some(true);
                options.push((CURRENT, words::rule(rule, &self.date, from_done, lang)));
                chosen = Some(CURRENT);
            }
        }
        options.push((CUSTOM, words::custom(lang).to_owned()));
        (options, chosen)
    }

    /// Repeat as the picker's option `choice` says. Custom starts from every
    /// week when it doesn't repeat yet, and changes nothing otherwise.
    pub fn choose(&self, choice: &str) -> Option<Repeat> {
        let usual = match choice {
            NEVER => return Some(Repeat::Never),
            CUSTOM if matches!(self.held, Held::Every(_)) => return None,
            CUSTOM => "week",
            choice => choice,
        };
        let (_, plain) = Self::usual(self.date.day())
            .into_iter()
            .find(|(id, _)| *id == usual)?;
        Some(Repeat::By(plain.rule(End::Never)?, false))
    }

    /// The rows that make a rule: how often, on which days, and when it
    /// ends.
    /// `name` gives each control its node ID.
    pub fn rows(&self, view: &mut View, pane: u32, name: &dyn Fn(&str) -> String) {
        let Held::Every(rule) = &self.held else {
            return;
        };
        let lang = locale::lang();
        let plain = self.plain(rule);
        let from_done = self.from_done == Some(true);
        // Apart from the other controls.
        let label = lang.pick("Repeat", "Répéter", "Repetir");
        let pane = view.add(
            pane,
            &name("repeat-rows"),
            NodeKind::Panel(Some(label.to_owned())),
        );
        let mut row = Row { view, pane, name };

        let mut intervals: Vec<u16> = (1..=30).collect();
        if rule.interval > 30 {
            intervals.push(rule.interval);
        }
        row.picker(
            "repeat-interval",
            lang.pick("Interval", "Intervalle", "Intervalo"),
            intervals
                .into_iter()
                .map(|n| (n.to_string(), every(n, rule.every, lang)))
                .collect(),
            &rule.interval.to_string(),
        );
        row.picker(
            "repeat-unit",
            lang.pick("Unit", "Unité", "Unidad"),
            UNITS
                .iter()
                .map(|(id, every)| ((*id).to_owned(), unit(*every, rule.interval, lang)))
                .collect(),
            UNITS
                .iter()
                .find_map(|(id, every)| (*every == rule.every).then_some(*id))
                .unwrap_or_default(),
        );
        let day = self.date.day();
        if let Some(Plain {
            every: Every::Month,
            on,
            ..
        }) = &plain
            && !from_done
        {
            let (nth, weekday) = match on {
                On::Nth(nth, weekday) => (*nth, *weekday),
                _ => (Plain::nth(day), day.weekday()),
            };
            let date = match on {
                On::MonthDay(date) => *date,
                _ => day.day(),
            };
            row.picker(
                "repeat-on",
                lang.pick("Day", "Jour", "Día"),
                vec![
                    ("date".to_owned(), words::on_date(date, lang)),
                    ("nth".to_owned(), words::on_nth(nth, weekday, lang)),
                ],
                if matches!(on, On::Nth(..)) {
                    "nth"
                } else {
                    "date"
                },
            );
        }
        if self.from_done.is_some() {
            row.picker(
                "repeat-from",
                lang.pick("Counts from", "À compter de", "Contar desde"),
                vec![
                    (
                        "due".to_owned(),
                        lang.pick(
                            "after due date",
                            "après l'échéance",
                            "después de la fecha límite",
                        )
                        .to_owned(),
                    ),
                    (
                        "completion".to_owned(),
                        lang.pick(
                            "after completion",
                            "après l'avoir terminée",
                            "después de completarla",
                        )
                        .to_owned(),
                    ),
                ],
                if from_done { "completion" } else { "due" },
            );
        }
        if let Some(Plain {
            on: On::Weekdays(days),
            ..
        }) = &plain
            && !from_done
        {
            for (weekday, code) in WEEKDAYS {
                let day = usize::try_from(weekday.to_monday_zero_offset()).unwrap_or(0);
                row.view.input(
                    pane,
                    &(row.name)(&format!("{DAY}{code}")),
                    &lang.weekday_heading(day),
                    Value::Checkbox(days.contains(&weekday)),
                );
            }
        }
        self.end_row(&mut row, rule, lang);
    }

    fn end_row(&self, row: &mut Row<'_>, rule: &Rule, lang: Lang) {
        let last = rule.last_day(&self.date);
        let ends = match rule.end {
            End::Never => NEVER,
            End::Count(_) => "times",
            End::Day(_) | End::At(_) => "date",
        };
        row.picker(
            "repeat-ends",
            lang.pick("Ends", "Fin", "Fin"),
            vec![
                (
                    NEVER.to_owned(),
                    lang.pick("Never ends", "Sans fin", "Sin fin").to_owned(),
                ),
                (
                    "date".to_owned(),
                    lang.pick("Ends on", "Se termine le", "Termina el")
                        .to_owned(),
                ),
                (
                    "times".to_owned(),
                    lang.pick("Ends after", "Se termine après", "Termina después de")
                        .to_owned(),
                ),
            ],
            ends,
        );
        if let Some(last) = last {
            row.view.date_picker(
                row.pane,
                &(row.name)("repeat-until"),
                lang.pick("End date", "Date de fin", "Fecha final"),
                Some(&last.to_string()),
            );
        }
        if let End::Count(count) = rule.end {
            let mut counts: Vec<u32> = (1..=50).collect();
            if count > 50 {
                counts.push(count);
            }
            row.picker(
                "repeat-times",
                lang.pick("Times", "Nombre de fois", "Veces"),
                counts
                    .into_iter()
                    .map(|count| (count.to_string(), words::times(count, lang)))
                    .collect(),
                &count.to_string(),
            );
        }
    }

    /// Repeat as the control `name` of the rows says with `value`. Gives
    /// nothing when the rule stays as it is.
    pub fn change(&self, name: &str, value: &Value) -> Option<Repeat> {
        let Held::Every(rule) = &self.held else {
            return None;
        };
        let date = &self.date;
        let before = self.from_done == Some(true);
        let mut from_done = before;
        let choice = match value {
            Value::Choice(Some(choice)) => choice.as_str(),
            _ => "",
        };
        let new = match name {
            "repeat-interval" => {
                let interval: u16 = choice.parse().ok()?;
                Rule::parse(&rule.with_part("INTERVAL", interval.to_string()).text())?
            }
            "repeat-unit" => {
                let every = UNITS
                    .iter()
                    .find_map(|(id, every)| (*id == choice).then_some(*every))?;
                let mut plain = Plain::on_day(every, rule.interval, date.day());
                if from_done {
                    plain.on = On::Start;
                }
                plain.rule(rule.end)?
            }
            "repeat-on" => {
                let mut plain = self.plain(rule)?;
                plain.on = match choice {
                    "nth" => On::Nth(Plain::nth(date.day()), date.day().weekday()),
                    "date" => On::MonthDay(date.day().day()),
                    _ => return None,
                };
                plain.rule(rule.end)?
            }
            "repeat-from" => {
                from_done = choice == "completion";
                match Plain::of(rule) {
                    // Counted from the day it's done, no day is set.
                    Some(plain) if from_done => Plain {
                        on: On::Start,
                        ..plain
                    }
                    .rule(rule.end)?,
                    Some(plain) => {
                        Plain::on_day(plain.every, plain.interval, date.day()).rule(rule.end)?
                    }
                    None => rule.clone(),
                }
            }
            "repeat-ends" => match choice {
                "date" => {
                    let day = date.day().checked_add(1.month()).ok()?;
                    rule.ending(date.ends_on(day))
                }
                "times" => rule.ending(End::Count(TIMES)),
                _ => rule.ending(End::Never),
            },
            "repeat-until" => match value {
                Value::Date(Some(day)) => rule.ending(date.ends_on(day.parse().ok()?)),
                Value::Date(None) => rule.ending(End::Never),
                _ => return None,
            },
            "repeat-times" => rule.ending(End::Count(choice.parse().ok().filter(|n| *n > 0)?)),
            name => {
                let code = name.strip_prefix(DAY)?;
                let Value::Checkbox(on) = value else {
                    return None;
                };
                let On::Weekdays(mut days) = self.plain(rule)?.on else {
                    return None;
                };
                let (day, _) = WEEKDAYS.iter().find(|(_, known)| *known == code)?;
                days.retain(|held| held != day);
                if *on {
                    days.push(*day);
                }
                // A week needs a day.
                if days.is_empty() {
                    return None;
                }
                let codes: Vec<&str> = WEEKDAYS
                    .iter()
                    .filter(|(day, _)| days.contains(day))
                    .map(|(day, _)| plain::code(*day))
                    .collect();
                Rule::parse(&rule.with_part("BYDAY", codes.join(",")).text())?
            }
        };
        if new == *rule && from_done == before {
            return None;
        }
        Some(Repeat::By(new, from_done))
    }
}

const UNITS: [(&str, Every); 4] = [
    ("day", Every::Day),
    ("week", Every::Week),
    ("month", Every::Month),
    ("year", Every::Year),
];

/// Where the rows' controls go.
struct Row<'a> {
    view: &'a mut View,
    pane: u32,
    name: &'a dyn Fn(&str) -> String,
}

impl Row<'_> {
    fn picker(&mut self, name: &str, label: &str, options: Vec<(String, String)>, chosen: &str) {
        let options: Vec<(&str, &str, Option<Color>)> = options
            .iter()
            .map(|(id, label)| (id.as_str(), label.as_str(), None))
            .collect();
        self.view
            .picker(self.pane, &(self.name)(name), label, &options, Some(chosen));
    }
}

/// "Every 2", before [`unit`].
fn every(n: u16, every: Every, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => "Every".to_owned(),
        (Lang::Fr, 1) => "Chaque".to_owned(),
        (Lang::Es, 1) => "Cada".to_owned(),
        (Lang::En, n) => format!("Every {n}"),
        (Lang::Fr, n) if every == Every::Week => format!("Toutes les {n}"),
        (Lang::Fr, n) => format!("Tous les {n}"),
        (Lang::Es, n) => format!("Cada {n}"),
    }
}

/// "week" or "weeks", after [`every`].
fn unit(every: Every, n: u16, lang: Lang) -> String {
    // French says "chaque année" but "tous les deux ans".
    if (lang, every, n) == (Lang::Fr, Every::Year, 1) {
        return "année".to_owned();
    }
    words::unit(every, n == 1, lang).to_owned()
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;

    /// The controls of a task due on Wednesday, December 23.
    fn due(held: Held) -> Controls {
        Controls {
            date: When::parse("2026-12-23", None, &TimeZone::UTC).unwrap(),
            held,
            from_done: Some(false),
        }
    }

    fn by(rule: &str) -> Controls {
        due(Held::Every(Rule::parse(rule).unwrap()))
    }

    fn pick(id: &str) -> Value {
        Value::Choice(Some(id.to_owned()))
    }

    fn rule(repeat: Option<Repeat>) -> String {
        match repeat {
            Some(Repeat::By(rule, _)) => rule.text(),
            other => panic!("not a rule: {other:?}"),
        }
    }

    #[test]
    fn the_picker_offers_what_fits_the_due_date() {
        let task = due(Held::Never);
        let (options, chosen) = task.options(Lang::En);
        let labels: Vec<&str> = options.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Every day",
                "Every weekday",
                "Every Wednesday",
                "Every month on the 23rd",
                "Every month on the fourth Wednesday",
                "Every year on December 23",
                "Custom",
            ]
        );
        assert_eq!(chosen, None);
        // Each one it offers reads as itself once chosen.
        for (id, _) in options.iter().filter(|(id, _)| *id != CUSTOM) {
            assert_eq!(by(&rule(task.choose(id))).chosen(), Some(*id));
        }
    }

    #[test]
    fn never_comes_first_once_it_repeats_and_other_rules_show_as_they_read() {
        let task = by("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=4");
        let (options, chosen) = task.options(Lang::En);
        assert_eq!(options[0].0, NEVER);
        assert_eq!(chosen, Some(CURRENT));
        assert_eq!(
            options[options.len() - 2].1,
            "Every 2 weeks on Monday and Thursday, 4 times"
        );
        assert_eq!(task.choose(NEVER), Some(Repeat::Never));
    }

    #[test]
    fn custom_starts_from_every_week_and_leaves_a_rule_alone() {
        assert_eq!(
            rule(due(Held::Never).choose(CUSTOM)),
            "FREQ=WEEKLY;BYDAY=WE"
        );
        assert!(by("FREQ=DAILY").choose(CUSTOM).is_none());
    }

    #[test]
    fn each_control_changes_only_its_part_of_the_rule() {
        let two = "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;COUNT=4";
        let change = |held: &str, name: &str, value: Value| rule(by(held).change(name, &value));
        assert_eq!(
            change(two, "repeat-interval", pick("3")),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;INTERVAL=3;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-day-FR", Value::Checkbox(true)),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE,FR;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-day-MO", Value::Checkbox(false)),
            "FREQ=WEEKLY;WKST=SU;BYDAY=WE;COUNT=4"
        );
        assert_eq!(
            change(two, "repeat-unit", pick("month")),
            "FREQ=MONTHLY;BYMONTHDAY=23;COUNT=4"
        );
        assert_eq!(
            change("FREQ=MONTHLY;BYMONTHDAY=23", "repeat-on", pick("nth")),
            "FREQ=MONTHLY;BYDAY=4WE"
        );
        assert_eq!(
            change(two, "repeat-ends", pick("date")),
            "FREQ=WEEKLY;WKST=SU;BYDAY=MO,WE;UNTIL=20270123"
        );
        assert_eq!(
            change(
                "FREQ=DAILY;UNTIL=20270123",
                "repeat-until",
                Value::Date(None)
            ),
            "FREQ=DAILY"
        );
        assert_eq!(
            change("FREQ=DAILY", "repeat-times", pick("7")),
            "FREQ=DAILY;COUNT=7"
        );
        // A rule from another calendar keeps what no control shows.
        assert_eq!(
            change(
                "FREQ=YEARLY;BYYEARDAY=100,200",
                "repeat-ends",
                pick("times")
            ),
            "FREQ=YEARLY;BYYEARDAY=100,200;COUNT=10"
        );
    }

    #[test]
    fn a_week_keeps_one_day_and_the_same_pick_writes_nothing() {
        let weekly = by("FREQ=WEEKLY;BYDAY=WE");
        assert!(
            weekly
                .change("repeat-day-WE", &Value::Checkbox(false))
                .is_none()
        );
        assert!(
            weekly
                .change("repeat-day-WE", &Value::Checkbox(true))
                .is_none()
        );
    }

    #[test]
    fn counting_from_completion_names_no_day_and_back_names_the_due_one() {
        let done = by("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH")
            .change("repeat-from", &pick("completion"))
            .unwrap();
        let Repeat::By(held, true) = done else {
            panic!("it counts from completion: {done:?}");
        };
        assert_eq!(held.text(), "FREQ=WEEKLY;INTERVAL=2");
        let done = Controls {
            from_done: Some(true),
            ..due(Held::Every(held))
        };
        let back = done.change("repeat-from", &pick("due")).unwrap();
        let Repeat::By(back, false) = back else {
            panic!("it counts from the due date: {back:?}");
        };
        assert_eq!(back.text(), "FREQ=WEEKLY;INTERVAL=2;BYDAY=WE");
    }

    #[test]
    fn a_rule_noura_cannot_follow_offers_new_ones() {
        let task = due(Held::Unreadable);
        let (options, chosen) = task.options(Lang::En);
        assert_eq!((options[0].0, chosen), (NEVER, None));
        assert_eq!(rule(task.choose("day")), "FREQ=DAILY");
    }

    #[test]
    fn the_interval_and_its_unit_read_as_one() {
        let read = |n, one, lang| format!("{} {}", every(n, one, lang), unit(one, n, lang));
        assert_eq!(read(1, Every::Week, Lang::En), "Every week");
        assert_eq!(read(2, Every::Day, Lang::En), "Every 2 days");
        assert_eq!(read(1, Every::Year, Lang::Fr), "Chaque année");
        assert_eq!(read(2, Every::Year, Lang::Fr), "Tous les 2 ans");
        assert_eq!(read(3, Every::Week, Lang::Fr), "Toutes les 3 semaines");
        assert_eq!(read(1, Every::Month, Lang::Es), "Cada mes");
        assert_eq!(read(6, Every::Month, Lang::Es), "Cada 6 meses");
    }
}
