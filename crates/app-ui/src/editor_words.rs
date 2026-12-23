//! The note editor's words in each display language. The editor writes them
//! in English, and knows nothing of the app's languages.

use app_core::i18n::Lang;

/// The lookup the editors use to show `lang`.
pub(crate) fn words(lang: Lang) -> editor_egui::words::Words {
    match lang {
        Lang::En => |_| None,
        Lang::Fr => |english| translate(english, Lang::Fr),
        Lang::Es => |english| translate(english, Lang::Es),
    }
}

fn translate(english: &str, lang: Lang) -> Option<&'static str> {
    WORDS
        .iter()
        .find(|[known, ..]| *known == english)
        .map(|[en, fr, es]| lang.pick(en, fr, es))
}

/// Each word in English, French and Spanish.
#[rustfmt::skip]
pub(crate) const WORDS: &[[&str; 3]] = &[
    ["Bold", "Gras", "Negrita"],
    ["Italic", "Italique", "Cursiva"],
    ["Underline", "Souligné", "Subrayado"],
    ["Strikethrough", "Barré", "Tachado"],
    ["Inline code", "Code en ligne", "Código en línea"],
    ["Link", "Lien", "Enlace"],
    ["Bulleted list", "Liste à puces", "Lista con viñetas"],
    ["Numbered list", "Liste numérotée", "Lista numerada"],
    ["Checklist", "Liste de contrôle", "Lista de verificación"],
    ["Quote", "Citation", "Cita"],
    ["Text", "Texte", "Texto"],
    ["Heading 1", "Titre 1", "Título 1"],
    ["Heading 2", "Titre 2", "Título 2"],
    ["Heading 3", "Titre 3", "Título 3"],
    ["Heading 4", "Titre 4", "Título 4"],
    ["Heading 5", "Titre 5", "Título 5"],
    ["Heading 6", "Titre 6", "Título 6"],
    ["Paragraph style", "Style de paragraphe", "Estilo de párrafo"],
    ["Formatting", "Mise en forme", "Formato"],
    ["Selection formatting", "Mise en forme de la sélection", "Formato de la selección"],
    ["Undo", "Annuler", "Deshacer"],
    ["Redo", "Rétablir", "Rehacer"],
    ["Find", "Rechercher", "Buscar"],
    ["Find and replace", "Rechercher et remplacer", "Buscar y reemplazar"],
    ["Find in note", "Rechercher dans la note", "Buscar en la nota"],
    ["No results", "Aucun résultat", "Sin resultados"],
    ["Previous match", "Résultat précédent", "Resultado anterior"],
    ["Next match", "Résultat suivant", "Resultado siguiente"],
    ["Close", "Fermer", "Cerrar"],
    ["Replace with", "Remplacer par", "Reemplazar con"],
    ["Replace", "Remplacer", "Reemplazar"],
    ["Replace all", "Tout remplacer", "Reemplazar todo"],
    ["Link suggestions", "Suggestions de liens", "Sugerencias de enlaces"],
    ["alias of", "alias de", "alias de"],
    ["at the top of the workspace", "à la racine de l'espace de travail", "en la raíz del espacio de trabajo"],
    ["in", "dans", "en"],
    ["Load image", "Charger l'image", "Cargar imagen"],
    ["Retry image", "Réessayer l'image", "Reintentar imagen"],
    ["Image not found:", "Image introuvable :", "Imagen no encontrada:"],
    ["A collaborator's cursor", "Curseur d'un collaborateur", "Cursor de un colaborador"],
    ["Note text", "Texte de la note", "Texto de la nota"],
];
