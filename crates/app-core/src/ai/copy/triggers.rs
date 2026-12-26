//! A trigger in plain words, as the review sheet names a new one:
//! `event transcription.finished` reads as `When a meeting ends`, and
//! `schedule 30 8 * * 1-5` as `Weekdays at 8:30`. The Orb's file keeps
//! the trigger as it is; only its words on screen change. The AI plugin's
//! panel still phrases triggers with its own copy of these rules.

use crate::i18n::Lang;

/// `trigger` in plain words (English default), or a readable form of it when
/// Noura can't phrase it.
pub fn words(trigger: &str) -> String {
    words_in(trigger, Lang::En)
}

/// `trigger` in plain words, localized for `lang`.
pub fn words_in(trigger: &str, lang: Lang) -> String {
    let trigger = trigger.trim();
    if let Some(event) = trigger.strip_prefix("event ") {
        return event_words(event.trim(), lang);
    }
    if let Some(pattern) = trigger.strip_prefix("schedule ") {
        let pattern = pattern.trim();
        return schedule_words(pattern, lang).unwrap_or_else(|| match lang {
            Lang::En => format!("On a schedule: {pattern}"),
            Lang::Fr => format!("Selon un horaire : {pattern}"),
            Lang::Es => format!("Según un horario: {pattern}"),
        });
    }
    trigger.to_owned()
}

/// The schedule `pattern` in words, or that it is one when no words fit:
/// people read it, so it never shows the pattern.
pub fn schedule_in(pattern: &str, lang: Lang) -> String {
    schedule_words(pattern, lang).unwrap_or_else(|| {
        lang.pick("On a schedule", "Planifié", "Programado")
            .to_owned()
    })
}

/// An event a plugin sends, such as `transcription.finished`.
fn event_words(event: &str, lang: Lang) -> String {
    if event == "transcription.finished" {
        return lang
            .pick(
                "When a meeting ends",
                "À la fin d'une réunion",
                "Cuando termina una reunión",
            )
            .to_owned();
    }
    match event.split_once('.') {
        Some((plugin, name)) if !plugin.is_empty() && !name.is_empty() => {
            let plugin = capitalized(plugin);
            let name = spaced(name);
            match lang {
                Lang::En => format!("When {plugin}: {name}"),
                Lang::Fr => format!("Quand {plugin} : {name}"),
                Lang::Es => format!("Cuando {plugin}: {name}"),
            }
        }
        _ => match lang {
            Lang::En => format!("When {event}"),
            Lang::Fr => format!("Quand {event}"),
            Lang::Es => format!("Cuando {event}"),
        },
    }
}

