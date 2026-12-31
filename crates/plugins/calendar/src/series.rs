//! A repeating event: the dates it shows, and what changing or deleting
//! one, that one and the following, or all of them does to its file.
//! Nothing here reads or writes files, so each change can be worked out,
//! checked and tested on its own.

use jiff::{SignedDuration, ToSpan, civil::Date, civil::DateTime, tz::TimeZone};
use repeats::{
    End, Every, Rule,
    plain::{self, On, Plain},
    when::{Span, When},
};
use serde_json::{Map, Value, json};

/// A repeating event, read from its properties.
#[derive(Debug, Clone)]
pub(crate) struct Series {
    /// The first date.
    pub(crate) span: Span,
    pub(crate) rule: Rule,
    /// The entries of `repeat_except`, the dates someone deleted, as the
    /// file holds them.
    except: Vec<Value>,
    /// The entries of `repeat_changes`, as the file holds them.
    changes: Vec<Value>,
    /// The time zone whose dates name the occurrences.
    zone: TimeZone,
}

/// One date of a series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Occurrence {
    /// The date the rule gives, which names it whatever its changes.
    pub(crate) date: Date,
    /// When it happens, on the series' own clock.
    pub(crate) span: Span,
    /// Its own title, when it has one.
    pub(crate) title: Option<String>,
}

/// Which dates a change is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    One,
    Following,
    All,
}

/// What a change does to the files. The new file comes first: if Noura
/// stops in between, dates show twice and none are lost.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Plan {
    /// The properties of a new event that takes over from a date.
    pub(crate) create: Option<Map<String, Value>>,
    pub(crate) set: Map<String, Value>,
    pub(crate) remove: Vec<String>,
    /// Nothing is left, so the file goes to the trash.
    pub(crate) trash: bool,
}

/// The rule can't move to another day, since it names days Noura has no
/// simple way to shift. One date of it still can.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Fixed;

/// How far someone moved one date's start and end on the clock, which moves
/// the others as much. Clock time, so daylight saving changes nothing.
struct Shift<'a> {
    from: &'a Span,
    to: &'a Span,
}

impl Shift<'_> {
    /// `span` moved as much. One that turns into days, or out of them,
    /// takes the form of the date someone changed, on its own day.
    fn of(&self, span: &Span) -> Option<Span> {
        let between = |from: &When, to: &When| clock(from).duration_until(clock(to));
        let days = |when: &When| matches!(when, When::Day(_));
        if days(&self.from.start) != days(&self.to.start)
            || days(&span.start) != days(&self.to.start)
        {
            let moved = self.from.start.day().until(self.to.start.day()).ok()?;
            return self.to.on(span.start.day().checked_add(moved).ok()?);
        }
        let start = at(&span.start, between(&self.from.start, &self.to.start))?;
        let length = |span: &Span| Some(between(&span.start, span.end.as_ref()?));
        let length = match (length(span), length(self.from), length(self.to)) {
            (_, _, None) => None,
            (Some(own), Some(from), Some(to)) => {
                // A date shorter than what this one lost keeps its length.
                let changed = own.checked_add(to.checked_sub(from)?)?;
                Some(if changed > SignedDuration::ZERO {
                    changed
                } else {
                    own
                })
            }
            (_, _, to) => to,
        };
        let end = match length {
            Some(length) => Some(at(&span.start, between(&span.start, &start) + length)?),
            None => None,
        };
        Some(Span { start, end })
    }
}

/// The clock time `when` shows, a day at its midnight.
fn clock(when: &When) -> DateTime {
    match when {
        When::Day(day) => day.to_datetime(jiff::civil::Time::midnight()),
        When::At(at) => at.datetime(),
    }
}

/// `when` moved by `by` on the clock.
fn at(when: &When, by: SignedDuration) -> Option<When> {
    let moved = clock(when).checked_add(by).ok()?;
    match when {
        When::Day(_) => Some(When::Day(moved.date())),
        When::At(at) => moved.to_zoned(at.time_zone().clone()).ok().map(When::At),
    }
}

/// The last day `span` covers.
fn last_day(span: &Span) -> Date {
    match &span.end {
        // Days end before their end date.
        Some(When::Day(end)) => end.yesterday().unwrap_or(*end),
        Some(end) => end.day(),
        None => span.start.day(),
    }
}

