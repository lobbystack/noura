//! What each plugin Noura makes says about itself in the dialog: its name,
//! the line in its row, and its card's text. Settings > Plugins shows the
//! same icon and line.

use app_core::i18n::Lang;

use crate::{icons, preview::Clip};

/// A plugin the dialog offers.
pub(crate) struct Offer {
    pub(crate) id: &'static str,
    pub(crate) clip: Clip,
    pub(crate) icon: icons::Icon,
}

/// The plugins: the two that start on, then the others.
pub(crate) const OFFERS: [Offer; 8] = [
    offer("tasks", Clip::Tasks, icons::TASKS),
    offer("calendar", Clip::Calendar, icons::CALENDAR),
    offer("projects", Clip::Projects, icons::PROJECTS),
    offer("graph", Clip::Graph, icons::GRAPH),
    offer("dictation", Clip::Dictation, icons::MICROPHONE),
    offer("transcription", Clip::Transcription, icons::BROADCAST),
    offer("chat", Clip::Chat, icons::CHAT),
    offer("orbs", Clip::Orbs, icons::AI),
];

const fn offer(id: &'static str, clip: Clip, icon: icons::Icon) -> Offer {
    Offer { id, clip, icon }
}

/// The plugin `id`, when Noura makes it.
pub(crate) fn offer_of(id: &str) -> Option<&'static Offer> {
    static ALL: [Offer; 8] = OFFERS;
    ALL.iter().find(|offer| offer.id == id)
}

impl Offer {
    /// What it does for you, in a few words.
    pub(crate) fn line(&self, lang: Lang) -> &'static str {
        line(self.clip, lang)
    }
}

pub(super) fn name(clip: Clip, lang: Lang) -> &'static str {
    match clip {
        Clip::Tasks => lang.pick("Tasks", "Tâches", "Tareas"),
        Clip::Projects => lang.pick("Projects", "Projets", "Proyectos"),
        Clip::Calendar => lang.pick("Calendar", "Calendrier", "Calendario"),
        Clip::Graph => lang.pick("Graph", "Graphe", "Grafo"),
        Clip::Dictation => lang.pick("Dictation", "Dictée", "Dictado"),
        Clip::Transcription => lang.pick("Transcription", "Transcription", "Transcripción"),
        Clip::Chat => lang.pick("Chat", "Chat", "Chat"),
        Clip::Orbs => lang.pick("Orbs", "Orbs", "Orbs"),
    }
}

/// The name a new workspace starts with, which is also its folder's.
pub(crate) fn default_name(lang: Lang) -> &'static str {
    lang.pick("My workspace", "Mon espace", "Mi espacio")
}

fn line(clip: Clip, lang: Lang) -> &'static str {
    match clip {
        Clip::Tasks => lang.pick(
            "To-dos with due dates",
            "Vos choses à faire, avec leurs échéances",
            "Tus pendientes, con fecha límite",
        ),
        Clip::Projects => lang.pick(
            "Boards that show what’s left to do",
            "Des tableaux pour voir ce qu’il reste à faire",
            "Tableros para ver lo que falta por hacer",
        ),
        Clip::Calendar => lang.pick(
            "Events by month, week or day",
            "Vos événements par mois, semaine ou jour",
            "Tus eventos por mes, semana o día",
        ),
        Clip::Graph => lang.pick(
            "See how your notes connect",
            "Voyez les liens entre vos notes",
            "Mira cómo se conectan tus notas",
        ),
        Clip::Dictation => lang.pick(
            "Talk instead of typing, in any app",
            "Parlez au lieu de taper, dans toute application",
            "Habla en vez de escribir, en cualquier aplicación",
        ),
        Clip::Transcription => lang.pick(
            "Your meetings in writing",
            "Vos réunions mises par écrit",
            "Tus reuniones por escrito",
        ),
        Clip::Chat => lang.pick(
            "Answers to questions about your notes",
            "Des réponses à vos questions sur vos notes",
            "Respuestas a preguntas sobre tus notas",
        ),
        Clip::Orbs => lang.pick(
            "AI helpers that work on a schedule",
            "Des assistants IA qui suivent un horaire",
            "Asistentes de IA que siguen un horario",
        ),
    }
}

/// The information button's name.
pub(super) fn about_name(clip: Clip, lang: Lang) -> String {
    let name = name(clip, lang);
    match lang {
        Lang::En => format!("About {name}"),
        Lang::Fr => format!("À propos : {name}"),
        Lang::Es => format!("Acerca de {name}"),
    }
}

/// The card's text: what you do with it, which the row doesn't say.
pub(super) fn about(clip: Clip, lang: Lang) -> String {
    match clip {
        Clip::Tasks => lang.pick(
            "Give a task a due date, then check it off when it’s done.",
            "Donnez une échéance à une tâche, puis cochez-la une fois terminée.",
            "Ponle fecha límite a una tarea y márcala cuando la termines.",
        ),
        Clip::Projects => lang.pick(
            "Drag a card to the next column as the work moves along.",
            "Glissez une carte vers la colonne suivante quand le travail avance.",
            "Arrastra una tarjeta a la columna siguiente cuando el trabajo avance.",
        ),
        Clip::Calendar => lang.pick(
            "Click an event to change its day, time or calendar.",
            "Cliquez sur un événement pour changer son jour, son heure ou son calendrier.",
            "Haz clic en un evento para cambiar el día, la hora o el calendario.",
        ),
        Clip::Graph => lang.pick(
            "Click a dot to open its note.",
            "Cliquez sur un point pour ouvrir sa note.",
            "Haz clic en un punto para abrir su nota.",
        ),
        Clip::Dictation => {
            let keys = dictation_keys(lang);
            return match lang {
                Lang::En => format!("Hold {keys}, talk, then let go."),
                Lang::Fr => format!("Maintenez {keys}, parlez, puis relâchez."),
                Lang::Es => format!("Mantén {keys}, habla y suelta."),
            };
        }
        Clip::Transcription => lang.pick(
            "Press Start to record both sides of a call.",
            "Appuyez sur Démarrer pour enregistrer les deux côtés d’un appel.",
            "Pulsa Iniciar para grabar los dos lados de una llamada.",
        ),
        Clip::Chat => lang.pick(
            "Ask a question, then see which notes Chat read.",
            "Posez une question, puis voyez les notes que Chat a lues.",
            "Haz una pregunta y mira qué notas leyó Chat.",
        ),
        Clip::Orbs => lang.pick(
            "Tell an Orb what to do and when.",
            "Dites à un Orb quoi faire et quand.",
            "Dile a un Orb qué hacer y cuándo.",
        ),
    }
    .to_owned()
}

/// The dictation shortcut's default keys, as the keyboard names them.
fn dictation_keys(lang: Lang) -> &'static str {
    if cfg!(target_os = "macos") {
        lang.pick("Option+Space", "Option+Espace", "Opción+Espacio")
    } else {
        lang.pick("Ctrl+Space", "Ctrl+Espace", "Ctrl+Espacio")
    }
}