/// A 5-field cron pattern, or a nickname such as `@daily`, in words.
fn schedule_words(pattern: &str, lang: Lang) -> Option<String> {
    let pattern = match pattern.to_ascii_lowercase().as_str() {
        "@hourly" => "0 * * * *".to_owned(),
        "@daily" | "@midnight" => "0 0 * * *".to_owned(),
        "@weekly" => "0 0 * * 0".to_owned(),
        "@monthly" => "0 0 1 * *".to_owned(),
        "@yearly" | "@annually" => "0 0 1 1 *".to_owned(),
        other => other.to_owned(),
    };
    let fields: Vec<&str> = pattern.split_whitespace().collect();
    let [minute, hour, day, month, weekday] = fields.as_slice() else {
        return None;
    };
    let every = |field: &str| field == "*" || field == "?";
    // Every few minutes or hours, whatever the day.
    if every(day) && every(month) && every(weekday) {
        if let Some(step) = minute.strip_prefix("*/").and_then(number)
            && every(hour)
        {
            return Some(match step {
                1 => lang
                    .pick("Every minute", "Chaque minute", "Cada minuto")
                    .to_owned(),
                step => match lang {
                    Lang::En => format!("Every {step} minutes"),
                    Lang::Fr => format!("Toutes les {step} minutes"),
                    Lang::Es => format!("Cada {step} minutos"),
                },
            });
        }
        if every(hour) {
            let minute = number(minute)?;
            return Some(match minute {
                0 => lang
                    .pick("Every hour", "Chaque heure", "Cada hora")
                    .to_owned(),
                minute => match lang {
                    Lang::En => format!("Every hour at :{minute:02}"),
                    Lang::Fr => format!("Chaque heure à :{minute:02}"),
                    Lang::Es => format!("Cada hora a las :{minute:02}"),
                },
            });
        }
        if let Some(step) = hour.strip_prefix("*/").and_then(number) {
            let minute = number(minute)?;
            return Some(match (step, minute) {
                (1, 0) => lang
                    .pick("Every hour", "Chaque heure", "Cada hora")
                    .to_owned(),
                (step, 0) => match lang {
                    Lang::En => format!("Every {step} hours"),
                    Lang::Fr => format!("Toutes les {step} heures"),
                    Lang::Es => format!("Cada {step} horas"),
                },
                (step, minute) => match lang {
                    Lang::En => format!("Every {step} hours at :{minute:02}"),
                    Lang::Fr => format!("Toutes les {step} heures à :{minute:02}"),
                    Lang::Es => format!("Cada {step} horas a las :{minute:02}"),
                },
            });
        }
    }
    let time = time(minute, hour)?;
    if every(month) && every(weekday) {
        if every(day) {
            return Some(match lang {
                Lang::En => format!("Every day at {time}"),
                Lang::Fr => format!("Chaque jour à {time}"),
                Lang::Es => format!("Todos los días a las {time}"),
            });
        }
        let day = number(day).filter(|day| (1..=31).contains(day))?;
        return Some(match lang {
            Lang::En => format!("On the {} of each month at {time}", ordinal(day)),
            Lang::Fr => {
                let d = if day == 1 {
                    "1er".to_owned()
                } else {
                    day.to_string()
                };
                format!("Le {d} de chaque mois à {time}")
            }
            Lang::Es => format!("El día {day} de cada mes a las {time}"),
        });
    }
    if every(day) && every(month) {
        let days = weekdays(weekday, lang)?;
        return Some(match lang {
            Lang::En => format!("{days} at {time}"),
            Lang::Fr => format!("{days} à {time}"),
            Lang::Es => format!("{days} a las {time}"),
        });
    }
    if every(weekday) {
        let day = number(day).filter(|day| (1..=31).contains(day))?;
        let month_idx = month_index(month)?;
        return Some(match lang {
            Lang::En => format!("Every {} {day} at {time}", MONTHS[month_idx]),
            Lang::Fr => {
                let dm = lang.format_day_month(day as i8, (month_idx + 1) as i8);
                format!("Chaque {dm} à {time}")
            }
            Lang::Es => {
                let dm = lang.format_day_month(day as i8, (month_idx + 1) as i8);
                format!("Cada {dm} a las {time}")
            }
        });
    }
    None
}

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The time a schedule fires each day it fires, such as `8:30`, when its
/// minute and hour are one value each.
fn time(minute: &str, hour: &str) -> Option<String> {
    let minute = number(minute).filter(|minute| *minute < 60)?;
    let hour = number(hour).filter(|hour| *hour < 24)?;
    Some(format!("{hour}:{minute:02}"))
}

/// The days of the week a schedule names, in words: `Weekdays`,
/// `Weekends`, `Every Monday` or `Every Monday and Thursday`.
fn weekdays(field: &str, lang: Lang) -> Option<String> {
    let mut days = Vec::new();
    for part in field.split(',') {
        match part.split_once('-') {
            Some((first, last)) => {
                let (first, last) = (weekday(first)?, weekday(last)?);
                if first > last {
                    return None;
                }
                days.extend(first..=last);
            }
            None => days.push(weekday(part)?),
        }
    }
    days.sort_unstable();
    days.dedup();
    Some(match days.as_slice() {
        [1, 2, 3, 4, 5] => lang
            .pick("Weekdays", "En semaine", "Entre semana")
            .to_owned(),
        [0, 6] => lang
            .pick("Weekends", "La fin de semaine", "Fines de semana")
            .to_owned(),
        [0, 1, 2, 3, 4, 5, 6] => lang
            .pick("Every day", "Chaque jour", "Todos los días")
            .to_owned(),
        days => {
            let names: Vec<&str> = days
                .iter()
                .map(|day| lang.sunday_weekday_name(*day))
                .collect();
            let list = listed(&names, lang);
            match lang {
                Lang::En => format!("Every {list}"),
                Lang::Fr => format!("Chaque {list}"),
                Lang::Es => format!("Cada {list}"),
            }
        }
    })
}

/// A day of the week as cron names it: `0` to `7`, where both `0` and
/// `7` are Sunday, or its first three letters.
fn weekday(text: &str) -> Option<usize> {
    if let Some(day) = number(text) {
        return (day <= 7).then_some(day % 7);
    }
    DAYS.iter()
        .position(|name| name[..3].eq_ignore_ascii_case(text))
}

/// A month index `0..12` as cron names it: `1` to `12`, or its first three letters.
fn month_index(text: &str) -> Option<usize> {
    if let Some(month) = number(text) {
        return (1..=12).contains(&month).then_some(month - 1);
    }
    MONTHS
        .iter()
        .position(|name| name[..3].eq_ignore_ascii_case(text))
}

