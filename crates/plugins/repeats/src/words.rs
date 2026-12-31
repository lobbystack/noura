//! How a rule reads in English, French and Spanish.

use jiff::{civil::Date, civil::Weekday};
use plugin_sdk::locale::Lang;

use crate::{
    End, Every, Rule,
    plain::{On, Plain},
    when::When,
};

const WORKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

/// What a rule Noura can follow but has no words for reads as.
pub fn custom(lang: Lang) -> &'static str {
    lang.pick("Custom", "Personnalisé", "Personalizado")
}

/// `rule` in words, for a series that starts on `start`, with its end.
/// `from_done` says it counts from the day someone completes it.
pub fn rule(rule: &Rule, start: &When, from_done: bool, lang: Lang) -> String {
    let words = match Plain::of(rule) {
        Some(plain) if from_done => after_done(&plain, lang),
        Some(plain) => plain_words(&plain, start.day(), lang),
        None => custom(lang).to_owned(),
    };
    match end(rule, start, lang) {
        Some(end) => format!("{words}, {end}"),
        None => words,
    }
}

fn end(rule: &Rule, start: &When, lang: Lang) -> Option<String> {
    match rule.end {
        End::Never => None,
        // The last day on the series' own clock. In UTC an evening is
        // already the next day.
        End::Day(_) | End::At(_) => rule.last_day(start).map(|day| {
            let day = lang.format_short_date_year(day.year(), day.month(), day.day());
            match lang {
                Lang::En => format!("until {day}"),
                Lang::Fr => format!("jusqu'au {day}"),
                Lang::Es => format!("hasta el {day}"),
            }
        }),
        End::Count(1) => Some(lang.pick("once", "une fois", "una vez").to_owned()),
        End::Count(count) => Some(times(count, lang)),
    }
}

/// "1 time", "10 times".
pub fn times(count: u32, lang: Lang) -> String {
    match (lang, count) {
        (Lang::En, 1) => "1 time".to_owned(),
        (Lang::Es, 1) => "1 vez".to_owned(),
        (Lang::En, count) => format!("{count} times"),
        (Lang::Fr, count) => format!("{count} fois"),
        (Lang::Es, count) => format!("{count} veces"),
    }
}

/// "week", or "weeks" unless it's `one`.
pub fn unit(every: Every, one: bool, lang: Lang) -> &'static str {
    match (every, one) {
        (Every::Day, true) => lang.pick("day", "jour", "día"),
        (Every::Day, false) => lang.pick("days", "jours", "días"),
        (Every::Week, true) => lang.pick("week", "semaine", "semana"),
        (Every::Week, false) => lang.pick("weeks", "semaines", "semanas"),
        (Every::Month, true) => lang.pick("month", "mois", "mes"),
        (Every::Month, false) => lang.pick("months", "mois", "meses"),
        (Every::Year, true) => lang.pick("year", "an", "año"),
        (Every::Year, false) => lang.pick("years", "ans", "años"),
    }
}

/// "on the 23rd", "le 23", "el 23".
pub fn on_date(day: i8, lang: Lang) -> String {
    on(&month_day(day, lang), lang)
}

/// "on the second Tuesday", "le deuxième mardi", "el segundo martes".
pub fn on_nth(which: i8, day: Weekday, lang: Lang) -> String {
    on(&nth(which, day, lang), lang)
}

/// `day` with its article, after what it says how often.
fn on(day: &str, lang: Lang) -> String {
    match lang {
        Lang::En => format!("on {day}"),
        Lang::Fr | Lang::Es => day.to_owned(),
    }
}

fn after_done(plain: &Plain, lang: Lang) -> String {
    let n = plain.interval;
    let unit = unit(plain.every, n == 1, lang);
    match lang {
        Lang::En => format!("{n} {unit} after completion"),
        Lang::Fr => format!("{n} {unit} après l'avoir terminée"),
        Lang::Es => format!("{n} {unit} después de completarla"),
    }
}

fn plain_words(plain: &Plain, start: Date, lang: Lang) -> String {
    let n = plain.interval;
    let on = match &plain.on {
        On::Start => Plain::on_day(plain.every, n, start).on,
        on => on.clone(),
    };
    match on {
        On::Each | On::Start => days(n, lang),
        On::Weekdays(days) => weeks(n, &days, lang),
        On::MonthDay(day) => months(n, &month_day(day, lang), lang),
        On::Nth(which, day) => months(n, &nth(which, day, lang), lang),
        On::YearDay(month, day) => years(n, &year_day(month, day, lang), lang),
        On::YearNth(month, which, day) => {
            let day = nth(which, day, lang);
            let month_name = lang.month_name(month);
            let on = match lang {
                Lang::En => format!("{day} of {month_name}"),
                Lang::Fr => format!("{day} {}", of_month_fr(month)),
                Lang::Es => format!("{day} de {month_name}"),
            };
            years(n, &on, lang)
        }
    }
}

fn days(n: u16, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => "Every day".to_owned(),
        (Lang::Fr, 1) => "Tous les jours".to_owned(),
        (Lang::Es, 1) => "Todos los días".to_owned(),
        (Lang::En, 2) => "Every other day".to_owned(),
        (Lang::Fr, 2) => "Un jour sur deux".to_owned(),
        (Lang::En, n) => format!("Every {n} days"),
        (Lang::Fr, n) => format!("Tous les {n} jours"),
        (Lang::Es, n) => format!("Cada {n} días"),
    }
}

