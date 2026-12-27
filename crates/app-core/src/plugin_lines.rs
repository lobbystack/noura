//! What each plugin Noura makes says about itself: the welcome dialog and
//! Settings > Plugins say the same on every device.

use crate::i18n::Lang;

/// What the plugin `id` does for you, in a few words, when Noura makes it.
pub fn plugin_line(id: &str, lang: Lang) -> Option<&'static str> {
    Some(match id {
        "tasks" => lang.pick(
            "To-dos with due dates",
            "Vos choses à faire, avec leurs échéances",
            "Tus pendientes, con fecha límite",
        ),
        "projects" => lang.pick(
            "Boards that show what’s left to do",
            "Des tableaux pour voir ce qu’il reste à faire",
            "Tableros para ver lo que falta por hacer",
        ),
        "calendar" => lang.pick(
            "Events by month, week or day",
            "Vos événements par mois, semaine ou jour",
            "Tus eventos por mes, semana o día",
        ),
        "graph" => lang.pick(
            "See how your notes connect",
            "Voyez les liens entre vos notes",
            "Mira cómo se conectan tus notas",
        ),
        "dictation" => lang.pick(
            "Talk instead of typing, in any app",
            "Parlez au lieu de taper, dans toute application",
            "Habla en vez de escribir, en cualquier aplicación",
        ),
        "transcription" => lang.pick(
            "Your meetings in writing",
            "Vos réunions mises par écrit",
            "Tus reuniones por escrito",
        ),
        "chat" => lang.pick(
            "Answers to questions about your notes",
            "Des réponses à vos questions sur vos notes",
            "Respuestas a preguntas sobre tus notas",
        ),
        "orbs" => lang.pick(
            "AI helpers that work on a schedule",
            "Des assistants IA qui suivent un horaire",
            "Asistentes de IA que siguen un horario",
        ),
        _ => return None,
    })
}

/// Whether the plugin `id` sends your content to an AI provider, in words,
/// when it does.
pub fn plugin_sends(id: &str, lang: Lang) -> Option<&'static str> {
    match id {
        "transcription" => Some(lang.pick(
            "Sends text to your AI provider, if you connect one",
            "Envoie le texte au fournisseur d’IA, s’il y en a un",
            "Envía el texto al proveedor de IA, si tienes uno",
        )),
        "chat" | "orbs" => Some(lang.pick(
            "Sends content to the AI provider you choose",
            "Envoie du contenu au fournisseur d’IA choisi",
            "Envía contenido al proveedor de IA que elijas",
        )),
        _ => None,
    }
}