impl Series {
    /// The series `properties` hold, or `None` when the event happens once
    /// or its rule isn't one Noura can follow.
    pub(crate) fn read(properties: &Map<String, Value>, device: &TimeZone) -> Option<Self> {
        let text = |key: &str| properties.get(key).and_then(Value::as_str);
        let span = Span::parse(text("start")?, text("end"), text("time_zone"), device)?;
        let mut series = Self::from(span, Rule::parse(text("repeat")?)?, device)?;
        series.except = held(properties.get("repeat_except"));
        series.changes = held(properties.get("repeat_changes"));
        Some(series)
    }

    /// The series that repeats by `rule` from `span` on. `None` for a rule
    /// that ends before it: it would show nowhere, so its own date shows.
    fn from(span: Span, rule: Rule, device: &TimeZone) -> Option<Self> {
        let last = rule.last_day(&span.start);
        last.is_none_or(|last| last >= span.start.day())
            .then(|| Self {
                zone: match &span.start {
                    When::At(at) => at.time_zone().clone(),
                    When::Day(_) => device.clone(),
                },
                span,
                rule,
                except: Vec::new(),
                changes: Vec::new(),
            })
    }

    /// The dates a repeating task with these properties is due on from the
    /// one it stands at. `None` for one that's closed or that happens once,
    /// and for one whose next date depends on the day it's done.
    pub(crate) fn of_task(properties: &Map<String, Value>, device: &TimeZone) -> Option<Self> {
        let text = |key: &str| properties.get(key).and_then(Value::as_str);
        if matches!(text("status"), Some("done" | "cancelled"))
            || text("repeat_from") == Some("completion")
        {
            return None;
        }
        let span = Span::parse(text("due")?, None, text("time_zone"), device)?;
        Self::from(span, Rule::parse(text("repeat")?)?, device)
    }

    /// The dates that may show from `from` up to but not including `to`,
    /// days on any device. It can give a date or two outside them, since a
    /// series can keep another time zone.
    pub(crate) fn occurrences(&self, from: Date, to: Date) -> Vec<Occurrence> {
        let first = self.first();
        let days = first
            .until(last_day(&self.span))
            .map_or(0, |span| span.get_days());
        let from = from.yesterday().unwrap_or(Date::MIN);
        let to = to.tomorrow().unwrap_or(Date::MAX);
        let began = from.checked_sub(days.days()).unwrap_or(Date::MIN);
        let changed: Vec<Occurrence> = self.changed().collect();
        let mut found: Vec<Occurrence> = self
            .rule
            .between(&self.span.start, began, to)
            .into_iter()
            .filter(|day| !self.deleted(*day) && changed.iter().all(|one| one.date != *day))
            .filter_map(|day| self.plain(day))
            .collect();
        found.extend(changed.into_iter().filter(|one| {
            last_day(&one.span) >= from
                && one.span.start.day() < to
                && !self.deleted(one.date)
                && self.gives(one.date)
        }));
        found
    }

    /// The date `day` as it shows, when the series has it.
    pub(crate) fn occurrence(&self, day: Date) -> Option<Occurrence> {
        if self.deleted(day) || !self.gives(day) {
            return None;
        }
        self.change(day).or_else(|| self.plain(day))
    }

    fn deleted(&self, day: Date) -> bool {
        self.except.iter().any(|held| date(held) == Some(day))
    }

    fn gives(&self, day: Date) -> bool {
        day.tomorrow()
            .is_ok_and(|next| !self.rule.between(&self.span.start, day, next).is_empty())
    }

    fn plain(&self, day: Date) -> Option<Occurrence> {
        Some(Occurrence {
            date: day,
            span: self.span.on(day)?,
            title: None,
        })
    }

    /// The changed dates Noura can read, the first entry for each.
    fn changed(&self) -> impl Iterator<Item = Occurrence> {
        let mut seen = Vec::new();
        self.changes
            .iter()
            .filter_map(|change| self.read_change(change))
            .filter(move |change| {
                let new = !seen.contains(&change.date);
                seen.push(change.date);
                new
            })
    }

