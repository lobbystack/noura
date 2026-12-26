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
    pub(super) sends: Sends,
}

/// Whether a plugin sends what it works on to an AI provider, which its
/// row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sends {
    Never,
    /// Once you connect a provider, without asking.
    WithProvider,
    /// It does nothing else.
    Always,
}

/// The plugins: the two that start on, then the others, with the ones that
/// send content last.
pub(crate) const OFFERS: [Offer; 8] = [
    offer("tasks", Clip::Tasks, icons::TASKS, Sends::Never),
    offer("calendar", Clip::Calendar, icons::CALENDAR, Sends::Never),
    offer("projects", Clip::Projects, icons::PROJECTS, Sends::Never),
    offer("graph", Clip::Graph, icons::GRAPH, Sends::Never),
    offer(
        "dictation",
        Clip::Dictation,
        icons::MICROPHONE,
        Sends::Never,
    ),
    offer(
        "transcription",
        Clip::Transcription,
        icons::BROADCAST,
        Sends::WithProvider,
    ),
    offer("chat", Clip::Chat, icons::CHAT, Sends::Always),
    offer("orbs", Clip::Orbs, icons::AI, Sends::Always),
];

const fn offer(id: &'static str, clip: Clip, icon: icons::Icon, sends: Sends) -> Offer {
    Offer {
        id,
        clip,
        icon,
        sends,
    }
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

    /// Whether it sends your content to an AI provider, in words, when it
    /// does. The welcome dialog and Settings say the same.
    pub(crate) fn sends_line(&self, lang: Lang) -> Option<&'static str> {
        sends(self.sends, lang)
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

/// The line under a row whose plugin sends content away.
fn sends(sends: Sends, lang: Lang) -> Option<&'static str> {
    match sends {
        Sends::Never => None,
        Sends::WithProvider => Some(lang.pick(
            "Sends text to your AI provider, if you connect one",
            "Envoie le texte au fournisseur d’IA, s’il y en a un",
            "Envía el texto al proveedor de IA, si tienes uno",
        )),
        Sends::Always => Some(lang.pick(
            "Sends content to the AI provider you choose",
            "Envoie du contenu au fournisseur d’IA choisi",
            "Envía contenido al proveedor de IA que elijas",
        )),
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

/// The card's text: how it works, which the row doesn't say.
pub(super) fn about(clip: Clip, lang: Lang) -> String {
    match clip {
        Clip::Tasks => lang.pick(
            "On its due date, a task shows up in Today. It stays there until you check it off.",
            "Le jour de son échéance, une tâche s’affiche dans Aujourd’hui. Elle y reste tant que vous ne l’avez pas cochée.",
            "El día de su fecha límite, la tarea aparece en Hoy. Se queda ahí hasta que la marcas.",
        ),
        Clip::Projects => lang.pick(
            "Drag a card to the next column as the work moves along. Each card is a task, so you’ll find it in Tasks too.",
            "Glissez une carte vers la colonne suivante quand le travail avance. Chaque carte est une tâche, que vous retrouvez aussi dans Tâches.",
            "Arrastra una tarjeta a la columna siguiente cuando el trabajo avance. Cada tarjeta es una tarea que también encuentras en Tareas.",
        ),
        Clip::Calendar => lang.pick(
            "Click an event to change its day, time or calendar. Tasks with a due date show up too.",
            "Cliquez sur un événement pour changer son jour, son heure ou son calendrier. Les tâches qui ont une échéance s’y affichent aussi.",
            "Haz clic en un evento para cambiar el día, la hora o el calendario. Las tareas con fecha límite también aparecen aquí.",
        ),
        Clip::Graph => lang.pick(
            "Each line is a link between two notes. Point at a dot to see its links, or click it to open the note. Tasks, projects and events show up too.",
            "Chaque ligne est un lien entre deux notes. Passez le curseur sur un point pour voir ses liens, ou cliquez dessus pour ouvrir la note. Les tâches, les projets et les événements s’y affichent aussi.",
            "Cada línea es un enlace entre dos notas. Pasa el cursor sobre un punto para ver sus enlaces, o haz clic para abrir la nota. Las tareas, los proyectos y los eventos también aparecen aquí.",
        ),
        Clip::Dictation => {
            let keys = dictation_keys(lang);
            return match lang {
                Lang::En => format!(
                    "Download a speech model in Settings first. Then hold {keys}, talk and let go. The words land where you were typing. Your voice stays on this computer."
                ),
                Lang::Fr => format!(
                    "Téléchargez d’abord un modèle vocal dans les réglages. Ensuite, maintenez {keys}, parlez, puis relâchez. Le texte s’écrit là où se trouve votre curseur. Votre voix reste sur cet ordinateur."
                ),
                Lang::Es => format!(
                    "Primero descarga un modelo de voz en Ajustes. Luego mantén {keys}, habla y suelta. El texto aparece donde tienes el cursor. Tu voz se queda en este equipo."
                ),
            };
        }
        Clip::Transcription => lang.pick(
            "Download a speech model in Settings first. Then press Start to record both sides of a call. The audio stays on this computer. With an AI provider, you also get a summary.",
            "Téléchargez d’abord un modèle vocal dans les réglages. Appuyez ensuite sur Démarrer pour enregistrer les deux côtés d’un appel. Le son reste sur cet ordinateur. Avec un fournisseur d’IA, vous obtenez aussi un résumé.",
            "Primero descarga un modelo de voz en Ajustes. Luego pulsa Iniciar para grabar los dos lados de una llamada. El audio se queda en este equipo. Con un proveedor de IA, también obtienes un resumen.",
        ),
        Clip::Chat => lang.pick(
            "Above each answer, you see which notes it read. To start, connect an AI provider or a model that runs on this computer.",
            "Au-dessus de chaque réponse, vous voyez les notes consultées. Pour commencer, connectez un fournisseur d’IA ou un modèle qui tourne sur cet ordinateur.",
            "Encima de cada respuesta ves qué notas leyó. Para empezar, conecta un proveedor de IA o un modelo que funcione en este equipo.",
        ),
        Clip::Orbs => lang.pick(
            "Tell an Orb what to do and when. It works while Noura is open and keeps each result on its page.",
            "Dites à un Orb quoi faire et quand. Il travaille pendant que Noura est ouvert et garde chaque résultat sur sa page.",
            "Dile a un Orb qué hacer y cuándo. Trabaja mientras Noura está abierto y guarda cada resultado en su página.",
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
