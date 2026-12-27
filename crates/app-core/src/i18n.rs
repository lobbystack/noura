//! The app's display languages and BCP 47 tag matching: English, French, and
//! Spanish. Kept free of external dependencies so `app-ui`, `apps/desktop`,
//! and `mobile-ffi` can share [`Lang`] directly.

use crate::LanguageChoice;

pub mod messages;

/// A display language supported by Noura.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    /// English.
    #[default]
    En,
    /// French.
    Fr,
    /// Spanish.
    Es,
}

impl Lang {
    /// Every supported language, in switcher order.
    pub const ALL: [Self; 3] = [Self::En, Self::Fr, Self::Es];

    /// The lowercase two-letter code (`"en"`, `"fr"`, `"es"`).
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::Es => "es",
        }
    }

    /// The language a two-letter code names.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::En),
            "fr" => Some(Self::Fr),
            "es" => Some(Self::Es),
            _ => None,
        }
    }

    /// The language a BCP 47 or POSIX locale tag starts with (such as
    /// `"fr-CA"`, `"fr_FR"`, `"es-MX"`, or `"es-419"`), defaulting to
    /// [`Lang::En`].
    pub fn from_tag(tag: &str) -> Self {
        let tag = tag.trim().to_ascii_lowercase();
        if tag == "fr" || tag.starts_with("fr-") || tag.starts_with("fr_") {
            Self::Fr
        } else if tag == "es" || tag.starts_with("es-") || tag.starts_with("es_") {
            Self::Es
        } else {
            Self::En
        }
    }

    /// Picks `en`, `fr`, or `es` for this language.
    pub fn pick<'a>(self, en: &'a str, fr: &'a str, es: &'a str) -> &'a str {
        match self {
            Self::En => en,
            Self::Fr => fr,
            Self::Es => es,
        }
    }

    /// The language's name in itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Fr => "Français",
            Self::Es => "Español",
        }
    }

    /// Full month name for `month` in `1..=12`.
    pub fn month_name(self, month: i8) -> &'static str {
        const EN: [&str; 12] = [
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
        const FR: [&str; 12] = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        const ES: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        let index = usize::try_from(month.saturating_sub(1))
            .unwrap_or(0)
            .min(11);
        match self {
            Self::En => EN[index],
            Self::Fr => FR[index],
            Self::Es => ES[index],
        }
    }

    /// Capitalized month name for headings (`"January"`, `"Janvier"`, `"Enero"`).
    pub fn month_heading(self, month: i8) -> String {
        capitalize(self.month_name(month))
    }

    /// Abbreviated month name for `month` in `1..=12`.
    pub fn short_month_name(self, month: i8) -> &'static str {
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const FR: [&str; 12] = [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juill.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ];
        const ES: [&str; 12] = [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ];
        let index = usize::try_from(month.saturating_sub(1))
            .unwrap_or(0)
            .min(11);
        match self {
            Self::En => EN[index],
            Self::Fr => FR[index],
            Self::Es => ES[index],
        }
    }

    /// Weekday name with `0 = Monday ..= 6 = Sunday`.
    pub fn weekday_name(self, monday_zero: usize) -> &'static str {
        const EN: [&str; 7] = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        const FR: [&str; 7] = [
            "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
        ];
        const ES: [&str; 7] = [
            "lunes",
            "martes",
            "miércoles",
            "jueves",
            "viernes",
            "sábado",
            "domingo",
        ];
        let index = monday_zero.min(6);
        match self {
            Self::En => EN[index],
            Self::Fr => FR[index],
            Self::Es => ES[index],
        }
    }

    /// Abbreviated weekday name with `0 = Monday ..= 6 = Sunday`.
    pub fn short_weekday_name(self, monday_zero: usize) -> &'static str {
        const EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        const FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
        const ES: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
        let index = monday_zero.min(6);
        match self {
            Self::En => EN[index],
            Self::Fr => FR[index],
            Self::Es => ES[index],
        }
    }

    /// Weekday name with `0 = Sunday ..= 6 = Saturday`.
    pub fn sunday_weekday_name(self, sunday_zero: usize) -> &'static str {
        let monday_zero = (sunday_zero + 6) % 7;
        self.weekday_name(monday_zero)
    }

    /// Formats a day and month (`"3 December"`, `"3 décembre"`, `"3 de diciembre"`).
    pub fn format_day_month(self, day: i8, month: i8) -> String {
        let month = self.month_name(month);
        match self {
            Self::En => format!("{day} {month}"),
            Self::Fr => {
                if day == 1 {
                    format!("1er {month}")
                } else {
                    format!("{day} {month}")
                }
            }
            Self::Es => format!("{day} de {month}"),
        }
    }

    /// Formats a day, month, and year (`"3 December 2027"`, `"3 décembre 2027"`, `"3 de diciembre de 2027"`).
    pub fn format_day_month_year(self, day: i8, month: i8, year: i16) -> String {
        let month = self.month_name(month);
        match self {
            Self::En => format!("{day} {month} {year}"),
            Self::Fr => {
                if day == 1 {
                    format!("1er {month} {year}")
                } else {
                    format!("{day} {month} {year}")
                }
            }
            Self::Es => format!("{day} de {month} de {year}"),
        }
    }

    /// Formats a long date (`"February 26, 2027"`, `"26 février 2027"`, `"26 de febrero de 2027"`).
    pub fn format_long_date(self, year: i16, month: i8, day: i8) -> String {
        match self {
            Self::En => format!("{} {day}, {year}", self.month_name(month)),
            Self::Fr | Self::Es => self.format_day_month_year(day, month, year),
        }
    }

    /// Formats a short date without year (`"Feb 26"`, `"26 févr."`, `"26 feb"`).
    pub fn format_short_date(self, month: i8, day: i8) -> String {
        let short = self.short_month_name(month);
        match self {
            Self::En => format!("{short} {day}"),
            Self::Fr | Self::Es => format!("{day} {short}"),
        }
    }

    /// Formats a short date with year (`"Feb 26, 2027"`, `"26 févr. 2027"`, `"26 feb 2027"`).
    pub fn format_short_date_year(self, year: i16, month: i8, day: i8) -> String {
        let short = self.short_month_name(month);
        match self {
            Self::En => format!("{short} {day}, {year}"),
            Self::Fr | Self::Es => format!("{day} {short} {year}"),
        }
    }

    /// `"Go to <page>"` in this language, with French article contractions
    /// for built-in pages (`"Calendrier"` -> `"Aller au Calendrier"`,
    /// `"Tâches"` -> `"Aller aux Tâches"`).
    pub fn go_to_page(self, page_title: &str) -> String {
        match self {
            Lang::En => format!("Go to {page_title}"),
            Lang::Fr => match page_title {
                "Calendrier" | "Chat" | "Graphe" => format!("Aller au {page_title}"),
                "Fichiers" | "Tâches" | "Projets" | "Orbs" => format!("Aller aux {page_title}"),
                "Transcription" | "Dictée" => format!("Aller à la {page_title}"),
                _ => format!("Aller à {page_title}"),
            },
            Lang::Es => format!("Ir a {page_title}"),
        }
    }
}

