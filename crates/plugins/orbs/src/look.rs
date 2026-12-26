//! How an Orb looks and reads: its avatar, the dot that says how it
//! stands, its efforts' names, and how long ago a run started.

use plugin_sdk::{
    Avatar, Color,
    ai::{self, EffortLevel, ModelLevels, Orb, OrbRunStatus, OrbState},
    clock,
    locale::{self, Lang},
};

/// The internal default Orb's ID, filtered out of the Orbs UI.
pub(crate) const DEFAULT_ORB: &str = "orb_00000000000000000000000000";

/// The colors an Orb without one of its own takes, by its ID, so each
/// Orb keeps its own. Yellow and gray read poorly behind white text.
const COLORS: [Color; 6] = [
    Color::Blue,
    Color::Purple,
    Color::Green,
    Color::Orange,
    Color::Red,
    Color::Brown,
];

/// Custom Orbs only, excluding the internal default Orb handle.
pub(crate) fn custom_orbs() -> Result<Vec<Orb>, plugin_sdk::Error> {
    ai::orbs().map(|orbs| {
        orbs.into_iter()
            .filter(|orb| orb.id != DEFAULT_ORB)
            .collect()
    })
}

fn color_named(name: &str) -> Option<Color> {
    Some(match name {
        "red" => Color::Red,
        "orange" => Color::Orange,
        "yellow" => Color::Yellow,
        "green" => Color::Green,
        "blue" => Color::Blue,
        "purple" => Color::Purple,
        "brown" => Color::Brown,
        "gray" => Color::Gray,
        _ => return None,
    })
}

pub(crate) fn color(orb: &Orb) -> Color {
    if let Some(color) = orb.color.as_deref().and_then(color_named) {
        return color;
    }
    if orb.id == DEFAULT_ORB {
        return Color::Blue;
    }
    let sum = orb.id.bytes().fold(0u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    COLORS[usize::try_from(sum % COLORS.len() as u32).unwrap_or(0)]
}

pub(crate) fn avatar(orb: &Orb) -> Avatar {
    let text = orb.avatar.clone().filter(|text| !text.trim().is_empty());
    Avatar {
        text,
        color: Some(color(orb)),
    }
}

pub(crate) fn status(orb: &Orb, failed: bool) -> Option<(&'static str, Color)> {
    let lang = locale::lang();
    match orb.state {
        OrbState::Working => Some((lang.pick("Working", "En cours", "Trabajando"), Color::Blue)),
        OrbState::Held => Some((
            lang.pick("Waiting", "En attente", "En espera"),
            Color::Orange,
        )),
        OrbState::Paused => Some((lang.pick("Paused", "En pause", "En pausa"), Color::Gray)),
        OrbState::Problem => Some((lang.pick("Problem", "Problème", "Problema"), Color::Red)),
        OrbState::Review => Some((lang.pick("Review", "À revoir", "Revisar"), Color::Orange)),
        OrbState::Idle if failed => Some((lang.pick("Failed", "Échec", "Falló"), Color::Red)),
        OrbState::Idle => None,
    }
}

/// A level's choice ID.
pub(crate) fn level_id(level: EffortLevel) -> &'static str {
    match level {
        EffortLevel::Off => "off",
        EffortLevel::Low => "low",
        EffortLevel::Medium => "medium",
        EffortLevel::High => "high",
        EffortLevel::ExtraHigh => "xhigh",
        EffortLevel::Max => "max",
    }
}

pub(crate) fn level_label(level: EffortLevel) -> &'static str {
    let lang = locale::lang();
    match level {
        EffortLevel::Off => lang.pick("Off", "Désactivé", "Desactivado"),
        EffortLevel::Low => lang.pick("Low", "Faible", "Bajo"),
        EffortLevel::Medium => lang.pick("Medium", "Moyen", "Medio"),
        EffortLevel::High => lang.pick("High", "Élevé", "Alto"),
        EffortLevel::ExtraHigh => lang.pick("Extra high", "Très élevé", "Muy alto"),
        EffortLevel::Max => lang.pick("Max", "Max", "Máx."),
    }
}

pub(crate) fn level_named(id: &str) -> Option<EffortLevel> {
    [
        EffortLevel::Off,
        EffortLevel::Low,
        EffortLevel::Medium,
        EffortLevel::High,
        EffortLevel::ExtraHigh,
        EffortLevel::Max,
    ]
    .into_iter()
    .find(|level| level_id(*level) == id)
}

/// The level of `model` a request asks for when you chose `chosen`: that
/// one, the nearest lower one the model has, or its lowest. With none
/// chosen, the model's own default.
pub(crate) fn level_shown(model: &ModelLevels, chosen: Option<EffortLevel>) -> Option<EffortLevel> {
    let Some(chosen) = chosen else {
        return model.default_level;
    };
    let lower = model.levels.iter().rev().find(|level| **level <= chosen);
    lower.or(model.levels.first()).copied()
}

