//! What the page says, in Noura's display languages.

use plugin_sdk::locale::Lang;

use crate::picture::{NO_LINKS, NOT_CREATED, OTHER_FILES};

#[derive(Clone, Copy)]
pub(crate) struct Words(pub(crate) Lang);

impl Words {
    pub(crate) fn title(self) -> &'static str {
        self.0.pick("Graph", "Graphe", "Grafo")
    }

    pub(crate) fn empty(self) -> &'static str {
        self.0
            .pick("No files yet", "Aucun fichier", "Aún no hay archivos")
    }

    pub(crate) fn empty_detail(self) -> &'static str {
        self.0.pick(
            "Create a note to start your graph.",
            "Créez une note pour commencer votre graphe.",
            "Crea una nota para empezar tu grafo.",
        )
    }

    pub(crate) fn no_links_hint(self) -> &'static str {
        self.0.pick(
            "Type [[ in a note to link it to another file.",
            "Tapez [[ dans une note pour la relier à un autre fichier.",
            "Escribe [[ en una nota para enlazarla con otro archivo.",
        )
    }

    pub(crate) fn cut(self, files: usize) -> String {
        let count = grouped(files, self.0.pick(",", "\u{202f}", "."));
        match self.0 {
            Lang::En => format!("Showing the {count} files with the most links."),
            Lang::Fr => format!("Affiche les {count} fichiers qui ont le plus de liens."),
            Lang::Es => format!("Muestra los {count} archivos con más enlaces."),
        }
    }

    pub(crate) fn failed(self) -> &'static str {
        self.0.pick(
            "Couldn\u{2019}t draw the graph",
            "Impossible de dessiner le graphe",
            "No se pudo dibujar el grafo",
        )
    }

    pub(crate) fn retry(self) -> &'static str {
        self.0.pick("Try again", "Réessayer", "Reintentar")
    }

    /// A kind's name in the legend: an object type's own in the plural, as
    /// Calendar names it.
    pub(crate) fn kind(self, kind: &str) -> String {
        let name = match kind {
            "note" => self.0.pick("Notes", "Notes", "Notas"),
            "task" => self.0.pick("Tasks", "Tâches", "Tareas"),
            "project" => self.0.pick("Projects", "Projets", "Proyectos"),
            "event" => self.0.pick("Events", "Événements", "Eventos"),
            "transcription" => self.0.pick("Meetings", "Réunions", "Reuniones"),
            "calendar" => self.0.pick("Calendars", "Calendriers", "Calendarios"),
            "transcript" => self
                .0
                .pick("Transcripts", "Transcriptions", "Transcripciones"),
            OTHER_FILES => self
                .0
                .pick("Other files", "Autres fichiers", "Otros archivos"),
            NOT_CREATED => self
                .0
                .pick("Not created yet", "Pas encore créés", "Aún sin crear"),
            NO_LINKS => self.0.pick("No links", "Sans lien", "Sin enlaces"),
            other => {
                let mut letters = other.chars();
                return letters.next().map_or_else(String::new, |first| {
                    format!("{}{}s", first.to_uppercase(), letters.as_str()).replace('-', " ")
                });
            }
        };
        name.to_owned()
    }
}

/// `number` with `gap` between each group of three digits.
fn grouped(number: usize, gap: &str) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (place, digit) in digits.char_indices() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            grouped.push_str(gap);
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_reads_as_each_language_writes_it() {
        assert!(Words(Lang::En).cut(50_000).contains("50,000"));
        assert!(Words(Lang::Fr).cut(50_000).contains("50\u{202f}000"));
        assert!(Words(Lang::Es).cut(50_000).contains("50.000"));
        assert_eq!(grouped(999, ","), "999");
        assert_eq!(grouped(1_234_567, ","), "1,234,567");
    }

    #[test]
    fn a_type_noura_doesnt_know_takes_its_folders_name() {
        assert_eq!(Words(Lang::En).kind("book-review"), "Book reviews");
    }

    #[test]
    fn each_type_noura_makes_has_its_name_in_each_language() {
        let named = |kind| [Lang::En, Lang::Fr, Lang::Es].map(|lang| Words(lang).kind(kind));
        assert_eq!(
            named("calendar"),
            ["Calendars", "Calendriers", "Calendarios"]
        );
        assert_eq!(
            named("transcript"),
            ["Transcripts", "Transcriptions", "Transcripciones"]
        );
    }
}