    fn change(&self, day: Date) -> Option<Occurrence> {
        self.changed().find(|changed| changed.date == day)
    }

    /// The changed date an entry of `repeat_changes` holds, or `None` for
    /// one Noura can't read.
    fn read_change(&self, change: &Value) -> Option<Occurrence> {
        let text = |key: &str| change.get(key).and_then(Value::as_str);
        let span = Span::parse(text("start")?, text("end"), None, &self.zone)?;
        Some(Occurrence {
            date: changed_date(change)?,
            span: span.in_zone(&self.zone),
            title: text("title").map(str::to_owned),
        })
    }

    /// The day of the first date.
    pub(crate) fn first(&self) -> Date {
        self.span.start.day()
    }

    /// The first date the rule gives on or after `day` that shows, or
    /// `None` when the series is over.
    pub(crate) fn next(&self, day: Date) -> Option<Occurrence> {
        /// The most deleted dates in a row to look past.
        const MOST: usize = 1_000;
        let mut after = day.yesterday().ok()?;
        for _ in 0..MOST {
            let (next, _) = self.rule.after(&self.span.start, after)?;
            if let Some(found) = self.occurrence(next) {
                return Some(found);
            }
            after = next;
        }
        None
    }

    /// The date that starts at `start`.
    pub(crate) fn starting(&self, start: &When) -> Option<Date> {
        let day = start.clone().in_zone(&self.zone).day();
        let near = self.occurrences(day, day).into_iter();
        near.filter(|date| date.span.start == *start)
            .map(|date| date.date)
            .next()
    }

    /// Give the date `day` a new start and end for `scope`.
    pub(crate) fn change_to(
        &self,
        properties: &Map<String, Value>,
        day: Date,
        scope: Scope,
        to: &Span,
    ) -> Result<Plan, Fixed> {
        let to = &to.clone().in_zone(&self.zone);
        let from = &self.occurrence(day).ok_or(Fixed)?.span;
        let shift = Shift { from, to };
        let mut plan = Plan::default();
        match self.scope(day, scope) {
            Scope::One => {
                let changed = self.with_change(day, |change| {
                    change.insert("start".into(), json!(to.start.text()));
                    match &to.end {
                        Some(end) => change.insert("end".into(), json!(end.text())),
                        None => change.remove("end"),
                    };
                });
                changed.ok_or(Fixed)?.write_changes(&mut plan);
            }
            Scope::All => self.moved(&shift)?.write(&mut plan.set, &mut plan.remove),
            Scope::Following => {
                let later = self.later(day).ok_or(Fixed)?.moved(&shift)?;
                plan = self.ended(day);
                plan.create = Some(later.over(properties));
            }
        }
        Ok(plan)
    }

    /// Give the date `day` the title `title` of its own, or none, when
    /// `scope` is that date alone. A title for more dates is their file's
    /// name, which the caller gives it, so the date then has none of its
    /// own.
    pub(crate) fn rename(
        &self,
        properties: &Map<String, Value>,
        day: Date,
        scope: Scope,
        title: Option<&str>,
    ) -> Option<Plan> {
        let scope = self.scope(day, scope);
        let title = title.filter(|_| scope == Scope::One);
        let renamed = self.with_change(day, |change| {
            match title {
                Some(title) => change.insert("title".into(), json!(title)),
                None => change.remove("title"),
            };
        })?;
        if scope == Scope::Following {
            let mut plan = self.ended(day);
            plan.create = Some(renamed.later(day)?.over(properties));
            return Some(plan);
        }
        let mut plan = Plan::default();
        renamed.write_changes(&mut plan);
        Some(plan)
    }