pub(crate) fn run_status(status: OrbRunStatus, quiet: bool) -> &'static str {
    let lang = locale::lang();
    match status {
        OrbRunStatus::Running => lang.pick("Running", "En cours", "En ejecución"),
        OrbRunStatus::Succeeded if quiet => {
            lang.pick("Nothing new", "Rien de nouveau", "Sin novedades")
        }
        OrbRunStatus::Succeeded => lang.pick("Done", "Terminé", "Listo"),
        OrbRunStatus::Failed => lang.pick("Failed", "Échec", "Falló"),
        OrbRunStatus::Interrupted | OrbRunStatus::Cancelled => {
            lang.pick("Stopped", "Arrêté", "Detenido")
        }
    }
}

#[cfg(test)]
pub(crate) fn ago(then: &str, now: &str) -> Option<String> {
    ago_in(then, now, Lang::En)
}

pub(crate) fn ago_in(then: &str, now: &str, lang: Lang) -> Option<String> {
    let seconds = seconds(now)? - seconds(then)?;
    let minutes = seconds.max(0) / 60;
    Some(match minutes {
        0 => lang.pick("Now", "À l'instant", "Ahora").to_owned(),
        1..=59 => match lang {
            Lang::En => format!("{minutes} min ago"),
            Lang::Fr => format!("Il y a {minutes} min"),
            Lang::Es => format!("Hace {minutes} min"),
        },
        60..=1439 => {
            let hours = minutes / 60;
            match lang {
                Lang::En => format!("{hours} h ago"),
                Lang::Fr => format!("Il y a {hours} h"),
                Lang::Es => format!("Hace {hours} h"),
            }
        }
        _ => {
            let days = minutes / 1440;
            match lang {
                Lang::En => format!("{days} d ago"),
                Lang::Fr => format!("Il y a {days} j"),
                Lang::Es => format!("Hace {days} d"),
            }
        }
    })
}

/// The line that says what started a run, with the time in it as people
/// write it: the message that starts a scheduled run has it in digits, as
/// `Weekdays at 3:00 · 2026-12-26 03:00`. Noura's `copy::start_line` words
/// the same for a run's page.
pub(crate) fn start_line(line: &str) -> String {
    start_line_in(line, &clock::today(), &locale::current())
}

fn start_line_in(line: &str, today: &str, tag: &str) -> String {
    let when = line
        .rsplit_once(" · ")
        .and_then(|(what, at)| Some((what, day_and_time(at, today, tag)?)));
    when.map_or_else(
        || line.to_owned(),
        |(what, when)| format!("{what} · {when}"),
    )
}

/// `at`, such as `2026-12-26 03:00`, as `Today at 3:00 AM`.
fn day_and_time(at: &str, today: &str, tag: &str) -> Option<String> {
    let (date, time) = at.split_once(' ')?;
    let days = |date: &str| Some(seconds(&format!("{date}T00:00:00Z"))? / 86_400);
    let offset = i32::try_from(days(date)? - days(today)?).ok()?;
    let mut parts = date.splitn(3, '-');
    let year = parts.next()?;
    let (month, day) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let (hour, minute) = time.split_once(':')?;
    let lang = Lang::from_tag(tag);
    let same_year = today.starts_with(year);
    // Only today and yesterday have a name here. The rest is a date, also
    // the day ahead, as after a trip west.
    let offset = if matches!(offset, -1 | 0) {
        offset
    } else {
        i32::MIN
    };
    let day = lang.format_relative_day(offset, 0, year.parse().ok()?, month, day, same_year);
    let time = locale::time_in(tag, hour.parse().ok()?, minute.parse().ok()?);
    let joined = match lang {
        Lang::En => "at",
        Lang::Fr => "à",
        // One o'clock is singular.
        Lang::Es if time.trim_start_matches('0').starts_with("1:") => "a la",
        Lang::Es => "a las",
    };
    Some(format!("{day} {joined} {time}"))
}

fn seconds(instant: &str) -> Option<i64> {
    let (date, time) = instant.split_once('T')?;
    let mut parts = date.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let clock = time.get(..8)?;
    let mut fields = clock.splitn(3, ':').map(str::parse::<i64>);
    let (hour, minute, second) = (
        fields.next()?.ok()?,
        fields.next()?.ok()?,
        fields.next()?.ok()?,
    );
    let zone =
        time[8..].trim_start_matches(|letter: char| letter == '.' || letter.is_ascii_digit());
    let offset = match zone {
        "Z" | "z" | "" => 0,
        zone => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (hours, minutes) = zone.get(1..)?.split_once(':')?;
            sign * (hours.parse::<i64>().ok()? * 3600 + minutes.parse::<i64>().ok()? * 60)
        }
    };
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146_097 + of_cycle - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

pub(crate) fn model_id(provider: &str, model: &str) -> String {
    serde_json::json!([provider, model]).to_string()
}

pub(crate) fn model_named(id: &str) -> Option<(String, String)> {
    let [provider, model]: [String; 2] = serde_json::from_str(id).ok()?;
    Some((provider, model))
}

