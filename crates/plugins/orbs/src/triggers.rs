//! A trigger in plain words, as the Orb's side panel lists it.

use plugin_sdk::locale::{self, Lang};

const CRON_DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

const CRON_MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

pub(crate) fn words(trigger: &str) -> String {
    words_in(trigger, locale::lang())
}

pub(crate) fn words_in(trigger: &str, lang: Lang) -> String {
    let trigger = trigger.trim();
    if let Some(event) = trigger.strip_prefix("event ") {
        return event_words(event.trim(), lang);
    }
    if let Some(pattern) = trigger.strip_prefix("schedule ") {
        let pattern = pattern.trim();
        return schedule_words(pattern, lang).unwrap_or_else(|| match lang {
            Lang::En => format!("On a schedule: {pattern}"),
            Lang::Fr => format!("Planifié : {pattern}"),
            Lang::Es => format!("Programado: {pattern}"),
        });
    }
    trigger.to_owned()
}

fn event_words(event: &str, lang: Lang) -> String {
    if event == "transcription.finished" {
        return lang
            .pick(
                "When a meeting ends",
                "À la fin d'une réunion",
                "Al terminar una reunión",
            )
            .to_owned();
    }
    match event.split_once('.') {
        Some((plugin, name)) if !plugin.is_empty() && !name.is_empty() => match lang {
            Lang::En => format!("When {}: {}", capitalized(plugin), spaced(name)),
            Lang::Fr => format!("Quand {} : {}", capitalized(plugin), spaced(name)),
            Lang::Es => format!("Cuando {}: {}", capitalized(plugin), spaced(name)),
        },
        _ => match lang {
            Lang::En => format!("When {event}"),
            Lang::Fr => format!("Quand {event}"),
            Lang::Es => format!("Cuando {event}"),
        },
    }
}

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
    if every(day) && every(month) && every(weekday) {
        if let Some(step) = minute.strip_prefix("*/").and_then(number)
            && every(hour)
        {
            return Some(match (lang, step) {
                (Lang::En, 1) => "Every minute".to_owned(),
                (Lang::En, step) => format!("Every {step} minutes"),
                (Lang::Fr, 1) => "Chaque minute".to_owned(),
                (Lang::Fr, step) => format!("Toutes les {step} minutes"),
                (Lang::Es, 1) => "Cada minuto".to_owned(),
                (Lang::Es, step) => format!("Cada {step} minutos"),
            });
        }
        if every(hour) {
            let minute = number(minute)?;
            return Some(match (lang, minute) {
                (Lang::En, 0) => "Every hour".to_owned(),
                (Lang::En, minute) => format!("Every hour at :{minute:02}"),
                (Lang::Fr, 0) => "Chaque heure".to_owned(),
                (Lang::Fr, minute) => format!("Chaque heure à :{minute:02}"),
                (Lang::Es, 0) => "Cada hora".to_owned(),
                (Lang::Es, minute) => format!("Cada hora a :{minute:02}"),
            });
        }
        if let Some(step) = hour.strip_prefix("*/").and_then(number) {
            let minute = number(minute)?;
            return Some(match (lang, step, minute) {
                (Lang::En, 1, 0) => "Every hour".to_owned(),
                (Lang::En, step, 0) => format!("Every {step} hours"),
                (Lang::En, step, minute) => format!("Every {step} hours at :{minute:02}"),
                (Lang::Fr, 1, 0) => "Chaque heure".to_owned(),
                (Lang::Fr, step, 0) => format!("Toutes les {step} heures"),
                (Lang::Fr, step, minute) => format!("Toutes les {step} heures à :{minute:02}"),
                (Lang::Es, 1, 0) => "Cada hora".to_owned(),
                (Lang::Es, step, 0) => format!("Cada {step} horas"),
                (Lang::Es, step, minute) => format!("Cada {step} horas a :{minute:02}"),
            });
        }
    }
    let time = time(minute, hour)?;
    if every(month) && every(weekday) {
        if every(day) {
            return Some(match lang {
                Lang::En => format!("Every day at {time}"),
                Lang::Fr => format!("Tous les jours à {time}"),
                Lang::Es => format!("Todos los días a las {time}"),
            });
        }
        let day = number(day).filter(|day| (1..=31).contains(day))?;
        return Some(match lang {
            Lang::En => format!("On the {} of each month at {time}", ordinal(day)),
            Lang::Fr => format!("Le {} de chaque mois à {time}", fr_ordinal(day)),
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
        let month_index = month_number(month)?;
        let formatted = lang.format_day_month(day as i8, month_index as i8);
        return Some(match lang {
            Lang::En => format!(
                "Every {} {day} at {time}",
                lang.month_name(month_index as i8)
            ),
            Lang::Fr => format!("Chaque {formatted} à {time}"),
            Lang::Es => format!("Cada {formatted} a las {time}"),
        });
    }
    None
}

fn time(minute: &str, hour: &str) -> Option<String> {
    let minute = number(minute).filter(|minute| *minute < 60)?;
    let hour = number(hour).filter(|hour| *hour < 24)?;
    Some(format!("{hour}:{minute:02}"))
}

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
            .pick("Every day", "Tous les jours", "Todos los días")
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

fn weekday(text: &str) -> Option<usize> {
    if let Some(day) = number(text) {
        return (day <= 7).then_some(day % 7);
    }
    let prefix = text.get(..3)?;
    CRON_DAYS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(prefix))
}

fn month_number(text: &str) -> Option<usize> {
    if let Some(month) = number(text) {
        return (1..=12).contains(&month).then_some(month);
    }
    let prefix = text.get(..3)?;
    CRON_MONTHS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(prefix))
        .map(|index| index + 1)
}

fn number(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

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

fn fr_ordinal(number: usize) -> String {
    if number == 1 {
        "1er".to_owned()
    } else {
        number.to_string()
    }
}

fn listed(names: &[&str], lang: Lang) -> String {
    match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [rest @ .., last] => {
            let and = lang.pick("and", "et", "y");
            format!("{} {and} {last}", rest.join(", "))
        }
    }
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn spaced(name: &str) -> String {
    name.replace(['_', '-', '.'], " ")
}

#[cfg(test)]
mod tests {
    use super::{Lang, words, words_in};

    #[test]
    fn common_schedules_and_events_read_in_plain_words() {
        assert_eq!(words("event transcription.finished"), "When a meeting ends");
        assert_eq!(words("schedule 30 8 * * 1-5"), "Weekdays at 8:30");
        assert_eq!(words("schedule 0 9 * * 1"), "Every Monday at 9:00");
        assert_eq!(words("schedule @daily"), "Every day at 0:00");
        assert_eq!(words("whenever"), "whenever");

        assert_eq!(
            words_in("event transcription.finished", Lang::Fr),
            "À la fin d'une réunion"
        );
        assert_eq!(
            words_in("schedule 30 8 * * 1-5", Lang::Fr),
            "En semaine à 8:30"
        );
        assert_eq!(
            words_in("schedule 0 9 * * 1", Lang::Fr),
            "Chaque lundi à 9:00"
        );
        assert_eq!(
            words_in("schedule 0 9 * * 1", Lang::Es),
            "Cada lunes a las 9:00"
        );
        assert_eq!(
            words_in("schedule @daily", Lang::Es),
            "Todos los días a las 0:00"
        );
    }
}