fn number(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `1st`, `2nd`, `3rd`, `11th`, `22nd` and so on.
fn ordinal(number: usize) -> String {
    let suffix = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{suffix}")
}

/// `a`, `a and b`, or `a, b and c` (localized conjunction).
fn listed(names: &[&str], lang: Lang) -> String {
    let and = lang.pick("and", "et", "y");
    match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
    }
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// An event's name with its separators as spaces: `task_done` reads as
/// `task done`.
fn spaced(name: &str) -> String {
    name.replace(['_', '-', '.'], " ")
}

#[cfg(test)]
mod tests {
    use super::words;

    /// What a scheduled run's message says: words, never the pattern.
    #[test]
    fn a_schedule_never_reads_as_its_pattern() {
        use super::{Lang, schedule_in};
        for (pattern, lang, words) in [
            ("30 8 * * 1-5", Lang::En, "Weekdays at 8:30"),
            ("30 8 * * 1-5", Lang::Fr, "En semaine à 8:30"),
            ("30 8 * * 1-5", Lang::Es, "Entre semana a las 8:30"),
            ("5,17 3-9 * * 2", Lang::En, "On a schedule"),
            ("5,17 3-9 * * 2", Lang::Fr, "Planifié"),
            ("5,17 3-9 * * 2", Lang::Es, "Programado"),
        ] {
            assert_eq!(schedule_in(pattern, lang), words);
        }
    }

    #[test]
    fn the_meeting_event_reads_as_a_meeting_ending() {
        assert_eq!(words("event transcription.finished"), "When a meeting ends");
        assert_eq!(words("event tasks.task_done"), "When Tasks: task done");
        assert_eq!(
            super::words_in("event transcription.finished", super::Lang::Fr),
            "À la fin d'une réunion"
        );
        assert_eq!(
            super::words_in("event transcription.finished", super::Lang::Es),
            "Cuando termina una reunión"
        );
        assert_eq!(
            super::words_in("schedule 30 8 * * 1-5", super::Lang::Fr),
            "En semaine à 8:30"
        );
        assert_eq!(
            super::words_in("schedule 30 8 * * 1-5", super::Lang::Es),
            "Entre semana a las 8:30"
        );
        assert_eq!(
            super::words_in("schedule 0 9 1 * *", super::Lang::Fr),
            "Le 1er de chaque mois à 9:00"
        );
        assert_eq!(
            super::words_in("schedule 0 8 1 1 *", super::Lang::Es),
            "Cada 1 de enero a las 8:00"
        );
    }

    #[test]
    fn common_schedules_read_as_plain_words() {
        for (trigger, said) in [
            ("schedule 30 8 * * 1-5", "Weekdays at 8:30"),
            ("schedule 30 8 * * MON-FRI", "Weekdays at 8:30"),
            ("schedule 0 9 * * 1", "Every Monday at 9:00"),
            ("schedule 0 9 * * mon", "Every Monday at 9:00"),
            ("schedule 0 18 * * *", "Every day at 18:00"),
            ("schedule 0 10 * * 0,6", "Weekends at 10:00"),
            ("schedule 0 10 * * 7", "Every Sunday at 10:00"),
            (
                "schedule 0 17 * * 1,3,5",
                "Every Monday, Wednesday and Friday at 17:00",
            ),
            (
                "schedule 15 7 * * 2,4",
                "Every Tuesday and Thursday at 7:15",
            ),
            ("schedule 0 9 1 * *", "On the 1st of each month at 9:00"),
            ("schedule 0 9 22 * *", "On the 22nd of each month at 9:00"),
            ("schedule 0 8 1 1 *", "Every January 1 at 8:00"),
            ("schedule */15 * * * *", "Every 15 minutes"),
            ("schedule 0 * * * *", "Every hour"),
            ("schedule 30 * * * *", "Every hour at :30"),
            ("schedule 0 */2 * * *", "Every 2 hours"),
            ("schedule @daily", "Every day at 0:00"),
            ("schedule @weekly", "Every Sunday at 0:00"),
            ("schedule @hourly", "Every hour"),
        ] {
            assert_eq!(words(trigger), said, "{trigger}");
        }
    }

    #[test]
    fn a_schedule_noura_cant_phrase_stays_readable() {
        assert_eq!(words("schedule 0 9 1-7 * 1"), "On a schedule: 0 9 1-7 * 1");
        assert_eq!(
            words("schedule 0,30 9-17 * * 1-5"),
            "On a schedule: 0,30 9-17 * * 1-5"
        );
        assert_eq!(words("whenever"), "whenever");
    }
}