    /// This series with `edit` done to what it holds for the date `day`.
    /// What else its entry holds stays, and an entry that says nothing the
    /// rule doesn't goes.
    fn with_change(&self, day: Date, edit: impl FnOnce(&mut Map<String, Value>)) -> Option<Self> {
        let shown = self.occurrence(day)?.span;
        let is_this = |change: &Value| changed_date(change) == Some(day);
        let held = self.changes.iter().find(|change| is_this(change));
        let mut change = held.and_then(Value::as_object).cloned().unwrap_or_default();
        change.insert("date".into(), json!(day.to_string()));
        if held.and_then(|held| self.read_change(held)).is_none() {
            // An entry without a start Noura can read shows as the rule has
            // it.
            change.insert("start".into(), json!(shown.start.text()));
            match &shown.end {
                Some(end) => change.insert("end".into(), json!(end.text())),
                None => change.remove("end"),
            };
        }
        edit(&mut change);
        let dates = |key: &String| matches!(key.as_str(), "date" | "start" | "end");
        let says_more = !change.keys().all(dates);
        let change = Value::Object(change);
        let plain = self.plain(day)?.span;
        let mut series = self.clone();
        series.changes.retain(|change| !is_this(change));
        if says_more || self.read_change(&change)?.span != plain {
            series.changes.push(change);
            series.changes.sort_by_key(changed_date);
        }
        Some(series)
    }

    /// What this series is from the date `day` on.
    fn later(&self, day: Date) -> Option<Self> {
        Some(Self {
            span: self.span.on(day)?,
            rule: self.rest(day),
            except: self.except_where(|date| date >= day),
            changes: self.changes_where(|date| date >= day),
            zone: self.zone.clone(),
        })
    }

    /// `properties` with the dates of this series.
    fn over(&self, properties: &Map<String, Value>) -> Map<String, Value> {
        let mut held = properties.clone();
        let mut gone = Vec::new();
        self.write(&mut held, &mut gone);
        for key in &gone {
            held.remove(key);
        }
        held
    }

    fn write_changes(&self, plan: &mut Plan) {
        list(
            &mut plan.set,
            &mut plan.remove,
            "repeat_changes",
            &self.changes,
        );
    }

    /// Delete the date `day` for `scope`.
    pub(crate) fn delete(&self, day: Date, scope: Scope) -> Plan {
        match self.scope(day, scope) {
            Scope::All => Plan {
                trash: true,
                ..Plan::default()
            },
            Scope::Following => self.ended(day),
            Scope::One => {
                let mut left = self.clone();
                if !left.deleted(day) {
                    left.except.push(json!(day.to_string()));
                    left.except.sort_by_key(date);
                }
                left.changes
                    .retain(|change| changed_date(change) != Some(day));
                if left.nothing_left() {
                    return Plan {
                        trash: true,
                        ..Plan::default()
                    };
                }
                let mut plan = Plan::default();
                plan.set.insert("repeat_except".into(), json!(left.except));
                if left.changes.len() != self.changes.len() {
                    left.write_changes(&mut plan);
                }
                plan
            }
        }
    }

    /// Repeat by `rule` from `day` on, or happen once when it's `None`. Gives
    /// nothing for a rule without a date from there on. The
    /// dates someone changed or deleted stay in the file even when the new
    /// rule doesn't give them, so going back to the old one finds them.
    pub(crate) fn repeat_by(
        &self,
        properties: &Map<String, Value>,
        day: Date,
        scope: Scope,
        rule: Option<&Rule>,
    ) -> Option<Plan> {
        let all = self.scope(day, scope) == Scope::All;
        // A date someone moved starts its new series where it shows.
        let span = if all {
            self.span.clone()
        } else {
            self.occurrence(day)?.span
        };
        let mut plan = Plan::default();
        match rule {
            Some(rule) => {
                let from = |date: Date| all || date > day;
                // An end you left alone still counts the dates before.
                let end = if all || rule.end != self.rule.end {
                    rule.end
                } else {
                    self.rest(day).end
                };
                // A series shows its start whatever its rule, so one that
                // goes from Mondays to Tuesdays starts on a Tuesday.
                let span = span.on(rule.first(&span.start)?)?;
                Self {
                    span,
                    rule: rule.ending(end),
                    except: self.except_where(from),
                    changes: self.changes_where(from),
                    zone: self.zone.clone(),
                }
                .write(&mut plan.set, &mut plan.remove);
            }
            None => {
                plan.set.insert("start".into(), json!(span.start.text()));
                match &span.end {
                    Some(end) => {
                        plan.set.insert("end".into(), json!(end.text()));
                    }
                    None => plan.remove.push("end".into()),
                }
                plan.remove.extend(
                    ["repeat", "repeat_except", "repeat_changes", "time_zone"].map(str::to_owned),
                );
            }
        }
        if all {
            return Some(plan);
        }
        let mut create = properties.clone();
        create.extend(plan.set);
        for key in &plan.remove {
            create.remove(key);
        }
        let mut plan = self.ended(day);
        plan.create = Some(create);
        Some(plan)
    }