/// Formats the text of the language `$lang`, given as English, French and
/// Spanish format strings that share the same arguments.
#[macro_export]
macro_rules! format_in {
    ($lang:expr, $en:literal, $fr:literal, $es:literal $(, $argument:expr)* $(,)?) => {
        match $lang {
            $crate::i18n::Lang::En => format!($en $(, $argument)*),
            $crate::i18n::Lang::Fr => format!($fr $(, $argument)*),
            $crate::i18n::Lang::Es => format!($es $(, $argument)*),
        }
    };
}

/// French preposition `de` with elision before a vowel or silent `h`:
/// `"Orbs"` -> `"d'Orbs"`, `"Projets"` -> `"de Projets"`.
pub fn fr_de(word: &str) -> String {
    let elides = word.chars().next().is_some_and(|ch| {
        matches!(
            ch.to_lowercase().next(),
            Some(
                'a' | 'à'
                    | 'â'
                    | 'ä'
                    | 'e'
                    | 'é'
                    | 'è'
                    | 'ê'
                    | 'ë'
                    | 'i'
                    | 'î'
                    | 'ï'
                    | 'o'
                    | 'ô'
                    | 'ö'
                    | 'u'
                    | 'ù'
                    | 'û'
                    | 'ü'
                    | 'y'
                    | 'ÿ'
                    | 'æ'
                    | 'œ'
                    | 'h'
            )
        )
    });
    if elides {
        format!("d'{word}")
    } else {
        format!("de {word}")
    }
}