/// The provider `orb` names, or your first when it names none. None when
/// the one it names isn't connected here.
pub(crate) fn provider_of(orb: &Orb, providers: &[ai::Provider]) -> Option<ai::Provider> {
    match orb.provider.as_deref() {
        Some(chosen) => providers.iter().find(|provider| provider.id == chosen),
        None => providers.first(),
    }
    .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str) -> Orb {
        Orb {
            id: id.to_owned(),
            title: "Sample".to_owned(),
            revision: String::new(),
            avatar: None,
            color: None,
            provider: None,
            model: None,
            effort: None,
            state: OrbState::Idle,
            thread: None,
            tools: Vec::new(),
            triggers: Vec::new(),
            problem: None,
        }
    }

    #[test]
    fn a_run_reads_as_how_long_ago_it_started() {
        let now = "2026-11-21T12:00:00Z";
        assert_eq!(ago("2026-11-21T11:59:30Z", now).as_deref(), Some("Now"));
        assert_eq!(
            ago("2026-11-21T11:48:00Z", now).as_deref(),
            Some("12 min ago")
        );
        assert_eq!(ago("2026-11-21T09:00:00Z", now).as_deref(), Some("3 h ago"));
        assert_eq!(ago("2026-11-17T12:00:00Z", now).as_deref(), Some("4 d ago"));
        assert_eq!(
            ago("2026-11-21T06:30:00.250-05:00", now).as_deref(),
            Some("30 min ago")
        );
        assert_eq!(ago("yesterday", now), None);
        assert_eq!(
            ago_in("2026-11-21T11:59:30Z", now, Lang::Fr).as_deref(),
            Some("À l'instant")
        );
        assert_eq!(
            ago_in("2026-11-21T11:48:00Z", now, Lang::Fr).as_deref(),
            Some("Il y a 12 min")
        );
        assert_eq!(
            ago_in("2026-11-17T12:00:00Z", now, Lang::Es).as_deref(),
            Some("Hace 4 d")
        );
    }

    #[test]
    fn what_started_a_run_says_the_day_and_the_time_as_you_write_them() {
        for (at, tag, when) in [
            ("2026-12-26 03:00", "en-US", "Today at 3:00 AM"),
            ("2026-12-25 13:05", "en-US", "Yesterday at 1:05 PM"),
            ("2026-12-21 03:00", "en-GB", "Dec 21 at 03:00"),
            ("2025-12-21 03:00", "en-US", "Dec 21, 2025 at 3:00 AM"),
            ("2026-12-27 03:00", "en-US", "Dec 27 at 3:00 AM"),
            ("2026-12-26 03:00", "fr-CA", "Aujourd'hui à 03 h 00"),
            ("2026-12-25 13:05", "fr", "Hier à 13:05"),
            ("2026-12-26 03:00", "es", "Hoy a las 03:00"),
            ("2026-12-25 13:05", "es-US", "Ayer a la 1:05 p.m."),
        ] {
            assert_eq!(
                start_line_in(&format!("Daily · {at}"), "2026-12-26", tag),
                format!("Daily · {when}")
            );
        }
        // What an event started names no time.
        for line in ["Transcription ends · Standup", "Ping · A 1:2", "Run now"] {
            assert_eq!(start_line_in(line, "2026-12-26", "en-US"), line);
        }
    }

    #[test]
    fn an_orb_s_color_follows_its_id() {
        for (id, expected) in [
            ("orb_01jd8x3k9q2m7v4c6b1n0p5r8t", Color::Green),
            ("orb_01jbcdefghjkmnpqrstvwxyz9z", Color::Purple),
            ("orb_01k00000000000000000000001", Color::Orange),
            ("orb_01kfx2m9q7r3t5v8w0y2z4a6c8", Color::Red),
            ("orb_01j0000000000000000000000a", Color::Red),
            ("orb_01hzzzzzzzzzzzzzzzzzzzzzzz", Color::Brown),
        ] {
            assert_eq!(color(&sample(id)), expected, "{id}");
        }
    }

    #[test]
    fn an_orb_s_avatar_only_sets_text_when_configured() {
        let mut orb = sample("orb_01jd8x3k9q2m7v4c6b1n0p5r8t");
        assert_eq!(avatar(&orb).text, None);
        assert_eq!(avatar(&orb).color, Some(Color::Green));

        orb.avatar = Some("📒".to_owned());
        assert_eq!(avatar(&orb).text.as_deref(), Some("📒"));

        orb.avatar = Some("   ".to_owned());
        assert_eq!(avatar(&orb).text, None);
    }

    #[test]
    fn a_model_choice_names_its_provider_and_model() {
        let id = model_id("my \"claude\"", "claude-opus-5-5");
        assert_eq!(
            model_named(&id),
            Some(("my \"claude\"".to_owned(), "claude-opus-5-5".to_owned()))
        );
        assert_eq!(model_named("claude-opus-5-5"), None);
    }
}
