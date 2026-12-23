//! A repeating event: the dates it shows, and what changing or deleting
//! one, that one and the following, or all of them does to its file.
//! Nothing here reads or writes files, so each change can be worked out,
//! checked and tested on its own.

use jiff::{ToSpan, civil::Date, tz::TimeZone};
use repeats::{
    End, Every, Rule,
    plain::{On, Plain},
    when::{Span, When},
};
use serde_json::{Map, Value, json};

/// A repeating event, read from its properties.
#[derive(Debug, Clone)]
pub(crate) struct Series {
    /// The first date.
    pub(crate) span: Span,
    pub(crate) rule: Rule,
    /// The dates someone deleted.
    except: Vec<Date>,
    /// The entries of `repeat_changes`, as the file holds them.
    changes: Vec<Value>,
}

/// One date of a series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Occurrence {
    /// The date the rule gives, which names it whatever its changes.
    pub(crate) date: Date,
    pub(crate) start: String,
    pub(crate) end: Option<String>,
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

impl Series {
    /// The series `properties` hold, or `None` when the event happens once
    /// or its rule isn't one Noura can follow.
    pub(crate) fn read(properties: &Map<String, Value>, device: &TimeZone) -> Option<Self> {
        let text = |key: &str| properties.get(key).and_then(Value::as_str);
        let list = |key: &str| {
            properties
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        Some(Self {
            rule: Rule::parse(text("repeat")?)?,
            span: Span::parse(text("start")?, text("end"), text("time_zone"), device)?,
            except: list("repeat_except").iter().filter_map(date).collect(),
            changes: list("repeat_changes"),
        })
    }

    /// The dates that may show from `from` up to but not including `to`,
    /// days on any device. It can give a date or two outside them, since a
    /// series can keep another time zone.
    pub(crate) fn occurrences(&self, from: Date, to: Date) -> Vec<Occurrence> {
        let first = self.span.start.day();
        let days = self
            .span
            .end
            .as_ref()
            .and_then(|end| first.until(end.day()).ok())
            .map_or(0, |span| span.get_days());
        let from = from.checked_sub((days + 1).days()).unwrap_or(Date::MIN);
        let to = to.checked_add(1.day()).unwrap_or(Date::MAX);
        let mut found: Vec<Occurrence> = self
            .rule
            .between(&self.span.start, from, to)
            .into_iter()
            .filter(|day| !self.except.contains(day) && self.change(*day).is_none())
            .filter_map(|day| self.plain(day))
            .collect();
        found.extend(self.changes.iter().filter_map(|change| {
            let changed = changed(change)?;
            let start: Date = changed.start.get(..10)?.parse().ok()?;
            (start >= from
                && start < to
                && !self.except.contains(&changed.date)
                && self.gives(changed.date))
            .then_some(changed)
        }));
        found
    }

    /// The date `day` as it shows, when the series has it.
    pub(crate) fn occurrence(&self, day: Date) -> Option<Occurrence> {
        if self.except.contains(&day) || !self.gives(day) {
            return None;
        }
        self.change(day).or_else(|| self.plain(day))
    }

    fn gives(&self, day: Date) -> bool {
        day.tomorrow()
            .is_ok_and(|next| !self.rule.between(&self.span.start, day, next).is_empty())
    }

    fn plain(&self, day: Date) -> Option<Occurrence> {
        let span = self.span.on(day)?;
        Some(Occurrence {
            date: day,
            start: span.start.text(),
            end: span.end.map(|end| end.text()),
            title: None,
        })
    }

    fn change(&self, day: Date) -> Option<Occurrence> {
        self.changes
            .iter()
            .filter_map(changed)
            .find(|changed| changed.date == day)
    }

    fn first(&self) -> Date {
        self.span.start.day()
    }

    /// Give the date `day` a new start and end, or a new title, for
    /// `scope`. A title for more than one date is the file's name, which
    /// the caller changes.
    pub(crate) fn change_to(
        &self,
        properties: &Map<String, Value>,
        day: Date,
        scope: Scope,
        to: &Span,
        title: Option<&str>,
    ) -> Result<Plan, Fixed> {
        match self.scope(day, scope) {
            Scope::One => {
                let mut change = Map::new();
                change.insert("date".into(), json!(day.to_string()));
                change.insert("start".into(), json!(to.start.text()));
                if let Some(end) = &to.end {
                    change.insert("end".into(), json!(end.text()));
                }
                let own = self.change(day).and_then(|change| change.title);
                if let Some(title) = title.map(str::to_owned).or(own) {
                    change.insert("title".into(), json!(title));
                }
                let mut changes = self.changes_where(|date| date != day);
                changes.push(Value::Object(change));
                changes.sort_by_key(changed_date);
                let mut plan = Plan::default();
                plan.set.insert("repeat_changes".into(), json!(changes));
                Ok(plan)
            }
            Scope::All => {
                // The first date moves by as much as this one did.
                let from = self.occurrence(day).ok_or(Fixed)?;
                let shown: Date = from
                    .start
                    .get(..10)
                    .and_then(|day| day.parse().ok())
                    .ok_or(Fixed)?;
                let moved = shown.until(to.start.day()).map_err(|_| Fixed)?.get_days();
                let first = self.first().checked_add(moved.days()).map_err(|_| Fixed)?;
                let span = to.on(first).ok_or(Fixed)?;
                let mut plan = Plan::default();
                self.moved(&span, moved, |_| true)?
                    .write(&mut plan.set, &mut plan.remove);
                Ok(plan)
            }
            Scope::Following => {
                let from = self.occurrence(day).ok_or(Fixed)?;
                let shown: Date = from
                    .start
                    .get(..10)
                    .and_then(|day| day.parse().ok())
                    .ok_or(Fixed)?;
                let moved = shown.until(to.start.day()).map_err(|_| Fixed)?.get_days();
                let first = day.checked_add(moved.days()).map_err(|_| Fixed)?;
                let later = Self {
                    span: self.span.on(day).ok_or(Fixed)?,
                    rule: self.rest(day),
                    ..self.clone()
                };
                let span = to.on(first).ok_or(Fixed)?;
                let mut create = properties.clone();
                let mut gone = Vec::new();
                later
                    .moved(&span, moved, |date| date >= day)?
                    .write(&mut create, &mut gone);
                for key in &gone {
                    create.remove(key);
                }
                let mut plan = self.ended(day);
                plan.create = Some(create);
                Ok(plan)
            }
        }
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
                let mut except = self.except.clone();
                except.push(day);
                except.sort_unstable();
                except.dedup();
                if self.nothing_left(&except) {
                    return Plan {
                        trash: true,
                        ..Plan::default()
                    };
                }
                let mut plan = Plan::default();
                plan.set.insert("repeat_except".into(), dates(&except));
                if self.change(day).is_some() {
                    let changes = self.changes_where(|date| date != day);
                    list(
                        &mut plan.set,
                        &mut plan.remove,
                        "repeat_changes",
                        json!(changes),
                    );
                }
                plan
            }
        }
    }

    /// Repeat by `rule` from `day` on, or happen once when it's `None`.
    pub(crate) fn repeat_by(
        &self,
        properties: &Map<String, Value>,
        day: Date,
        scope: Scope,
        rule: Option<&Rule>,
    ) -> Option<Plan> {
        let first = match self.scope(day, scope) {
            Scope::All => self.first(),
            Scope::One | Scope::Following => day,
        };
        let span = self.span.on(first)?;
        let mut set = Map::new();
        let mut remove = Vec::new();
        match rule {
            Some(rule) => {
                let series = Self {
                    span,
                    rule: rule.clone(),
                    except: self.except.clone(),
                    changes: self.changes.clone(),
                };
                Self {
                    except: series
                        .except
                        .iter()
                        .copied()
                        .filter(|day| series.gives(*day))
                        .collect(),
                    changes: series.changes_where(|date| series.gives(date)),
                    ..series
                }
                .write(&mut set, &mut remove);
            }
            None => {
                set.insert("start".into(), json!(span.start.text()));
                if let Some(end) = &span.end {
                    set.insert("end".into(), json!(end.text()));
                }
                remove = ["repeat", "repeat_except", "repeat_changes", "time_zone"]
                    .map(str::to_owned)
                    .to_vec();
            }
        }
        if first == self.first() {
            return Some(Plan {
                set,
                remove,
                ..Plan::default()
            });
        }
        let mut create = properties.clone();
        create.extend(set);
        for key in &remove {
            create.remove(key);
        }
        let mut plan = self.ended(day);
        plan.create = Some(create);
        Some(plan)
    }

    /// From the first date on, "this and the following" is all of them.
    fn scope(&self, day: Date, scope: Scope) -> Scope {
        if scope == Scope::Following && day <= self.first() {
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
        Self {
            rule: self.rule.ending(end),
            except: self
                .except
                .iter()
                .copied()
                .filter(|date| *date < day)
                .collect(),
            changes: self.changes_where(|date| date < day),
            span: self.span.clone(),
        }
        .write(&mut plan.set, &mut plan.remove);
        // Its own dates stay as written.
        for key in ["start", "end", "time_zone"] {
            plan.set.remove(key);
            plan.remove.retain(|gone| gone != key);
        }
        plan
    }

    /// This series starting at `span`, `days` later than before, keeping
    /// the changed and deleted dates `keep` holds. Each goes to the date
    /// with its place in the new series.
    fn moved(&self, span: &Span, days: i32, keep: impl Fn(Date) -> bool) -> Result<Self, Fixed> {
        let last = match self.rule.end {
            End::Day(day) => Some(day),
            End::At(at) => match &self.span.start {
                When::At(start) => Some(at.to_zoned(start.time_zone().clone()).date()),
                When::Day(_) => Some(at.to_zoned(TimeZone::UTC).date()),
            },
            End::Never | End::Count(_) => None,
        };
        let rule = if days == 0 {
            self.rule.clone()
        } else {
            shifted(&self.rule, span.start.day(), days).ok_or(Fixed)?
        };
        let rule = match last {
            Some(last) => {
                let last = last.checked_add(days.days()).map_err(|_| Fixed)?;
                rule.ending(span.start.ends_on(last))
            }
            None => rule,
        };
        let kept: Vec<Date> = self
            .except
            .iter()
            .copied()
            .chain(
                self.changes
                    .iter()
                    .filter_map(changed)
                    .map(|change| change.date),
            )
            .filter(|date| keep(*date))
            .collect();
        // Without a move every date keeps its name.
        let places: Vec<(Date, Date)> = match kept.iter().max().filter(|_| days != 0) {
            None => kept.iter().map(|date| (*date, *date)).collect(),
            Some(latest) => {
                let end = latest.tomorrow().map_err(|_| Fixed)?;
                let old = self.rule.between(&self.span.start, self.first(), end);
                let end = end
                    .checked_add((days.abs() + 40).days())
                    .map_err(|_| Fixed)?;
                let new = rule.between(&span.start, span.start.day(), end);
                old.into_iter().zip(new).collect()
            }
        };
        let place = |date: Date| {
            keep(date)
                .then(|| places.iter().find(|(old, _)| *old == date))
                .flatten()
                .map(|(_, new)| *new)
        };
        let mut except: Vec<Date> = self.except.iter().filter_map(|date| place(*date)).collect();
        except.dedup();
        let changes = self
            .changes
            .iter()
            .filter_map(|change| {
                let date = place(changed(change)?.date)?;
                let mut change = change.clone();
                change["date"] = json!(date.to_string());
                Some(change)
            })
            .collect();
        Ok(Self {
            span: span.clone(),
            rule,
            except,
            changes,
        })
    }

    /// The entries whose date `keep` holds, and those Noura can't read.
    fn changes_where(&self, keep: impl Fn(Date) -> bool) -> Vec<Value> {
        self.changes
            .iter()
            .filter(|change| changed(change).is_none_or(|change| keep(change.date)))
            .cloned()
            .collect()
    }

    fn nothing_left(&self, except: &[Date]) -> bool {
        if self.rule.end == End::Never {
            return false;
        }
        self.rule
            .between(&self.span.start, self.first(), Date::MAX)
            .iter()
            .all(|day| except.contains(day))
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
        list(set, remove, "repeat_except", dates(&self.except));
        list(set, remove, "repeat_changes", json!(self.changes));
    }
}