/// Capitalizes the first Unicode scalar value of `text`.
pub(crate) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The active locale tag for a saved `choice` and the device's `system`
/// locale: the explicit code (`"en"`, `"fr"`, or `"es"`) when chosen,
/// otherwise the system tag, falling back to `"en-US"`.
pub fn effective_locale(choice: LanguageChoice, system: Option<&str>) -> String {
    match choice {
        LanguageChoice::System => system
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .unwrap_or("en-US")
            .to_owned(),
        LanguageChoice::En => Lang::En.code().to_owned(),
        LanguageChoice::Fr => Lang::Fr.code().to_owned(),
        LanguageChoice::Es => Lang::Es.code().to_owned(),
    }
}

/// `hour` and `minute` as people who use the locale `tag` write a time:
/// `1:05 PM` in the United States, `13 h 05` in Quebec and `13:05` in
/// France. A language without a region reads as its largest one. The
/// plugins' `plugin_sdk::locale::time_in` writes the same.
pub fn time_in(tag: &str, hour: i8, minute: i8) -> String {
    let mut parts = tag.trim().split(['-', '_', '.', '@']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let region = parts
        .find(|part| part.len() == 2 || (part.len() == 3 && part.parse::<u16>().is_ok()))
        .unwrap_or_default()
        .to_ascii_uppercase();
    // What follows a time before and after noon, where a clock has 12
    // hours.
    let halves = match (language.as_str(), region.as_str()) {
        ("en", "GB" | "IE" | "ZA" | "FR" | "DE" | "CH") => None,
        ("en", "CA") => Some(("a.m.", "p.m.")),
        ("en", "AU" | "NZ" | "IN" | "SG") => Some(("am", "pm")),
        ("en", _) => Some(("AM", "PM")),
        ("es", "" | "ES") => None,
        ("es", "MX" | "US" | "CU" | "419") => Some(("a.m.", "p.m.")),
        ("es", _) => Some(("a. m.", "p. m.")),
        _ => None,
    };
    match (halves, language.as_str(), region.as_str()) {
        (Some((before, after)), ..) => {
            let half = if hour < 12 { before } else { after };
            let hour = if hour % 12 == 0 { 12 } else { hour % 12 };
            // Mexico alone writes the hour in two digits there.
            if (language.as_str(), region.as_str()) == ("es", "MX") {
                format!("{hour:02}:{minute:02} {half}")
            } else {
                format!("{hour}:{minute:02} {half}")
            }
        }
        (None, "fr", "CA") => format!("{hour:02} h {minute:02}"),
        _ => format!("{hour:02}:{minute:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_code_and_code_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("de"), None);
        assert_eq!(Lang::from_code("FR"), None);
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn from_tag_matches_regional_and_underscore_tags() {
        assert_eq!(Lang::from_tag("fr"), Lang::Fr);
        assert_eq!(Lang::from_tag("fr-CA"), Lang::Fr);
        assert_eq!(Lang::from_tag(" fr_FR "), Lang::Fr);
        assert_eq!(Lang::from_tag("FR-BE"), Lang::Fr);
        assert_eq!(Lang::from_tag("es"), Lang::Es);
        assert_eq!(Lang::from_tag("es-MX"), Lang::Es);
        assert_eq!(Lang::from_tag("es-419"), Lang::Es);
        assert_eq!(Lang::from_tag("ES_ES"), Lang::Es);
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("de-DE"), Lang::En);
        assert_eq!(Lang::from_tag("fra-CA"), Lang::En);
        assert_eq!(Lang::from_tag(""), Lang::En);
    }

    #[test]
    fn pick_and_native_name() {
        assert_eq!(Lang::En.pick("a", "b", "c"), "a");
        assert_eq!(Lang::Fr.pick("a", "b", "c"), "b");
        assert_eq!(Lang::Es.pick("a", "b", "c"), "c");
        assert_eq!(Lang::En.native_name(), "English");
        assert_eq!(Lang::Fr.native_name(), "Français");
        assert_eq!(Lang::Es.native_name(), "Español");
    }

    #[test]
    fn effective_locale_respects_override_and_fallback() {
        assert_eq!(
            effective_locale(LanguageChoice::System, Some("fr-CA")),
            "fr-CA"
        );
        assert_eq!(
            effective_locale(LanguageChoice::System, Some("   ")),
            "en-US"
        );
        assert_eq!(effective_locale(LanguageChoice::System, None), "en-US");
        assert_eq!(effective_locale(LanguageChoice::En, Some("fr-CA")), "en");
        assert_eq!(effective_locale(LanguageChoice::Fr, Some("en-US")), "fr");
        assert_eq!(effective_locale(LanguageChoice::Es, None), "es");
    }

    #[test]
    fn localized_dates_and_weekdays() {
        assert_eq!(Lang::En.format_long_date(2027, 2, 26), "February 26, 2027");
        assert_eq!(Lang::Fr.format_long_date(2027, 2, 26), "26 février 2027");
        assert_eq!(Lang::Fr.format_long_date(2027, 2, 1), "1er février 2027");
        assert_eq!(
            Lang::Es.format_long_date(2027, 2, 26),
            "26 de febrero de 2027"
        );
        assert_eq!(Lang::En.format_short_date(2, 26), "Feb 26");
        assert_eq!(Lang::Fr.format_short_date(2, 26), "26 févr.");
        assert_eq!(Lang::Es.format_short_date(2, 26), "26 feb");
        assert_eq!(Lang::En.weekday_name(0), "Monday");
        assert_eq!(Lang::Fr.weekday_name(0), "lundi");
        assert_eq!(Lang::Es.weekday_name(0), "lunes");
        assert_eq!(Lang::Fr.month_heading(2), "Février");
        assert_eq!(Lang::Es.month_heading(2), "Febrero");
    }

    #[test]
    fn french_elision_and_page_contractions() {
        assert_eq!(fr_de("Orbs"), "d'Orbs");
        assert_eq!(fr_de("Agenda"), "d'Agenda");
        assert_eq!(fr_de("Événements"), "d'Événements");
        assert_eq!(fr_de("Projets"), "de Projets");
        assert_eq!(fr_de("Tâches"), "de Tâches");
        assert_eq!(fr_de("Calendrier"), "de Calendrier");
        assert_eq!(Lang::En.go_to_page("Calendar"), "Go to Calendar");
        assert_eq!(Lang::Fr.go_to_page("Calendrier"), "Aller au Calendrier");
        assert_eq!(Lang::Fr.go_to_page("Chat"), "Aller au Chat");
        assert_eq!(Lang::Fr.go_to_page("Graphe"), "Aller au Graphe");
        assert_eq!(Lang::Fr.go_to_page("Fichiers"), "Aller aux Fichiers");
        assert_eq!(Lang::Fr.go_to_page("Tâches"), "Aller aux Tâches");
        assert_eq!(Lang::Fr.go_to_page("Projets"), "Aller aux Projets");
        assert_eq!(Lang::Fr.go_to_page("Orbs"), "Aller aux Orbs");
        assert_eq!(
            Lang::Fr.go_to_page("Transcription"),
            "Aller à la Transcription"
        );
        assert_eq!(Lang::Fr.go_to_page("Hello"), "Aller à Hello");
        assert_eq!(Lang::Es.go_to_page("Calendario"), "Ir a Calendario");
    }
}