fn weeks(n: u16, days: &[Weekday], lang: Lang) -> String {
    let name = |day: &Weekday| {
        lang.weekday_name(usize::try_from(day.to_monday_zero_offset()).unwrap_or(0))
    };
    // French adds an s to each; Spanish only to those that lack one.
    let plural = |day: &Weekday| match lang {
        Lang::En => name(day).to_owned(),
        Lang::Fr => format!("{}s", name(day)),
        Lang::Es if name(day).ends_with('s') => name(day).to_owned(),
        Lang::Es => format!("{}s", name(day)),
    };
    let plurals = |days: &[Weekday]| list(&days.iter().map(plural).collect::<Vec<_>>(), lang);
    if n == 1 && days == WORKDAYS {
        return lang
            .pick(
                "Every weekday",
                "Du lundi au vendredi",
                "De lunes a viernes",
            )
            .to_owned();
    }
    if n == 1 && days.len() == 7 {
        return self::days(1, lang);
    }
    match (lang, n, days) {
        (Lang::En, 1, days) => format!("Every {}", plurals(days)),
        (Lang::Fr, 1, days) => format!("Tous les {}", plurals(days)),
        (Lang::Es, 1, days) => format!("Todos los {}", plurals(days)),
        (Lang::En, 2, [day]) => format!("Every other {}", name(day)),
        (Lang::Fr, 2, [day]) => format!("Un {} sur deux", name(day)),
        (Lang::Es, 2, [day]) => format!("Un {} de cada dos", name(day)),
        (Lang::En, n, days) => format!("Every {n} weeks on {}", plurals(days)),
        (Lang::Fr, n, days) => {
            let days: Vec<String> = days.iter().map(|day| format!("le {}", name(day))).collect();
            format!("Toutes les {n} semaines, {}", list(&days, lang))
        }
        (Lang::Es, n, days) => {
            let days: Vec<String> = days.iter().map(|day| format!("el {}", name(day))).collect();
            format!("Cada {n} semanas, {}", list(&days, lang))
        }
    }
}

/// `on` is the day with its article, such as "the 23rd" or "le 23".
fn months(n: u16, on: &str, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => format!("Every month on {on}"),
        (Lang::Fr, 1) => format!("{} de chaque mois", capital(on)),
        (Lang::Es, 1) => format!("{} de cada mes", capital(on)),
        (Lang::En, n) => format!("Every {n} months on {on}"),
        (Lang::Fr, n) => format!("Tous les {n} mois, {on}"),
        (Lang::Es, n) => format!("Cada {n} meses, {on}"),
    }
}

fn years(n: u16, on: &str, lang: Lang) -> String {
    match (lang, n) {
        (Lang::En, 1) => format!("Every year on {on}"),
        (Lang::Fr, 1) => format!("{} de chaque année", capital(on)),
        (Lang::Es, 1) => format!("{} de cada año", capital(on)),
        (Lang::En, n) => format!("Every {n} years on {on}"),
        (Lang::Fr, n) => format!("Tous les {n} ans, {on}"),
        (Lang::Es, n) => format!("Cada {n} años, {on}"),
    }
}

/// "the 23rd", "le 23", "el 23"; the 31st is the last day of any month.
fn month_day(day: i8, lang: Lang) -> String {
    if day == 31 {
        return lang
            .pick("the last day", "le dernier jour", "el último día")
            .to_owned();
    }
    match lang {
        Lang::En => {
            let suffix = match day {
                1 | 21 => "st",
                2 | 22 => "nd",
                3 | 23 => "rd",
                _ => "th",
            };
            format!("the {day}{suffix}")
        }
        Lang::Fr if day == 1 => "le 1er".to_owned(),
        Lang::Fr => format!("le {day}"),
        Lang::Es => format!("el {day}"),
    }
}

fn year_day(month: i8, day: i8, lang: Lang) -> String {
    match lang {
        Lang::En => format!("{} {day}", lang.month_name(month)),
        Lang::Fr => format!("le {}", lang.format_day_month(day, month)),
        Lang::Es => format!("el {}", lang.format_day_month(day, month)),
    }
}

/// "the second Tuesday", "le deuxième mardi", "el segundo martes".
fn nth(which: i8, day: Weekday, lang: Lang) -> String {
    let day = lang.weekday_name(usize::try_from(day.to_monday_zero_offset()).unwrap_or(0));
    let which = match which {
        1 => lang.pick("first", "premier", "primer"),
        2 => lang.pick("second", "deuxième", "segundo"),
        3 => lang.pick("third", "troisième", "tercer"),
        4 => lang.pick("fourth", "quatrième", "cuarto"),
        _ => lang.pick("last", "dernier", "último"),
    };
    match lang {
        Lang::En => format!("the {which} {day}"),
        Lang::Fr => format!("le {which} {day}"),
        Lang::Es => format!("el {which} {day}"),
    }
}

/// "de novembre", "d'avril".
fn of_month_fr(month: i8) -> String {
    let name = Lang::Fr.month_name(month);
    if name.starts_with(['a', 'o']) {
        format!("d'{name}")
    } else {
        format!("de {name}")
    }
}

/// "a, b and c".
fn list(words: &[String], lang: Lang) -> String {
    let and = lang.pick("and", "et", "y");
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} {and} {last}", first.join(", ")),
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