/// `rule` for dates `days` later, the first on `first`. `None` for a rule
/// with no short wording, whose days Noura doesn't guess at.
fn shifted(rule: &Rule, first: Date, days: i32) -> Option<Rule> {
    let plain = Plain::of(rule)?;
    let on = match plain.on {
        On::Each => On::Each,
        On::Start => On::Start,
        On::Weekdays(weekdays) => On::Weekdays(
            weekdays
                .into_iter()
                .map(|day| day.wrapping_add(i64::from(days)))
                .collect(),
        ),
        On::MonthDay(_) | On::YearDay(..) => Plain::on_day(rule.every, rule.interval, first).on,
        On::Nth(..) => On::Nth(Plain::nth(first), first.weekday()),
        On::YearNth(..) => On::YearNth(first.month(), Plain::nth(first), first.weekday()),
    };
    debug_assert!(rule.every != Every::Day || matches!(on, On::Each | On::Weekdays(_) | On::Start));
    Plain { on, ..plain }.rule(rule.end)
}

fn list(set: &mut Map<String, Value>, remove: &mut Vec<String>, key: &str, value: Value) {
    if value.as_array().is_some_and(Vec::is_empty) {
        set.remove(key);
        remove.push(key.to_owned());
    } else {
        set.insert(key.to_owned(), value);
    }
}

fn dates(dates: &[Date]) -> Value {
    dates.iter().map(ToString::to_string).collect()
}

fn date(value: &Value) -> Option<Date> {
    value.as_str()?.get(..10)?.parse().ok()
}

fn changed_date(change: &Value) -> Option<Date> {
    date(change.get("date")?)
}

/// The changed date an entry of `repeat_changes` holds, or `None` for one
/// Noura can't read.
fn changed(change: &Value) -> Option<Occurrence> {
    let text = |key: &str| change.get(key).and_then(Value::as_str).map(str::to_owned);
    let start = text("start")?;
    crate::rules::calendar_instant(&start).ok()?;
    Some(Occurrence {
        date: changed_date(change)?,
        start,
        end: text("end"),
        title: text("title"),
    })
}

#[cfg(test)]
mod tests;