    /// Whether no date shows before the date `day`.
    pub(crate) fn leads(&self, day: Date) -> bool {
        day <= self.first()
            || self
                .next(self.first())
                .is_none_or(|first| first.date >= day)
    }

    /// From the first date that shows on, "this and the following" is all of
    /// them.
    fn scope(&self, day: Date, scope: Scope) -> Scope {
        if scope == Scope::Following && self.leads(day) {
            Scope::All
        } else {
            scope
        }
    }

    /// The rule from `day` on: a count loses the dates before it.
    fn rest(&self, day: Date) -> Rule {
        match self.rule.end {
            End::Count(count) => {
                let passed =
                    u32::try_from(self.rule.passed(&self.span.start, day)).unwrap_or(count);
                self.rule
                    .ending(End::Count(count.saturating_sub(passed).max(1)))
            }
            _ => self.rule.clone(),
        }
    }

    /// The change that ends this series right before `day`.
    fn ended(&self, day: Date) -> Plan {
        let end = match self.rule.end {
            End::Count(_) => End::Count(
                u32::try_from(self.rule.passed(&self.span.start, day))
                    .unwrap_or(1)
                    .max(1),
            ),
            _ => self.span.start.ends_on(day.yesterday().unwrap_or(day)),
        };
        let mut plan = Plan::default();
        plan.set
            .insert("repeat".into(), json!(self.rule.ending(end).text()));
        let except = self.except_where(|date| date < day);
        let changes = self.changes_where(|date| date < day);
        for (key, kept, held) in [
            ("repeat_except", &except, &self.except),
            ("repeat_changes", &changes, &self.changes),
        ] {
            if kept.len() != held.len() {
                list(&mut plan.set, &mut plan.remove, key, kept);
            }
        }
        plan
    }

    /// This series moved by `shift`, with its changed and deleted dates.
    /// Each goes to the date with its place in the new series.
    fn moved(&self, shift: &Shift<'_>) -> Result<Self, Fixed> {
        let span = shift.of(&self.span).ok_or(Fixed)?;
        let moved = self
            .first()
            .until(span.start.day())
            .map_err(|_| Fixed)?
            .get_days();
        let rule = if moved == 0 {
            self.rule.clone()
        } else {
            shifted(&self.rule, span.start.day(), moved).ok_or(Fixed)?
        };
        // The last day moves too, and ends at the end of that day.
        let rule = match self.rule.last_day(&self.span.start) {
            Some(last) => {
                let last = last.checked_add(moved.days()).map_err(|_| Fixed)?;
                rule.ending(span.start.ends_on(last))
            }
            None => rule,
        };
        let named = self
            .except
            .iter()
            .filter_map(date)
            .chain(self.changes.iter().filter_map(changed_date));
        // Without a move every date keeps its name.
        let places: Vec<(Date, Date)> = match named.max().filter(|_| moved != 0) {
            None => Vec::new(),
            Some(latest) => {
                let end = latest.tomorrow().map_err(|_| Fixed)?;
                let old = self.rule.between(&self.span.start, self.first(), end);
                let end = end
                    .checked_add((moved.abs() + 40).days())
                    .map_err(|_| Fixed)?;
                let new = rule.between(&span.start, span.start.day(), end);
                old.into_iter().zip(new).collect()
            }
        };
        let place = |date: Date| {
            places
                .iter()
                .find(|(old, _)| *old == date)
                .map_or(date, |(_, new)| *new)
        };
        let except = self
            .except
            .iter()
            .map(|held| {
                date(held).map_or_else(|| held.clone(), |day| json!(place(day).to_string()))
            })
            .collect();
        let changes = self
            .changes
            .iter()
            .map(|held| {
                let mut change = held.clone();
                if let Some(own) = self.read_change(held)
                    && let Some(to) = shift.of(&own.span)
                    && let Some(change) = change.as_object_mut()
                {
                    change.insert("date".into(), json!(place(own.date).to_string()));
                    change.insert("start".into(), json!(to.start.text()));
                    match &to.end {
                        Some(end) => change.insert("end".into(), json!(end.text())),
                        None => change.remove("end"),
                    };
                }
                change
            })
            .collect();
        Ok(Self {
            span,
            rule,
            except,
            changes,
            zone: self.zone.clone(),
        })
    }

