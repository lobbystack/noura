//! English names for the language codes a model hears, for the Language
//! submenu, as Handy's `src-tauri/src/languages.rs` names them: ISO 639's
//! names through `isolang`, with the names people use where ISO's differ.

use isolang::Language;
use plugin_sdk::locale::Lang;

/// Names people use that differ from ISO 639's, such as "Modern Greek".
const OVERRIDES: &[(&str, &str)] = &[
    ("el", "Greek"),
    ("ht", "Haitian Creole"),
    ("nb", "Norwegian"),
    ("no", "Norwegian"),
    ("pa", "Punjabi"),
    ("ps", "Pashto"),
    ("yue", "Cantonese"),
];

/// The English name of `code`, an ISO 639-1 or 639-3 code, with any
/// region after it, as `en-US`. The code itself when it names nothing.
#[cfg(test)]
pub(crate) fn name(code: &str) -> String {
    name_in(code, Lang::En)
}

/// The display name of `code` in `lang`, falling back to the English ISO
/// name (or the raw code when unknown).
pub(crate) fn name_in(code: &str, lang: Lang) -> String {
    let identity = code
        .split(['-', '_'])
        .next()
        .unwrap_or(code)
        .to_ascii_lowercase();
    if lang != Lang::En
        && let Some(localized) = localized_name(&identity, lang)
    {
        return localized.to_owned();
    }
    if let Some((_, name)) = OVERRIDES.iter().find(|(known, _)| *known == identity) {
        return (*name).to_owned();
    }
    let language = match identity.len() {
        2 => Language::from_639_1(&identity),
        3 => Language::from_639_3(&identity),
        _ => None,
    };
    language.map_or(identity, |language| {
        // ISO names some languages with a qualifier after a semicolon or a
        // parenthesis, as "Spanish; Castilian".
        language
            .to_name()
            .split([';', '('])
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    })
}

fn localized_name(code: &str, lang: Lang) -> Option<&'static str> {
    Some(match code {
        "ar" => lang.pick("Arabic", "Arabe", "Árabe"),
        "ca" => lang.pick("Catalan", "Catalan", "Catalán"),
        "cs" => lang.pick("Czech", "Tchèque", "Checo"),
        "da" => lang.pick("Danish", "Danois", "Danés"),
        "de" => lang.pick("German", "Allemand", "Alemán"),
        "el" => lang.pick("Greek", "Grec", "Griego"),
        "en" => lang.pick("English", "Anglais", "Inglés"),
        "es" => lang.pick("Spanish", "Espagnol", "Español"),
        "fi" => lang.pick("Finnish", "Finnois", "Finés"),
        "fr" => lang.pick("French", "Français", "Francés"),
        "he" => lang.pick("Hebrew", "Hébreu", "Hebreo"),
        "hi" => lang.pick("Hindi", "Hindi", "Hindi"),
        "ht" => lang.pick("Haitian Creole", "Créole haïtien", "Criollo haitiano"),
        "hu" => lang.pick("Hungarian", "Hongrois", "Húngaro"),
        "id" => lang.pick("Indonesian", "Indonésien", "Indonesio"),
        "it" => lang.pick("Italian", "Italien", "Italiano"),
        "ja" => lang.pick("Japanese", "Japonais", "Japonés"),
        "ko" => lang.pick("Korean", "Coréen", "Coreano"),
        "nb" | "no" => lang.pick("Norwegian", "Norvégien", "Noruego"),
        "nl" => lang.pick("Dutch", "Néerlandais", "Neerlandés"),
        "pa" => lang.pick("Punjabi", "Pendjabi", "Punyabí"),
        "pl" => lang.pick("Polish", "Polonais", "Polaco"),
        "ps" => lang.pick("Pashto", "Pachto", "Pastún"),
        "pt" => lang.pick("Portuguese", "Portugais", "Portugués"),
        "ro" => lang.pick("Romanian", "Roumain", "Rumano"),
        "ru" => lang.pick("Russian", "Russe", "Ruso"),
        "sv" => lang.pick("Swedish", "Suédois", "Sueco"),
        "th" => lang.pick("Thai", "Thaï", "Tailandés"),
        "tr" => lang.pick("Turkish", "Turc", "Turco"),
        "uk" => lang.pick("Ukrainian", "Ukrainien", "Ucraniano"),
        "vi" => lang.pick("Vietnamese", "Vietnamien", "Vietnamita"),
        "yue" => lang.pick("Cantonese", "Cantonais", "Cantonés"),
        "zh" => lang.pick("Chinese", "Chinois", "Chino"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn codes_get_the_names_people_use() {
        assert_eq!(name("en"), "English");
        assert_eq!(name("en-US"), "English");
        assert_eq!(name("fr"), "French");
        assert_eq!(name("zh"), "Chinese");
        assert_eq!(name("es"), "Spanish");
        assert_eq!(name("el"), "Greek");
        assert_eq!(name("no"), "Norwegian");
        assert_eq!(name("yue"), "Cantonese");
        assert_eq!(name("xx"), "xx");
    }
}