    /// The deleted dates `keep` holds, and those Noura can't read.
    fn except_where(&self, keep: impl Fn(Date) -> bool) -> Vec<Value> {
        let kept = |held: &&Value| date(held).is_none_or(&keep);
        self.except.iter().filter(kept).cloned().collect()
    }

    /// The entries whose date `keep` holds, and those Noura can't read.
    fn changes_where(&self, keep: impl Fn(Date) -> bool) -> Vec<Value> {
        let kept = |held: &&Value| changed_date(held).is_none_or(&keep);
        self.changes.iter().filter(kept).cloned().collect()
    }

    /// Whether every date is deleted.
    fn nothing_left(&self) -> bool {
        self.rule.end != End::Never
            && self
                .rule
                .between(&self.span.start, self.first(), Date::MAX)
                .iter()
                .all(|day| self.deleted(*day))
    }

    fn write(&self, set: &mut Map<String, Value>, remove: &mut Vec<String>) {
        set.insert("start".into(), json!(self.span.start.text()));
        match &self.span.end {
            Some(end) => {
                set.insert("end".into(), json!(end.text()));
            }
            None => remove.push("end".into()),
        }
        let zone = match &self.span.start {
            When::At(at) => at.time_zone().iana_name(),
            When::Day(_) => None,
        };
        match zone {
            Some(zone) => {
                set.insert("time_zone".into(), json!(zone));
            }
            None => remove.push("time_zone".into()),
        }
        set.insert("repeat".into(), json!(self.rule.text()));
        list(set, remove, "repeat_except", &self.except);
        list(set, remove, "repeat_changes", &self.changes);
    }
}

/// `rule` for dates `days` later, the first on `first`. `None` for a rule
/// with no short wording, whose days Noura doesn't guess at.
fn shifted(rule: &Rule, first: Date, days: i32) -> Option<Rule> {
    let plain = Plain::of(rule)?;
    let later = |day: jiff::civil::Weekday| day.wrapping_add(i64::from(days));
    let on = match plain.on {
        On::Each => On::Each,
        On::Start => On::Start,
        On::Weekdays(weekdays) => {
            let mut shifted = Plain {
                on: On::Weekdays(weekdays.iter().copied().map(later).collect()),
                ..plain
            }
            .rule(rule.end)?;
            // Every other week, two days of one week stay in one week only
            // when the week starts as much later.
            if rule.every == Every::Week && rule.interval > 1 && weekdays.len() > 1 {
                let starts = rule.part("WKST").unwrap_or("MO");
                let (starts, _) = plain::WEEKDAYS.iter().find(|(_, code)| *code == starts)?;
                shifted = shifted.with_part("WKST", plain::code(later(*starts)).to_owned());
            }
            return Some(shifted);
        }
        On::MonthDay(_) | On::YearDay(..) => Plain::on_day(rule.every, rule.interval, first).on,
        On::Nth(..) => On::Nth(Plain::nth(first), first.weekday()),
        On::YearNth(..) => On::YearNth(first.month(), Plain::nth(first), first.weekday()),
    };
    Plain { on, ..plain }.rule(rule.end)
}

fn list(set: &mut Map<String, Value>, remove: &mut Vec<String>, key: &str, value: &[Value]) {
    if value.is_empty() {
        set.remove(key);
        remove.push(key.to_owned());
    } else {
        set.insert(key.to_owned(), json!(value));
    }
}

/// The entries a list property holds. One that isn't a list counts as an
/// entry, so nothing in the file gets lost.
fn held(value: Option<&Value>) -> Vec<Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(entries)) => entries.clone(),
        Some(other) => vec![other.clone()],
    }
}

fn date(value: &Value) -> Option<Date> {
    value.as_str()?.get(..10)?.parse().ok()
}

fn changed_date(change: &Value) -> Option<Date> {
    date(change.get("date")?)
}

#[cfg(test)]
mod tests;
