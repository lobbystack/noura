//! The French and Spanish of the messages `app-core` words in English:
//! errors, notices and lines that AI models, MCP clients and logs read
//! too. Screens translate them as they show them, with [`Lang::message`]
//! and [`Lang::action`]. Text a screen writes itself uses [`Lang::pick`].
//!
//! A row holds the English, French and Spanish. `{name}` stands for what
//! a message fills in; `{name!}` is itself a message, so it's translated
//! too. The `translations` tests fail when a message has no row here.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use super::Lang;

impl Lang {
    /// The message `text` in this language, or `text` as it is when
    /// Noura has no translation for it, as for a person's own words.
    pub fn message(self, text: &str) -> Cow<'_, str> {
        self.translated(&[&MESSAGES], text)
    }

    /// What an approval or a menu names as an action, such as `Read
    /// Plan`, in this language. These are short enough to match other
    /// text, so [`Self::message`] leaves them alone.
    pub fn action(self, text: &str) -> Cow<'_, str> {
        if self != Self::En
            && let Some((name, wants)) = text.rsplit_once(PLUGIN_WANTS)
        {
            return Cow::Owned(self.plugin_wants(name, wants));
        }
        self.translated(&[&ACTIONS, &MESSAGES], text)
    }

    /// What the plugin `name` that the AI built wants, from the phrases
    /// [`crate::approvals::PluginBuild`] joins. A host or a plugin's ID has
    /// no spaces, so no phrase matches inside one.
    fn plugin_wants(self, name: &str, wants: &str) -> String {
        let mut wants = wants.to_owned();
        for [english, french, spanish] in PLUGIN_WANTS_ROWS {
            wants = wants.replace(english, self.pick(english, french, spanish));
        }
        let wants = wants.replace(" and ", self.pick(" and ", " et ", " y "));
        let name = quoted(self, name);
        crate::format_in!(
            self,
            "{name} wants to {wants}",
            "{name} veut {wants}",
            "{name} quiere {wants}"
        )
    }

    fn translated<'a>(self, tables: &[&Table], text: &'a str) -> Cow<'a, str> {
        if self == Self::En || text.is_empty() {
            return Cow::Borrowed(text);
        }
        tables
            .iter()
            .find_map(|table| table.translate(self, text))
            .map_or(Cow::Borrowed(text), Cow::Owned)
    }
}

/// Whether [`Lang::message`] or [`Lang::action`] knows `english`, whose
/// holes read `{}` or `{name}`.
pub fn is_translated(english: &str) -> bool {
    static KNOWN: LazyLock<HashSet<String>> = LazyLock::new(|| {
        MESSAGE_ROWS
            .iter()
            .chain(ACTION_ROWS)
            .map(|[english, ..]| without_names(english))
            .collect()
    });
    KNOWN.contains(&without_names(english))
}

/// `text` with every hole as `{}`.
fn without_names(text: &str) -> String {
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(text) => text,
            Piece::Hole { .. } => "{}",
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Piece<'a> {
    Text(&'a str),
    Hole {
        name: &'a str,
        /// What fills it is a message too.
        message: bool,
    },
}

/// `text` cut at its holes.
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, left)) = after.split_once('}') else {
            break;
        };
        if !before.is_empty() {
            pieces.push(Piece::Text(before));
        }
        pieces.push(Piece::Hole {
            name: name.trim_end_matches('!'),
            message: name.ends_with('!'),
        });
        rest = left;
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest));
    }
    pieces
}

/// A message that fills in holes, cut into pieces.
struct Template {
    english: Vec<Piece<'static>>,
    row: &'static [&'static str; 3],
    /// The bytes of its own text. The template with the most says the
    /// most about the message, so it goes first.
    weight: usize,
}

struct Table {
    exact: HashMap<&'static str, &'static [&'static str; 3]>,
    templates: Vec<Template>,
}

static MESSAGES: LazyLock<Table> = LazyLock::new(|| Table::new(MESSAGE_ROWS));
static ACTIONS: LazyLock<Table> = LazyLock::new(|| Table::new(ACTION_ROWS));

impl Table {
    fn new(rows: &'static [[&'static str; 3]]) -> Self {
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for row in rows {
            let english = pieces(row[0]);
            if let [Piece::Text(text)] = english[..] {
                exact.insert(text, row);
                continue;
            }
            let weight = english
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.len(),
                    Piece::Hole { .. } => 0,
                })
                .sum();
            templates.push(Template {
                english,
                row,
                weight,
            });
        }
        templates.sort_by_key(|template| std::cmp::Reverse(template.weight));
        Self { exact, templates }
    }

    fn translate(&self, lang: Lang, text: &str) -> Option<String> {
        let column = |row: &'static [&'static str; 3]| lang.pick(row[0], row[1], row[2]);
        if let Some(row) = self.exact.get(text) {
            return Some(column(row).to_owned());
        }
        self.templates.iter().find_map(|template| {
            let filled = fill(&template.english, text)?;
            let words = pieces(column(template.row))
                .into_iter()
                .map(|piece| match piece {
                    Piece::Text(text) => Cow::Borrowed(text),
                    Piece::Hole { name, message } => {
                        let value = filled
                            .iter()
                            .find(|(hole, _)| *hole == name)
                            .map_or("", |(_, value)| *value);
                        if message {
                            lang.message(value)
                        } else {
                            quoted(lang, value)
                        }
                    }
                })
                .collect();
            Some(words)
        })
    }
}

/// `value` with the quotation marks of `lang`, when it's a quoted name.
fn quoted(lang: Lang, value: &str) -> Cow<'_, str> {
    match value
        .strip_prefix('\u{201c}')
        .and_then(|name| name.strip_suffix('\u{201d}'))
    {
        Some(name) => Cow::Owned(crate::format_in!(
            lang,
            "“{name}”",
            "« {name} »",
            "«{name}»"
        )),
        None => Cow::Borrowed(value),
    }
}

/// What fills each hole of `template` in `text`, or none when `text`
/// isn't this message.
fn fill<'a>(template: &[Piece<'static>], text: &'a str) -> Option<Vec<(&'static str, &'a str)>> {
    let mut filled = Vec::new();
    let mut open: Option<&'static str> = None;
    let mut rest = text;
    for (index, piece) in template.iter().enumerate() {
        match *piece {
            Piece::Hole { name, .. } => open = Some(name),
            Piece::Text(words) => {
                let last = index + 1 == template.len();
                let start = match open {
                    None => rest.starts_with(words).then_some(0)?,
                    Some(_) if last => rest.ends_with(words).then(|| rest.len() - words.len())?,
                    Some(_) => rest.find(words)?,
                };
                if let Some(name) = open.take() {
                    filled.push((name, &rest[..start]));
                }
                rest = &rest[start + words.len()..];
            }
        }
    }
    match open {
        Some(name) => filled.push((name, rest)),
        None if !rest.is_empty() => return None,
        None => {}
    }
    filled
        .iter()
        .all(|(_, value)| !value.is_empty())
        .then_some(filled)
}

/// What stands between a plugin the AI built and what it wants.
pub(crate) const PLUGIN_WANTS: &str = " wants to ";

/// What a plugin the AI built may want.
#[rustfmt::skip]
const PLUGIN_WANTS_ROWS: &[[&str; 3]] = &[
    ["read and write files in this workspace", "lire et écrire des fichiers dans cet espace de travail", "leer y escribir archivos en este espacio de trabajo"],
    ["use your AI providers and Orbs", "utiliser vos fournisseurs d'IA et vos Orbs", "usar tus proveedores de IA y tus Orbs"],
    ["record your microphone and computer audio", "enregistrer votre micro et le son de l'ordinateur", "grabar tu micrófono y el audio del equipo"],
    ["paste into other apps", "coller du texte dans d'autres applications", "pegar texto en otras aplicaciones"],
    ["read your whole workspace", "lire tout votre espace de travail", "leer todo tu espacio de trabajo"],
    ["add, change and trash its own files", "ajouter, modifier et mettre à la corbeille ses propres fichiers", "agregar, cambiar y mover a la papelera sus propios archivos"],
    ["change 1 file that is already here", "modifier 1 fichier déjà présent ici", "cambiar 1 archivo que ya está aquí"],
    [" files that are already here", " fichiers déjà présents ici", " archivos que ya están aquí"],
    ["change ", "modifier ", "cambiar "],
    ["run commands of ", "exécuter des commandes de ", "ejecutar comandos de "],
    ["connect to ", "se connecter à ", "conectarse a "],
];

/// The messages, by the file that words them.
#[rustfmt::skip]
const MESSAGE_ROWS: &[[&str; 3]] = &[
    // ai/plugin_builds.rs
    ["Add, change and trash its own files.", "Ajouter, modifier et mettre à la corbeille ses propres fichiers.", "Agregar, cambiar y mover a la papelera sus propios archivos."],
    ["Send your messages, chats and this workspace's content to the AI providers you set up.", "Envoyer vos messages, vos conversations et le contenu de cet espace de travail aux fournisseurs d'IA que vous avez configurés.", "Enviar tus mensajes, tus conversaciones y el contenido de este espacio de trabajo a los proveedores de IA que configuraste."],
    // account.rs
    ["Your sync session ended. Sign in again; this device keeps its keys.", "Votre session de synchronisation a pris fin. Reconnectez-vous ; cet appareil garde ses clés.", "Tu sesión de sincronización terminó. Vuelve a iniciar sesión; este dispositivo conserva sus claves."],
    ["Sign in to sync again.", "Connectez-vous pour synchroniser de nouveau.", "Inicia sesión para volver a sincronizar."],
    ["This sync server's version doesn't work with Noura. Update Noura or ask its operator.", "La version de ce serveur de synchronisation n'est pas compatible avec Noura. Mettez Noura à jour ou contactez l'exploitant du serveur.", "La versión de este servidor de sincronización no es compatible con Noura. Actualiza Noura o consulta a su operador."],
    ["The sync server can't be reached. Try again in a moment.", "Impossible de joindre le serveur de synchronisation. Réessayez dans un instant.", "No se puede conectar con el servidor de sincronización. Inténtalo de nuevo en un momento."],
    ["Sync stopped because the server's answer failed a check.", "La synchronisation s'est arrêtée, car la réponse du serveur a échoué à une vérification.", "La sincronización se detuvo porque la respuesta del servidor no pasó una comprobación."],
    ["This workspace's key arrives the next time another device syncs.", "La clé de cet espace de travail arrivera à la prochaine synchronisation d'un autre appareil.", "La clave de este espacio de trabajo llegará la próxima vez que otro dispositivo sincronice."],
    ["The sync server says this computer no longer belongs to your account.", "Le serveur de synchronisation indique que cet ordinateur n'appartient plus à votre compte.", "El servidor de sincronización indica que este equipo ya no pertenece a tu cuenta."],
    ["Your role in this workspace doesn't allow that.", "Votre rôle dans cet espace de travail ne le permet pas.", "Tu rol en este espacio de trabajo no lo permite."],
    ["The sync server no longer has that.", "Cet élément n'est plus sur le serveur de synchronisation.", "Eso ya no está en el servidor de sincronización."],
    ["The sync server asked Noura to slow down. Try again in a minute.", "Le serveur de synchronisation demande à Noura de ralentir. Réessayez dans une minute.", "El servidor de sincronización pidió a Noura ir más despacio. Inténtalo de nuevo en un minuto."],
    ["This workspace is over its storage quota.", "Cet espace de travail dépasse son quota de stockage.", "Este espacio de trabajo supera su cuota de almacenamiento."],
    ["This workspace is over its owner's plan, so it takes no changes.", "Cet espace de travail dépasse le forfait de son propriétaire et n'accepte plus de modifications.", "Este espacio de trabajo supera el plan de su propietario y no acepta cambios."],
    ["This file is larger than the workspace's plan allows.", "Ce fichier dépasse la taille permise par le forfait de l'espace de travail.", "Este archivo supera el tamaño que permite el plan del espacio de trabajo."],
    ["This workspace has as many members as its owner's plan allows.", "Cet espace de travail compte déjà tous les membres permis par le forfait de son propriétaire.", "Este espacio de trabajo ya tiene todos los miembros que permite el plan de su propietario."],
    ["Your account has reached its limit of workspaces.", "Votre compte a atteint sa limite d'espaces de travail.", "Tu cuenta alcanzó su límite de espacios de trabajo."],
    ["This workspace has reached its limit of 512 devices.", "Cet espace de travail a atteint sa limite de 512 appareils.", "Este espacio de trabajo alcanzó su límite de 512 dispositivos."],
    ["Couldn’t cancel your subscription, so your account wasn’t deleted; try again in a moment.", "Impossible d'annuler votre abonnement : votre compte n'a pas été supprimé. Réessayez dans un instant.", "No se pudo cancelar tu suscripción, así que tu cuenta no se eliminó. Inténtalo de nuevo en un momento."],
    ["The sync server refused that. Try again in a moment.", "Le serveur de synchronisation a refusé. Réessayez dans un instant.", "El servidor de sincronización lo rechazó. Inténtalo de nuevo en un momento."],
    ["{s} added {t} to your account.", "{s} a ajouté {t} à votre compte.", "{s} agregó {t} a tu cuenta."],
    ["{s} removed {t} from your account.", "{s} a retiré {t} de votre compte.", "{s} quitó {t} de tu cuenta."],
    ["Another device added {t} to your account.", "Un autre appareil a ajouté {t} à votre compte.", "Otro dispositivo agregó {t} a tu cuenta."],
    ["Another device removed {t} from your account.", "Un autre appareil a retiré {t} de votre compte.", "Otro dispositivo quitó {t} de tu cuenta."],
    ["{s} started your account.", "{s} a créé votre compte.", "{s} creó tu cuenta."],
    ["{s} added a device to your account.", "{s} a ajouté un appareil à votre compte.", "{s} agregó un dispositivo a tu cuenta."],
    ["{s} added a recovery kit to your account.", "{s} a ajouté une trousse de récupération à votre compte.", "{s} agregó un kit de recuperación a tu cuenta."],
    ["{s} recovered your account with a kit.", "{s} a récupéré votre compte avec une trousse.", "{s} recuperó tu cuenta con un kit."],
    ["{s} removed a device from your account.", "{s} a retiré un appareil de votre compte.", "{s} quitó un dispositivo de tu cuenta."],
    ["{s} changed your account.", "{s} a modifié votre compte.", "{s} cambió tu cuenta."],
    ["Another device started your account.", "Un autre appareil a créé votre compte.", "Otro dispositivo creó tu cuenta."],
    ["Another device added a device to your account.", "Un autre appareil a ajouté un appareil à votre compte.", "Otro dispositivo agregó un dispositivo a tu cuenta."],
    ["Another device added a recovery kit to your account.", "Un autre appareil a ajouté une trousse de récupération à votre compte.", "Otro dispositivo agregó un kit de recuperación a tu cuenta."],
    ["Another device recovered your account with a kit.", "Un autre appareil a récupéré votre compte avec une trousse.", "Otro dispositivo recuperó tu cuenta con un kit."],
    ["Another device removed a device from your account.", "Un autre appareil a retiré un appareil de votre compte.", "Otro dispositivo quitó un dispositivo de tu cuenta."],
    ["Another device changed your account.", "Un autre appareil a modifié votre compte.", "Otro dispositivo cambió tu cuenta."],
    ["{s} started the workspace in workspace {workspace} at revision {revision}.", "{s} a créé l'espace de travail {workspace}, à la révision {revision}.", "{s} creó el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} added a member in workspace {workspace} at revision {revision}.", "{s} a ajouté un membre dans l'espace de travail {workspace}, à la révision {revision}.", "{s} agregó a un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} changed a member's role in workspace {workspace} at revision {revision}.", "{s} a changé le rôle d'un membre dans l'espace de travail {workspace}, à la révision {revision}.", "{s} cambió el rol de un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} removed a member in workspace {workspace} at revision {revision}.", "{s} a retiré un membre dans l'espace de travail {workspace}, à la révision {revision}.", "{s} quitó a un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} restricted a folder in workspace {workspace} at revision {revision}.", "{s} a restreint un dossier dans l'espace de travail {workspace}, à la révision {revision}.", "{s} restringió una carpeta en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} changed who can open a restricted folder in workspace {workspace} at revision {revision}.", "{s} a changé les accès à un dossier restreint dans l'espace de travail {workspace}, à la révision {revision}.", "{s} cambió quién puede abrir una carpeta restringida en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} deleted a restricted folder in workspace {workspace} at revision {revision}.", "{s} a supprimé un dossier restreint dans l'espace de travail {workspace}, à la révision {revision}.", "{s} eliminó una carpeta restringida en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} transferred ownership in workspace {workspace} at revision {revision}.", "{s} a transféré la propriété dans l'espace de travail {workspace}, à la révision {revision}.", "{s} transfirió la propiedad en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} accepted a member's device reset in workspace {workspace} at revision {revision}.", "{s} a accepté la réinitialisation des appareils d'un membre dans l'espace de travail {workspace}, à la révision {revision}.", "{s} aceptó el restablecimiento de dispositivos de un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} recorded new devices in workspace {workspace} at revision {revision}.", "{s} a enregistré de nouveaux appareils dans l'espace de travail {workspace}, à la révision {revision}.", "{s} registró dispositivos nuevos en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} changed the workspace in workspace {workspace} at revision {revision}.", "{s} a modifié l'espace de travail {workspace}, à la révision {revision}.", "{s} cambió el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device started the workspace in workspace {workspace} at revision {revision}.", "Un autre appareil a créé l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo creó el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device added a member in workspace {workspace} at revision {revision}.", "Un autre appareil a ajouté un membre dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo agregó a un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device changed a member's role in workspace {workspace} at revision {revision}.", "Un autre appareil a changé le rôle d'un membre dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo cambió el rol de un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device removed a member in workspace {workspace} at revision {revision}.", "Un autre appareil a retiré un membre dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo quitó a un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device restricted a folder in workspace {workspace} at revision {revision}.", "Un autre appareil a restreint un dossier dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo restringió una carpeta en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device changed who can open a restricted folder in workspace {workspace} at revision {revision}.", "Un autre appareil a changé les accès à un dossier restreint dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo cambió quién puede abrir una carpeta restringida en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device deleted a restricted folder in workspace {workspace} at revision {revision}.", "Un autre appareil a supprimé un dossier restreint dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo eliminó una carpeta restringida en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device transferred ownership in workspace {workspace} at revision {revision}.", "Un autre appareil a transféré la propriété dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo transfirió la propiedad en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device accepted a member's device reset in workspace {workspace} at revision {revision}.", "Un autre appareil a accepté la réinitialisation des appareils d'un membre dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo aceptó el restablecimiento de dispositivos de un miembro en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device recorded new devices in workspace {workspace} at revision {revision}.", "Un autre appareil a enregistré de nouveaux appareils dans l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo registró dispositivos nuevos en el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["Another device changed the workspace in workspace {workspace} at revision {revision}.", "Un autre appareil a modifié l'espace de travail {workspace}, à la révision {revision}.", "Otro dispositivo cambió el espacio de trabajo {workspace}, en la revisión {revision}."],
    ["{s} started the workspace in workspace {workspace}, and that stays.", "{s} a créé l'espace de travail {workspace}, et cela reste.", "{s} creó el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} added a member in workspace {workspace}, and that stays.", "{s} a ajouté un membre dans l'espace de travail {workspace}, et cela reste.", "{s} agregó a un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} changed a member's role in workspace {workspace}, and that stays.", "{s} a changé le rôle d'un membre dans l'espace de travail {workspace}, et cela reste.", "{s} cambió el rol de un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} removed a member in workspace {workspace}, and that stays.", "{s} a retiré un membre dans l'espace de travail {workspace}, et cela reste.", "{s} quitó a un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} restricted a folder in workspace {workspace}, and that stays.", "{s} a restreint un dossier dans l'espace de travail {workspace}, et cela reste.", "{s} restringió una carpeta en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} changed who can open a restricted folder in workspace {workspace}, and that stays.", "{s} a changé les accès à un dossier restreint dans l'espace de travail {workspace}, et cela reste.", "{s} cambió quién puede abrir una carpeta restringida en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} deleted a restricted folder in workspace {workspace}, and that stays.", "{s} a supprimé un dossier restreint dans l'espace de travail {workspace}, et cela reste.", "{s} eliminó una carpeta restringida en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} transferred ownership in workspace {workspace}, and that stays.", "{s} a transféré la propriété dans l'espace de travail {workspace}, et cela reste.", "{s} transfirió la propiedad en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} accepted a member's device reset in workspace {workspace}, and that stays.", "{s} a accepté la réinitialisation des appareils d'un membre dans l'espace de travail {workspace}, et cela reste.", "{s} aceptó el restablecimiento de dispositivos de un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} recorded new devices in workspace {workspace}, and that stays.", "{s} a enregistré de nouveaux appareils dans l'espace de travail {workspace}, et cela reste.", "{s} registró dispositivos nuevos en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{s} changed the workspace in workspace {workspace}, and that stays.", "{s} a modifié l'espace de travail {workspace}, et cela reste.", "{s} cambió el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device started the workspace in workspace {workspace}, and that stays.", "Un autre appareil a créé l'espace de travail {workspace}, et cela reste.", "Otro dispositivo creó el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device added a member in workspace {workspace}, and that stays.", "Un autre appareil a ajouté un membre dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo agregó a un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device changed a member's role in workspace {workspace}, and that stays.", "Un autre appareil a changé le rôle d'un membre dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo cambió el rol de un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device removed a member in workspace {workspace}, and that stays.", "Un autre appareil a retiré un membre dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo quitó a un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device restricted a folder in workspace {workspace}, and that stays.", "Un autre appareil a restreint un dossier dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo restringió una carpeta en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device changed who can open a restricted folder in workspace {workspace}, and that stays.", "Un autre appareil a changé les accès à un dossier restreint dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo cambió quién puede abrir una carpeta restringida en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device deleted a restricted folder in workspace {workspace}, and that stays.", "Un autre appareil a supprimé un dossier restreint dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo eliminó una carpeta restringida en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device transferred ownership in workspace {workspace}, and that stays.", "Un autre appareil a transféré la propriété dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo transfirió la propiedad en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device accepted a member's device reset in workspace {workspace}, and that stays.", "Un autre appareil a accepté la réinitialisation des appareils d'un membre dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo aceptó el restablecimiento de dispositivos de un miembro en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device recorded new devices in workspace {workspace}, and that stays.", "Un autre appareil a enregistré de nouveaux appareils dans l'espace de travail {workspace}, et cela reste.", "Otro dispositivo registró dispositivos nuevos en el espacio de trabajo {workspace}, y eso se mantiene."],
    ["Another device changed the workspace in workspace {workspace}, and that stays.", "Un autre appareil a modifié l'espace de travail {workspace}, et cela reste.", "Otro dispositivo cambió el espacio de trabajo {workspace}, y eso se mantiene."],
    ["{0} Your role can undo it.", "{0!} Votre rôle permet de l'annuler.", "{0!} Tu rol puede deshacerlo."],
    ["{0} Your role can't undo it.", "{0!} Votre rôle ne permet pas de l'annuler.", "{0!} Tu rol no puede deshacerlo."],
    ["Noura couldn't save the device name.", "Noura n'a pas pu enregistrer le nom de l'appareil.", "Noura no pudo guardar el nombre del dispositivo."],
    ["Noura couldn't publish the device name. Try again in a moment.", "Noura n'a pas pu publier le nom de l'appareil. Réessayez dans un instant.", "Noura no pudo publicar el nombre del dispositivo. Inténtalo de nuevo en un momento."],
    ["started the workspace", "a créé l'espace de travail", "creó el espacio de trabajo"],
    ["added a member", "a ajouté un membre", "agregó a un miembro"],
    ["changed a member's role", "a changé le rôle d'un membre", "cambió el rol de un miembro"],
    ["removed a member", "a retiré un membre", "quitó a un miembro"],
    ["restricted a folder", "a restreint un dossier", "restringió una carpeta"],
    ["changed who can open a restricted folder", "a changé les accès à un dossier restreint", "cambió quién puede abrir una carpeta restringida"],
    ["deleted a restricted folder", "a supprimé un dossier restreint", "eliminó una carpeta restringida"],
    ["transferred ownership", "a transféré la propriété", "transfirió la propiedad"],
    ["accepted a member's device reset", "a accepté la réinitialisation des appareils d'un membre", "aceptó el restablecimiento de dispositivos de un miembro"],
    ["recorded new devices", "a enregistré de nouveaux appareils", "registró dispositivos nuevos"],
    ["changed the workspace", "a modifié l'espace de travail", "cambió el espacio de trabajo"],
    ["started your account", "a créé votre compte", "creó tu cuenta"],
    ["added a device to your account", "a ajouté un appareil à votre compte", "agregó un dispositivo a tu cuenta"],
    ["added a recovery kit to your account", "a ajouté une trousse de récupération à votre compte", "agregó un kit de recuperación a tu cuenta"],
    ["recovered your account with a kit", "a récupéré votre compte avec une trousse", "recuperó tu cuenta con un kit"],
    ["removed a device from your account", "a retiré un appareil de votre compte", "quitó un dispositivo de tu cuenta"],
    ["changed your account", "a modifié votre compte", "cambió tu cuenta"],
    // account/folder.rs
    ["Noura rebuilt a note a collaborator's version disagreed with. Check it below.", "Noura a reconstruit une note qui différait de la version d'un collaborateur. Vérifiez-la ci-dessous.", "Noura reconstruyó una nota que no coincidía con la versión de un colaborador. Revísala abajo."],
    ["A restricted folder waits for another device to send its key. Everything else syncs.", "Un dossier restreint attend sa clé d'un autre appareil. Tout le reste se synchronise.", "Una carpeta restringida espera que otro dispositivo envíe su clave. Todo lo demás se sincroniza."],
    ["another device", "un autre appareil", "otro dispositivo"],
    ["A note", "Une note", "Una nota"],
    ["A file", "Un fichier", "Un archivo"],
    ["A member", "Un membre", "Un miembro"],
    ["A title is required.", "Un titre est requis.", "Se necesita un título."],
    ["A plugin the AI run relied on was turned off", "Une extension utilisée par l'exécution de l'IA a été désactivée", "Se desactivó un complemento que usaba la ejecución de IA"],
    ["{path}: this computer couldn't read an edit from {device}, so it left the edit out.", "{path} : cet ordinateur n'a pas pu lire une modification de {device!} et l'a laissée de côté.", "{path}: este equipo no pudo leer un cambio de {device!}, así que lo omitió."],
    ["{path}: this computer left out an edit from {device}, because it would land in different places on different computers.", "{path} : cet ordinateur a laissé de côté une modification de {device!}, car elle aboutirait à des endroits différents selon l'ordinateur.", "{path}: este equipo omitió un cambio de {device!}, porque quedaría en lugares distintos según el equipo."],
    ["{path}: a version from {device} disagreed with this computer's records, and Noura rebuilt the note.", "{path} : une version de {device!} différait des données de cet ordinateur, et Noura a reconstruit la note.", "{path}: una versión de {device!} no coincidía con los registros de este equipo, y Noura reconstruyó la nota."],
    ["{path}: some edits wait for an earlier edit this computer couldn't read.", "{path} : des modifications attendent une modification antérieure que cet ordinateur n'a pas pu lire.", "{path}: algunos cambios esperan un cambio anterior que este equipo no pudo leer."],
    ["{path}: an edit from {device} arrived after the note started over, so Noura didn't merge it.", "{path} : une modification de {device!} est arrivée après la réinitialisation de la note, et Noura ne l'a pas fusionnée.", "{path}: un cambio de {device!} llegó después de que la nota empezara de cero, así que Noura no lo combinó."],
    ["And {more} more.", "Et {more} de plus.", "Y {more} más."],
    ["The sync server can't be reached.", "Impossible de joindre le serveur de synchronisation.", "No se puede conectar con el servidor de sincronización."],
    ["The server keeps refusing a change, so sending stopped.", "Le serveur refuse toujours une modification : l'envoi s'est arrêté.", "El servidor sigue rechazando un cambio, así que el envío se detuvo."],
    ["This folder's sync records are out of date, so sync stopped.", "Les données de synchronisation de ce dossier ne sont plus à jour : la synchronisation s'est arrêtée.", "Los registros de sincronización de esta carpeta no están al día, así que la sincronización se detuvo."],
    ["This folder copies a synced folder. Turn on sync to connect it.", "Ce dossier est la copie d'un dossier synchronisé. Activez la synchronisation pour le connecter.", "Esta carpeta es copia de una carpeta sincronizada. Activa la sincronización para conectarla."],
    ["Can't reach the sync server. Your synced copy wasn't deleted.", "Impossible de joindre le serveur de synchronisation. Votre copie synchronisée n'a pas été supprimée.", "No se puede conectar con el servidor de sincronización. Tu copia sincronizada no se eliminó."],
    ["Only the workspace's owner can delete its synced copy.", "Seul le propriétaire de l'espace de travail peut supprimer sa copie synchronisée.", "Solo el propietario del espacio de trabajo puede eliminar su copia sincronizada."],
    ["A new device waits for approval in Settings > Account.", "Un nouvel appareil attend votre approbation dans Réglages > Compte.", "Un dispositivo nuevo espera aprobación en Ajustes > Cuenta."],
    ["New devices wait for approval in Settings > Account.", "De nouveaux appareils attendent votre approbation dans Réglages > Compte.", "Hay dispositivos nuevos que esperan aprobación en Ajustes > Cuenta."],
    ["Someone you invited waits for approval in Settings > Sync.", "Une personne invitée attend votre approbation dans Réglages > Synchronisation.", "Alguien que invitaste espera aprobación en Ajustes > Sincronización."],
    ["People you invited wait for approval in Settings > Sync.", "Des personnes invitées attendent votre approbation dans Réglages > Synchronisation.", "Hay personas que invitaste que esperan aprobación en Ajustes > Sincronización."],
    ["Earlier versions of a file you restricted stay in its old folder. See Settings > Sync.", "Les versions antérieures d'un fichier que vous avez restreint restent dans son ancien dossier. Voir Réglages > Synchronisation.", "Las versiones anteriores de un archivo que restringiste siguen en su carpeta anterior. Consulta Ajustes > Sincronización."],
    ["Files wait for you in Settings > Sync before more people can read them.", "Des fichiers vous attendent dans Réglages > Synchronisation avant que plus de personnes puissent les lire.", "Hay archivos que te esperan en Ajustes > Sincronización antes de que más personas puedan leerlos."],
    ["Delete the file", "Supprimer le fichier", "Eliminar el archivo"],
    ["Your other device", "Votre autre appareil", "Tu otro dispositivo"],
    ["The other person", "L'autre personne", "La otra persona"],
    ["Keep this computer's version", "Garder la version de cet ordinateur", "Conservar la versión de este equipo"],
    ["Keep your other device's version", "Garder la version de votre autre appareil", "Conservar la versión de tu otro dispositivo"],
    ["Keep the other person's version", "Garder la version de l'autre personne", "Conservar la versión de la otra persona"],
    ["Keep {0}'s version", "Garder la version de {0}", "Conservar la versión de {0}"],
    ["Keep the version from device {0}", "Garder la version de l'appareil {0}", "Conservar la versión del dispositivo {0}"],
    ["{path}: a version from device {1} couldn't be read, so this computer keeps the last version that could.", "{path} : une version de l'appareil {1} n'a pas pu être lue, et cet ordinateur garde la dernière version lisible.", "{path}: no se pudo leer una versión del dispositivo {1}, así que este equipo conserva la última que sí pudo leer."],
    ["Choose a folder first.", "Choisissez d'abord un dossier.", "Primero elige una carpeta."],
    ["Can't read that workspace yet. Try again in a moment.", "Cet espace de travail n'est pas encore lisible. Réessayez dans un instant.", "Aún no se puede leer ese espacio de trabajo. Inténtalo de nuevo en un momento."],
    ["This computer keeps that workspace in {0}. Open that folder.", "Cet ordinateur garde cet espace de travail dans {0}. Ouvrez ce dossier.", "Este equipo guarda ese espacio de trabajo en {0}. Abre esa carpeta."],
    ["Open the workspace's folder first.", "Ouvrez d'abord le dossier de l'espace de travail.", "Primero abre la carpeta del espacio de trabajo."],
    ["Sign in to a sync account to sync this workspace.", "Connectez-vous à un compte de synchronisation pour synchroniser cet espace de travail.", "Inicia sesión en una cuenta de sincronización para sincronizar este espacio de trabajo."],
    ["Your account already has a workspace named {other}. Rename its folder to keep both.", "Votre compte a déjà un espace de travail nommé {other}. Renommez son dossier pour garder les deux.", "Tu cuenta ya tiene un espacio de trabajo llamado {other}. Cambia el nombre de su carpeta para conservar ambos."],
    ["Sign in to a sync account to download a workspace.", "Connectez-vous à un compte de synchronisation pour télécharger un espace de travail.", "Inicia sesión en una cuenta de sincronización para descargar un espacio de trabajo."],
    ["Sign in to delete this workspace's synced copy.", "Connectez-vous pour supprimer la copie synchronisée de cet espace de travail.", "Inicia sesión para eliminar la copia sincronizada de este espacio de trabajo."],
    ["This folder doesn't sync.", "Ce dossier ne se synchronise pas.", "Esta carpeta no se sincroniza."],
    ["Sign in to a sync account to set this workspace up again.", "Connectez-vous à un compte de synchronisation pour configurer de nouveau cet espace de travail.", "Inicia sesión en una cuenta de sincronización para volver a configurar este espacio de trabajo."],
    // account/live.rs
    ["Sync couldn't start on this computer.", "La synchronisation n'a pas pu démarrer sur cet ordinateur.", "La sincronización no pudo iniciarse en este equipo."],
    ["Ask another owner or admin to accept your reset.", "Demandez à un autre propriétaire ou administrateur d'accepter votre réinitialisation.", "Pide a otro propietario o administrador que acepte tu restablecimiento."],
    ["The server says this computer was removed, but your device list disagrees. Sync stopped, and this computer keeps its keys.", "Le serveur indique que cet ordinateur a été retiré, mais votre liste d'appareils dit le contraire. La synchronisation s'est arrêtée, et cet ordinateur garde ses clés.", "El servidor indica que este equipo se quitó, pero tu lista de dispositivos no coincide. La sincronización se detuvo y este equipo conserva sus claves."],
    ["The server was restored from a backup that lacks this kit's devices. Reset your devices to go on.", "Le serveur a été restauré à partir d'une sauvegarde qui ne contient pas les appareils de cette trousse. Réinitialisez vos appareils pour continuer.", "El servidor se restauró desde una copia de seguridad sin los dispositivos de este kit. Restablece tus dispositivos para continuar."],
    ["That code didn't work. Check it, or ask for a new one.", "Ce code n'a pas fonctionné. Vérifiez-le ou demandez-en un nouveau.", "Ese código no funcionó. Revísalo o pide uno nuevo."],
    ["The secret doesn't open this kit. Check both and try again.", "Le secret n'ouvre pas cette trousse. Vérifiez les deux et réessayez.", "El secreto no abre este kit. Revisa ambos e inténtalo de nuevo."],
    ["The approval timed out after 10 minutes. Start again from the new device.", "L'approbation a expiré après 10 minutes. Recommencez depuis le nouvel appareil.", "La aprobación caducó a los 10 minutos. Empieza de nuevo desde el dispositivo nuevo."],
    ["Another offer stopped the approval. Start again from one of your devices.", "Une autre demande a interrompu l'approbation. Recommencez depuis l'un de vos appareils.", "Otra oferta detuvo la aprobación. Empieza de nuevo desde uno de tus dispositivos."],
    ["An unapproved device signed in to your account.", "Un appareil non approuvé s'est connecté à votre compte.", "Un dispositivo no aprobado inició sesión en tu cuenta."],
    ["A device that nobody approved signed in to your account: Device {0}.", "Un appareil que personne n'a approuvé s'est connecté à votre compte : appareil {0}.", "Un dispositivo que nadie aprobó inició sesión en tu cuenta: dispositivo {0}."],
    ["Noura can't verify workspace {0}, so it doesn't sync here.", "Noura ne peut pas vérifier l'espace de travail {0}, qui ne se synchronise donc pas ici.", "Noura no puede verificar el espacio de trabajo {0}, así que no se sincroniza aquí."],
    ["Device {0} {1} in workspace {2} at revision {revision}.", "L'appareil {0} {1!} dans l'espace de travail {2}, à la révision {revision}.", "El dispositivo {0} {1!} en el espacio de trabajo {2}, en la revisión {revision}."],
    ["your account", "votre compte", "tu cuenta"],
    ["Device {0} {1}.", "L'appareil {0} {1!}.", "El dispositivo {0} {1!}."],
    ["Workspace {0} has these members: {1}.", "L'espace de travail {0} compte ces membres : {1}.", "El espacio de trabajo {0} tiene estos miembros: {1}."],
    ["The server lost workspace {0}, so recovery leaves it out. An owner can set it up again.", "Le serveur a perdu l'espace de travail {0}, et la récupération le laisse de côté. Un propriétaire peut le configurer de nouveau.", "El servidor perdió el espacio de trabajo {0}, así que la recuperación lo omite. Un propietario puede volver a configurarlo."],
    ["Noura couldn't verify workspace {0}, so the recovery leaves it out.", "Noura n'a pas pu vérifier l'espace de travail {0}, et la récupération le laisse de côté.", "Noura no pudo verificar el espacio de trabajo {0}, así que la recuperación lo omite."],
    ["Device ({index})", "Appareil ({index})", "Dispositivo ({index})"],
    ["Device {0}", "Appareil {0}", "Dispositivo {0}"],
    ["Removed device {0}", "Appareil retiré {0}", "Dispositivo quitado {0}"],
    ["Account {0} joined workspace {1} after you exported the kit.", "Le compte {0} a rejoint l'espace de travail {1} après l'exportation de la trousse.", "La cuenta {0} se unió al espacio de trabajo {1} después de que exportaste el kit."],
    ["This device wasn't approved. Sign in again.", "Cet appareil n'a pas été approuvé. Reconnectez-vous.", "Este dispositivo no se aprobó. Vuelve a iniciar sesión."],
    ["Workspace {0}", "Espace de travail {0}", "Espacio de trabajo {0}"],
    // The name in a row of its own is a title. Inside a line it isn't.
    ["The devices of account {0} changed. A new device wants to join. Compare the approval code with that person before you accept.", "Les appareils du compte {0} ont changé. Un nouvel appareil veut se joindre. Comparez le code d'approbation avec cette personne avant d'accepter.", "Los dispositivos de la cuenta {0} cambiaron. Un dispositivo nuevo quiere unirse. Compara el código de aprobación con esa persona antes de aceptar."],
    ["The devices of account {0} changed. Device {1} wants to join. Compare the approval code with that person before you accept.", "Les appareils du compte {0} ont changé. L'appareil {1} veut se joindre. Comparez le code d'approbation avec cette personne avant d'accepter.", "Los dispositivos de la cuenta {0} cambiaron. El dispositivo {1} quiere unirse. Compara el código de aprobación con esa persona antes de aceptar."],
    ["The devices of account {0} changed. An owner or admin accepts the reset after comparing an approval code with that person.", "Les appareils du compte {0} ont changé. Un propriétaire ou un administrateur accepte la réinitialisation après avoir comparé un code d'approbation avec cette personne.", "Los dispositivos de la cuenta {0} cambiaron. Un propietario o administrador acepta el restablecimiento tras comparar un código de aprobación con esa persona."],
    ["Your workspaces name two different device lists for account {0}. Ask that person whether they reset their devices.", "Vos espaces de travail indiquent deux listes d'appareils différentes pour le compte {0}. Demandez à cette personne si elle a réinitialisé ses appareils.", "Tus espacios de trabajo indican dos listas de dispositivos distintas para la cuenta {0}. Pregunta a esa persona si restableció sus dispositivos."],
    ["Noura stopped trusting the device list of account {0}, so shared workspaces wait until the server is repaired or they reset their devices.", "Noura ne fait plus confiance à la liste d'appareils du compte {0}. Les espaces de travail partagés attendent la réparation du serveur ou la réinitialisation de ses appareils.", "Noura dejó de confiar en la lista de dispositivos de la cuenta {0}. Los espacios compartidos esperan a que se repare el servidor o a que restablezca sus dispositivos."],
    ["That request ended.", "Cette demande a pris fin.", "Esa solicitud terminó."],
    ["No approval is open.", "Aucune approbation n'est en cours.", "No hay ninguna aprobación abierta."],
    ["No removal is open.", "Aucun retrait n'est en cours.", "No hay ninguna eliminación abierta."],
    ["Your role can undo it.", "Votre rôle permet de l'annuler.", "Tu rol puede deshacerlo."],
    ["Your role can't undo it.", "Votre rôle ne permet pas de l'annuler.", "Tu rol no puede deshacerlo."],
    ["{by} {1} in workspace {workspace}, and that stays. {undo}", "{by} {1!} dans l'espace de travail {workspace}, et cela reste. {undo!}", "{by} {1!} en el espacio de trabajo {workspace}, y eso se mantiene. {undo!}"],
    ["No kit replacement is open.", "Aucun remplacement de trousse n'est en cours.", "No hay ningún reemplazo de kit abierto."],
    ["No recovery is open.", "Aucune récupération n'est en cours.", "No hay ninguna recuperación abierta."],
    ["Open the invitation first.", "Ouvrez d'abord l'invitation.", "Primero abre la invitación."],
    ["You haven't joined a workspace.", "Vous n'avez rejoint aucun espace de travail.", "No te has unido a ningún espacio de trabajo."],
    ["Choose an empty folder for the workspace.", "Choisissez un dossier vide pour l'espace de travail.", "Elige una carpeta vacía para el espacio de trabajo."],
    ["Ask for a new code first.", "Demandez d'abord un nouveau code.", "Primero pide un código nuevo."],
    ["That workspace no longer waits.", "Cet espace de travail n'attend plus.", "Ese espacio de trabajo ya no está en espera."],
    ["That acceptance ended.", "Cette acceptation a pris fin.", "Esa aceptación terminó."],
    ["Noura couldn't open your web browser.", "Noura n'a pas pu ouvrir votre navigateur web.", "Noura no pudo abrir tu navegador web."],
    ["The approval didn't match your invitation. Ask for a new link.", "L'approbation ne correspond pas à votre invitation. Demandez un nouveau lien.", "La aprobación no coincide con tu invitación. Pide un enlace nuevo."],
    ["Sign in first.", "Connectez-vous d'abord.", "Primero inicia sesión."],
    // account/members.rs
    ["This workspace has 100 open invitations. Revoke one to make room.", "Cet espace de travail a 100 invitations en attente. Révoquez-en une pour faire de la place.", "Este espacio de trabajo tiene 100 invitaciones abiertas. Revoca una para hacer sitio."],
    ["The approval timed out after 10 minutes. Choose Approve to start again.", "L'approbation a expiré après 10 minutes. Choisissez Approuver pour recommencer.", "La aprobación caducó a los 10 minutos. Elige Aprobar para empezar de nuevo."],
    ["That restricted folder is gone.", "Ce dossier restreint n'existe plus.", "Esa carpeta restringida ya no existe."],
    ["Copied the {0} invitation link.", "Lien d'invitation copié pour le rôle {0!}.", "Se copió el enlace de invitación para el rol {0!}."],
    ["Noura copied the invitation link.", "Noura a copié le lien d'invitation.", "Noura copió el enlace de invitación."],
    ["Invitation revoked", "Invitation révoquée", "Invitación revocada"],
    ["Role changed to {0}.", "Nouveau rôle : {0!}.", "Rol nuevo: {0!}."],
    ["Member removed.", "Membre retiré.", "Miembro quitado."],
    ["They're the owner. You're an admin now.", "Cette personne est propriétaire. Vous êtes maintenant administrateur.", "Esa persona es propietaria. Ahora eres administrador."],
    ["You left the workspace.", "Vous avez quitté l'espace de travail.", "Saliste del espacio de trabajo."],
    ["Member added", "Membre ajouté", "Miembro agregado"],
    ["Restricted {path}. Only you can read it for now.", "{path} est maintenant restreint. Pour l'instant, vous seul pouvez le lire.", "Se restringió {path}. Por ahora solo tú puedes leerla."],
    ["Access granted", "Accès accordé", "Acceso concedido"],
    ["Access removed.", "Accès retiré.", "Acceso quitado."],
    ["Folder transferred.", "Dossier transféré.", "Carpeta transferida."],
    ["Restriction deleted. Devices hold its files until you confirm where they go.", "Restriction supprimée. Les appareils retiennent ses fichiers jusqu'à ce que vous confirmiez leur destination.", "Restricción eliminada. Los dispositivos retienen sus archivos hasta que confirmes adónde van."],
    ["You confirmed the move.", "Vous avez confirmé le déplacement.", "Confirmaste el movimiento."],
    ["Confirmed", "Confirmé", "Confirmado"],
    // account/share.rs
    ["Only owners and admins of this workspace can share notes.", "Seuls les propriétaires et les administrateurs de cet espace de travail peuvent partager des notes.", "Solo los propietarios y administradores de este espacio de trabajo pueden compartir notas."],
    ["This workspace has 1,000 active links. Revoke one to make room.", "Cet espace de travail a 1 000 liens actifs. Révoquez-en un pour faire de la place.", "Este espacio de trabajo tiene 1.000 enlaces activos. Revoca uno para hacer sitio."],
    ["That link was revoked or expired.", "Ce lien a été révoqué ou a expiré.", "Ese enlace se revocó o caducó."],
    ["Turn on sync to share notes.", "Activez la synchronisation pour partager des notes.", "Activa la sincronización para compartir notas."],
    ["Share this note once it syncs.", "Partagez cette note une fois synchronisée.", "Comparte esta nota cuando se sincronice."],
    ["Can't reach the sync server yet. Try again in a moment.", "Impossible de joindre le serveur de synchronisation pour l'instant. Réessayez dans un instant.", "Aún no se puede conectar con el servidor de sincronización. Inténtalo de nuevo en un momento."],
    ["Link copied. It expires {0}.", "Lien copié. Il expire le {0}.", "Enlace copiado. Caduca el {0}."],
    ["Link copied.", "Lien copié.", "Enlace copiado."],
    ["Link updated to the current note.", "Le lien pointe maintenant vers la version actuelle de la note.", "El enlace se actualizó a la nota actual."],
    ["Link revoked", "Lien révoqué", "Enlace revocado"],
    ["device {0}, which left the workspace", "l'appareil {0}, qui a quitté l'espace de travail", "el dispositivo {0}, que salió del espacio de trabajo"],
    ["Link {0} from {from}", "Lien {0} créé sur {from!}", "Enlace {0} creado en {from!}"],
    // ai.rs
    ["Noura can't read its AI provider settings on this computer, so it left them as they were.", "Noura ne peut pas lire les réglages de ses fournisseurs d'IA sur cet ordinateur et les a laissés tels quels.", "Noura no puede leer los ajustes de sus proveedores de IA en este equipo, así que los dejó como estaban."],
    ["That provider isn't set up anymore.", "Ce fournisseur n'est plus configuré.", "Ese proveedor ya no está configurado."],
    ["The provider doesn't offer that model.", "Le fournisseur n'offre pas ce modèle.", "El proveedor no ofrece ese modelo."],
    ["Choose another model for the provider before you hide this one.", "Choisissez un autre modèle pour le fournisseur avant de masquer celui-ci.", "Elige otro modelo para el proveedor antes de ocultar este."],
    ["Give the context window as a number of tokens above zero.", "Indiquez la fenêtre de contexte en nombre de jetons supérieur à zéro.", "Indica la ventana de contexto con un número de tokens mayor que cero."],
    ["The Orb's file can't be read.", "Le fichier de l'Orb est illisible.", "No se puede leer el archivo del Orb."],
    ["No MCP servers or plugin tools are allowed for this run.", "Aucun serveur MCP ni outil de plugin n'est autorisé pour cette exécution.", "No hay servidores MCP ni herramientas de plugins permitidos para esta ejecución."],
    ["Unknown MCP tool.", "Outil MCP inconnu.", "Herramienta MCP desconocida."],
    ["Noura couldn't save this setting. Try again.", "Noura n'a pas pu enregistrer ce réglage. Réessayez.", "Noura no pudo guardar este ajuste. Inténtalo de nuevo."],
    ["Open the workspace again.", "Ouvrez de nouveau l'espace de travail.", "Vuelve a abrir el espacio de trabajo."],
    ["The pending approval is malformed.", "L'approbation en attente est mal formée.", "La aprobación pendiente tiene un formato incorrecto."],
    ["Approve Always on the computer running this Orb.", "Choisissez Toujours autoriser sur l'ordinateur qui exécute cet Orb.", "Elige Permitir siempre en el equipo que ejecuta este Orb."],
    ["No workspace is open.", "Aucun espace de travail n'est ouvert.", "No hay ningún espacio de trabajo abierto."],
    ["The message is empty.", "Le message est vide.", "El mensaje está vacío."],
    ["This chat has no message of yours to answer again.", "Ce chat n'a aucun message de vous auquel répondre de nouveau.", "Este chat no tiene ningún mensaje tuyo que responder de nuevo."],
    ["Noura takes up an Orb's runs by itself.", "C'est Noura qui reprend les exécutions d'un Orb.", "Es Noura quien retoma las ejecuciones de un Orb."],
    ["This chat is still answering your last message.", "Ce chat répond encore à votre dernier message.", "Este chat aún está respondiendo tu último mensaje."],
    ["The tool name “{0}” isn't valid or repeats.", "Le nom d'outil « {0} » n'est pas valide ou est déjà utilisé.", "El nombre de herramienta «{0}» no es válido o está repetido."],
    ["The input schema of the tool {0} isn't a JSON Schema.", "Le schéma d'entrée de l'outil {0} n'est pas un schéma JSON.", "El esquema de entrada de la herramienta {0} no es un esquema JSON."],
    ["The provider isn't set up or turned on anymore.", "Le fournisseur n'est plus configuré ou activé.", "El proveedor ya no está configurado o activado."],
    ["Couldn't read the provider's key from the credential store.", "Impossible de lire la clé du fournisseur dans le trousseau.", "No se pudo leer la clave del proveedor en el almacén de credenciales."],
    ["Use HTTPS, or HTTP only for a server on this computer.", "Utilisez HTTPS, ou HTTP seulement pour un serveur sur cet ordinateur.", "Usa HTTPS, o HTTP solo para un servidor en este equipo."],
    ["LM Studio isn't running at this address.", "LM Studio ne tourne pas à cette adresse.", "LM Studio no está abierto en esta dirección."],
    ["LM Studio refused the API key.", "LM Studio a refusé la clé API.", "LM Studio rechazó la clave de API."],
    ["Enter a valid http:// or https:// address.", "Saisissez une adresse http:// ou https:// valide.", "Introduce una dirección http:// o https:// válida."],
    ["Couldn't load models from LM Studio.", "Impossible de charger les modèles depuis LM Studio.", "No se pudieron cargar los modelos desde LM Studio."],
    ["The chat changed elsewhere, so the answer wasn't saved.", "Le chat a changé ailleurs : la réponse n'a pas été enregistrée.", "El chat cambió en otro lugar, así que la respuesta no se guardó."],
    ["The provider stopped early. Try again.", "Le fournisseur s'est arrêté trop tôt. Réessayez.", "El proveedor se detuvo antes de tiempo. Inténtalo de nuevo."],
    ["The provider didn't accept the key. Update it in Settings > Plugins.", "Le fournisseur n'a pas accepté la clé. Mettez-la à jour dans Réglages > Extensions.", "El proveedor no aceptó la clave. Actualízala en Ajustes > Complementos."],
    ["The provider has no key yet. Add one in Settings > Plugins.", "Le fournisseur n'a pas encore de clé. Ajoutez-en une dans Réglages > Extensions.", "El proveedor aún no tiene clave. Agrega una en Ajustes > Complementos."],
    ["The provider account is out of credit. Check its billing.", "Le compte du fournisseur n'a plus de crédit. Vérifiez sa facturation.", "La cuenta del proveedor no tiene crédito. Revisa su facturación."],
    ["The provider is limiting requests. Try again in a minute.", "Le fournisseur limite les requêtes. Réessayez dans une minute.", "El proveedor está limitando las solicitudes. Inténtalo de nuevo en un minuto."],
    ["The provider account can't use this model. Pick another one.", "Le compte du fournisseur n'a pas accès à ce modèle. Choisissez-en un autre.", "La cuenta del proveedor no puede usar este modelo. Elige otro."],
    ["The provider doesn't offer this model anymore. Pick another one.", "Le fournisseur n'offre plus ce modèle. Choisissez-en un autre.", "El proveedor ya no ofrece este modelo. Elige otro."],
    ["This chat is too long for the model. Start a new chat.", "Ce chat est trop long pour le modèle. Démarrez un nouveau chat.", "Este chat es demasiado largo para el modelo. Inicia un chat nuevo."],
    ["The provider is down or busy. Try again in a few minutes.", "Le fournisseur est en panne ou occupé. Réessayez dans quelques minutes.", "El proveedor no funciona o está ocupado. Inténtalo de nuevo en unos minutos."],
    ["The program that runs the model isn't running on this computer. Start it, then try again.", "Le programme qui fait tourner le modèle n'est pas ouvert sur cet ordinateur. Lancez-le, puis réessayez.", "El programa que ejecuta el modelo no está abierto en este equipo. Ábrelo e inténtalo de nuevo."],
    ["Noura couldn't reach the provider. Check your connection.", "Noura n'a pas pu joindre le fournisseur. Vérifiez votre connexion.", "Noura no pudo conectar con el proveedor. Revisa tu conexión."],
    ["The connection to the provider dropped. Try again.", "La connexion au fournisseur a été coupée. Réessayez.", "Se cortó la conexión con el proveedor. Inténtalo de nuevo."],
    ["The ChatGPT plan has no usage left for Noura.", "Le forfait ChatGPT n'a plus d'utilisation disponible pour Noura.", "Al plan de ChatGPT no le queda uso para Noura."],
    ["Noura is signed out of ChatGPT. Sign in again in Settings > Plugins.", "Noura n'a plus accès à ChatGPT. Reconnectez-vous dans Réglages > Extensions.", "Noura cerró sesión en ChatGPT. Vuelve a iniciar sesión en Ajustes > Complementos."],
    ["You turned off a plugin this answer relied on.", "Vous avez désactivé une extension dont cette réponse avait besoin.", "Desactivaste un complemento que esta respuesta necesitaba."],
    ["The provider couldn't answer. Send a message to continue.", "Le fournisseur n'a pas pu répondre. Envoyez un message pour continuer.", "El proveedor no pudo responder. Envía un mensaje para continuar."],
    ["Noura couldn't write to this chat's files.", "Noura n'a pas pu écrire dans les fichiers de ce chat.", "Noura no pudo escribir en los archivos de este chat."],
    ["Noura couldn't finish this answer.", "Noura n'a pas pu terminer cette réponse.", "Noura no pudo terminar esta respuesta."],
    ["Give the chat a name.", "Donnez un nom au chat.", "Ponle un nombre al chat."],
    ["Noura couldn't save the approval.", "Noura n'a pas pu enregistrer l'approbation.", "Noura no pudo guardar la aprobación."],
    ["This chat isn't downloaded yet. Try again once it is.", "Ce chat n'est pas encore téléchargé. Réessayez quand il le sera.", "Este chat aún no se ha descargado. Inténtalo de nuevo cuando lo esté."],
    ["Give the provider a model.", "Donnez un modèle au fournisseur.", "Asigna un modelo al proveedor."],
    ["Choose one of the kinds Noura offers.", "Choisissez un des types offerts par Noura.", "Elige uno de los tipos que ofrece Noura."],
    ["Couldn't reach the credential store.", "Impossible d'accéder au trousseau.", "No se pudo acceder al almacén de credenciales."],
    ["Enter the key.", "Entrez la clé.", "Escribe la clave."],
    ["Turn the provider on first.", "Activez d'abord le fournisseur.", "Primero activa el proveedor."],
    ["Noura runs an Orb's tool calls itself.", "C'est Noura qui exécute les appels d'outils d'un Orb.", "Es Noura quien ejecuta las llamadas a herramientas de un Orb."],
    ["Send a first message to save this chat.", "Envoyez un premier message pour enregistrer ce chat.", "Envía un primer mensaje para guardar este chat."],
    // ai/activity.rs
    ["This run is still working.", "Cette exécution est encore en cours.", "Esta ejecución sigue en curso."],
    ["This run's record has lines Noura can't read, so it can't be undone.", "Le journal de cette exécution contient des lignes que Noura ne peut pas lire. Impossible de défaire ses modifications.", "El registro de esta ejecución tiene líneas que Noura no puede leer, así que no se puede deshacer."],
    ["This device no longer keeps what this run changed.", "Cet appareil ne garde plus ce que cette exécution a modifié.", "Este dispositivo ya no conserva lo que cambió esta ejecución."],
    ["Noura couldn't undo this run.", "Noura n'a pas pu défaire les modifications de cette exécution.", "Noura no pudo deshacer esta ejecución."],
    // ai/browser_pane.rs
    ["Take over before you use the browser.", "Prenez le contrôle avant d'utiliser le navigateur.", "Toma el control antes de usar el navegador."],
    // ai/chatgpt.rs
    ["Needs ChatGPT Plus or Pro.", "Nécessite ChatGPT Plus ou Pro.", "Requiere ChatGPT Plus o Pro."],
    ["Noura couldn't open your browser to sign in.", "Noura n'a pas pu ouvrir votre navigateur pour la connexion.", "Noura no pudo abrir tu navegador para iniciar sesión."],
    ["Signed out here, but ChatGPT didn't confirm it, so disconnect Noura in ChatGPT settings.", "Déconnecté ici, mais ChatGPT ne l'a pas confirmé. Déconnectez Noura dans les réglages de ChatGPT.", "Se cerró la sesión aquí, pero ChatGPT no lo confirmó. Desconecta Noura en los ajustes de ChatGPT."],
    ["ChatGPT didn't share a plan, so sign in with ChatGPT Plus or Pro.", "ChatGPT n'a pas indiqué de forfait. Connectez-vous avec ChatGPT Plus ou Pro.", "ChatGPT no indicó ningún plan. Inicia sesión con ChatGPT Plus o Pro."],
    ["ChatGPT refused the sign-in, so check that you have ChatGPT Plus or Pro.", "ChatGPT a refusé la connexion. Vérifiez que vous avez ChatGPT Plus ou Pro.", "ChatGPT rechazó el inicio de sesión. Comprueba que tengas ChatGPT Plus o Pro."],
    ["The sign-in timed out, so choose Sign in with ChatGPT again.", "La connexion a expiré. Choisissez de nouveau Se connecter avec ChatGPT.", "El inicio de sesión caducó. Vuelve a elegir Iniciar sesión con ChatGPT."],
    ["This ChatGPT account can't share its plan, so sign in with Plus or Pro or use an API key.", "Ce compte ChatGPT ne peut pas partager son forfait. Connectez-vous avec Plus ou Pro, ou utilisez une clé API.", "Esta cuenta de ChatGPT no puede compartir su plan. Inicia sesión con Plus o Pro, o usa una clave de API."],
    ["That's a different ChatGPT account, so sign in with the one you used before.", "C'est un autre compte ChatGPT. Connectez-vous avec celui que vous utilisiez.", "Es otra cuenta de ChatGPT. Inicia sesión con la que usabas antes."],
    ["Noura couldn't reach ChatGPT, so check your connection.", "Noura n'a pas pu joindre ChatGPT. Vérifiez votre connexion.", "Noura no pudo conectar con ChatGPT. Revisa tu conexión."],
    ["Noura couldn't save the sign-in to the keychain, so try again.", "Noura n'a pas pu enregistrer la connexion dans le trousseau. Réessayez.", "Noura no pudo guardar el inicio de sesión en el llavero. Inténtalo de nuevo."],
    ["The ChatGPT sign-in didn't finish, so try again.", "La connexion à ChatGPT n'a pas abouti. Réessayez.", "El inicio de sesión en ChatGPT no terminó. Inténtalo de nuevo."],
    // ai/complete.rs
    ["Add an AI provider in Settings first.", "Ajoutez d'abord un fournisseur d'IA dans les réglages.", "Primero agrega un proveedor de IA en Ajustes."],
    ["The provider took too long to answer. Try again.", "Le fournisseur a mis trop de temps à répondre. Réessayez.", "El proveedor tardó demasiado en responder. Inténtalo de nuevo."],
    ["The request stopped.", "La requête s'est arrêtée.", "La solicitud se detuvo."],
    ["The provider's answer wasn't the JSON Noura asked for. Try again.", "La réponse du fournisseur n'était pas le JSON demandé par Noura. Réessayez.", "La respuesta del proveedor no era el JSON que pidió Noura. Inténtalo de nuevo."],
    // ai/flow.rs
    ["a tool", "un outil", "una herramienta"],
    // ai/home.rs
    ["Set up a model first.", "Configurez d'abord un modèle.", "Primero configura un modelo."],
    // ai/location.rs
    ["Noura Cloud", "Noura Cloud", "Noura Cloud"],
    ["Moving…", "Déplacement…", "Moviendo…"],
    ["Runner {0}", "Exécuteur {0}", "Ejecutor {0}"],
    ["Computer {0}", "Ordinateur {0}", "Equipo {0}"],
    ["Stays on {here} while it uses {app}.", "Reste sur {here!} tant qu'il utilise {app}.", "Se queda en {here!} mientras usa {app}."],
    ["Stays on {here} while it uses files outside the workspace.", "Reste sur {here!} tant qu'il utilise des fichiers hors de l'espace de travail.", "Se queda en {here!} mientras usa archivos fuera del espacio de trabajo."],
    ["Stays on {here} while it uses your browser.", "Reste sur {here!} tant qu'il utilise votre navigateur.", "Se queda en {here!} mientras usa tu navegador."],
    ["That place isn't available now.", "Cet endroit n'est pas accessible en ce moment.", "Ese lugar no está disponible ahora."],
    ["Stops `{command}`.", "Arrête `{command}`.", "Detiene `{command}`."],
    ["Signs out of {host}.", "Se déconnecte de {host}.", "Cierra sesión en {host}."],
    ["A move is under way.", "Un déplacement est en cours.", "Hay un traslado en curso."],
    ["Noura can't find this run.", "Noura ne trouve pas cette exécution.", "Noura no encuentra esta ejecución."],
    ["That place isn't allowed for this Orb.", "Cet endroit n'est pas autorisé pour cet Orb.", "Ese lugar no está permitido para este Orb."],
    ["There is no move to confirm.", "Aucun déplacement à confirmer.", "No hay ningún traslado por confirmar."],
    ["Another device moved this run first.", "Un autre appareil a déjà déplacé cette exécution.", "Otro dispositivo movió esta ejecución antes."],
    ["Noura can't reach the server to move it.", "Noura ne peut pas joindre le serveur pour la déplacer.", "Noura no puede conectar con el servidor para moverla."],
    ["Noura couldn't hand this run over.", "Noura n'a pas pu transférer cette exécution.", "Noura no pudo transferir esta ejecución."],
    ["Moved to {destination_name} while {1} slept.", "Déplacée vers {destination_name!} pendant la veille de {1!}.", "Se movió a {destination_name!} mientras {1!} estaba en reposo."],
    ["Moved to {destination_name}.", "Déplacée vers {destination_name!}.", "Se movió a {destination_name!}."],
    ["Noura couldn't save where the run went.", "Noura n'a pas pu enregistrer la nouvelle destination de l'exécution.", "Noura no pudo guardar adónde fue la ejecución."],
    // ai/mcp.rs
    ["Use lowercase letters, digits, and hyphens for the MCP server ID.", "Utilisez des lettres minuscules, des chiffres et des traits d'union pour l'identifiant du serveur MCP.", "Usa minúsculas, dígitos y guiones para el ID del servidor MCP."],
    ["Noura uses this ID for the plugins' tools. Choose another.", "Noura réserve cet identifiant aux outils des plugins. Choisissez-en un autre.", "Noura reserva este ID para las herramientas de los plugins. Elige otro."],
    ["Noura couldn't run this tool.", "Noura n'a pas pu exécuter cet outil.", "Noura no pudo ejecutar esta herramienta."],
    ["Set timeout_ms between 1 and 300000.", "Réglez timeout_ms entre 1 et 300000.", "Define timeout_ms entre 1 y 300000."],
    ["Provide a command for the stdio MCP server.", "Indiquez une commande pour le serveur MCP stdio.", "Indica un comando para el servidor MCP stdio."],
    ["The env key `{key}` isn't allowed.", "La clé d'environnement `{key}` n'est pas autorisée.", "La clave de entorno `{key}` no está permitida."],
    ["Enter a valid URL for the MCP server.", "Entrez une URL valide pour le serveur MCP.", "Escribe una URL válida para el servidor MCP."],
    ["Remote MCP servers must use https:// (http:// is allowed only on loopback).", "Les serveurs MCP distants doivent utiliser https:// (http:// n'est autorisé qu'en boucle locale).", "Los servidores MCP remotos deben usar https:// (http:// solo se permite en loopback)."],
    ["The header key `{key}` isn't allowed.", "La clé d'en-tête `{key}` n'est pas autorisée.", "La clave de encabezado `{key}` no está permitida."],
    ["Provide a valid keychain key name for oauth.", "Indiquez un nom de clé de trousseau valide pour oauth.", "Indica un nombre de clave de llavero válido para oauth."],
    ["Couldn't connect to MCP server `{server}`: {why}.", "Connexion impossible au serveur MCP `{server}` : {why}.", "No se pudo conectar con el servidor MCP `{server}`: {why}."],
    ["Noura couldn't mark this run as holding a server's text.", "Noura n'a pas pu marquer cette exécution comme contenant du texte d'un serveur.", "Noura no pudo marcar esta ejecución como portadora de texto de un servidor."],
    ["Noura can't find this program. Install it, or type its full path.", "Noura ne trouve pas ce programme. Installez-le ou entrez son chemin complet.", "Noura no encuentra este programa. Instálalo o escribe su ruta completa."],
    ["The program didn't answer as an MCP server. Check the command and its keys.", "Le programme n'a pas répondu comme un serveur MCP. Vérifiez la commande et ses clés.", "El programa no respondió como un servidor MCP. Revisa el comando y sus claves."],
    ["This server needs a key. Add it and try again.", "Ce serveur demande une clé. Ajoutez-la et réessayez.", "Este servidor necesita una clave. Agrégala e inténtalo de nuevo."],
    ["The server didn't accept the key. Check it and try again.", "Le serveur n'a pas accepté la clé. Vérifiez-la et réessayez.", "El servidor no aceptó la clave. Revísala e inténtalo de nuevo."],
    ["Sign in to use this server.", "Connectez-vous pour utiliser ce serveur.", "Inicia sesión para usar este servidor."],
    ["Noura can't sign in to this server. Add a key instead.", "Noura ne peut pas se connecter à ce serveur. Ajoutez plutôt une clé.", "Noura no puede iniciar sesión en este servidor. Agrega una clave en su lugar."],
    ["The sign-in didn't finish. Try again.", "La connexion n'a pas abouti. Réessayez.", "No se completó el inicio de sesión. Inténtalo de nuevo."],
    ["Noura couldn't reach the server. Check the address and your connection.", "Noura n'a pas pu joindre le serveur. Vérifiez l'adresse et votre connexion.", "Noura no pudo conectar con el servidor. Revisa la dirección y tu conexión."],
    ["The server took too long to answer. Try again.", "Le serveur a mis trop de temps à répondre. Réessayez.", "El servidor tardó demasiado en responder. Inténtalo de nuevo."],
    ["The server is down or busy. Try again in a few minutes.", "Le serveur est en panne ou occupé. Réessayez dans quelques minutes.", "El servidor no funciona o está ocupado. Inténtalo de nuevo en unos minutos."],
    ["The server moved to another address. Get the new one and type it here.", "Le serveur a changé d'adresse. Trouvez la nouvelle et entrez-la ici.", "El servidor cambió de dirección. Busca la nueva y escríbela aquí."],
    ["Noura can't use addresses that end in /sse. Try the one that ends in /mcp.", "Noura ne peut pas utiliser les adresses qui se terminent par /sse. Essayez celle qui se termine par /mcp.", "Noura no puede usar direcciones que terminan en /sse. Prueba la que termina en /mcp."],
    ["No MCP server answers at this address. Check it and try again.", "Aucun serveur MCP ne répond à cette adresse. Vérifiez-la et réessayez.", "Ningún servidor MCP responde en esta dirección. Revísala e inténtalo de nuevo."],
    ["This server isn't in Noura anymore. Close this and add it again.", "Ce serveur n'est plus dans Noura. Fermez cette fenêtre et ajoutez-le de nouveau.", "Este servidor ya no está en Noura. Cierra esta ventana y agrégalo de nuevo."],
    ["Noura couldn't save the key in your keychain. Try again.", "Noura n'a pas pu enregistrer la clé dans votre trousseau. Réessayez.", "Noura no pudo guardar la clave en tu llavero. Inténtalo de nuevo."],
    // ai/mcp/setup.rs
    ["Noura can't read this JSON. Copy all of it, from the first brace to the last.", "Noura ne peut pas lire ce JSON. Copiez-le en entier, de la première accolade à la dernière.", "Noura no puede leer este JSON. Cópialo entero, de la primera llave a la última."],
    ["This JSON holds no MCP server.", "Ce JSON ne contient aucun serveur MCP.", "Este JSON no contiene ningún servidor MCP."],
    ["Type a name.", "Entrez un nom.", "Escribe un nombre."],
    ["Type a shorter name in plain characters.", "Entrez un nom plus court en caractères simples.", "Escribe un nombre más corto con caracteres simples."],
    ["The command holds characters that don't show. Type it again.", "La commande contient des caractères invisibles. Entrez-la de nouveau.", "El comando contiene caracteres invisibles. Escríbelo de nuevo."],
    ["Type the command that starts the program.", "Entrez la commande qui démarre le programme.", "Escribe el comando que inicia el programa."],
    ["The command has a quote that doesn't close.", "La commande contient un guillemet qui ne se ferme pas.", "El comando tiene una comilla sin cerrar."],
    ["Two keys are named {name}. Rename one.", "Deux clés s'appellent {name}. Renommez-en une.", "Dos claves se llaman {name}. Cambia el nombre de una."],
    ["Two keys have the same name. Rename one.", "Deux clés ont le même nom. Renommez-en une.", "Dos claves tienen el mismo nombre. Cambia el nombre de una."],
    ["Type the value of {name}, or remove it.", "Entrez la valeur de {name}, ou retirez cette clé.", "Escribe el valor de {name} o quita la clave."],
    ["The value of {name} has a line break. Paste it again.", "La valeur de {name} contient un saut de ligne. Collez-la de nouveau.", "El valor de {name} tiene un salto de línea. Pégalo de nuevo."],
    ["The value of {name} has characters a key can't hold. Paste it again.", "La valeur de {name} contient des caractères non permis. Collez-la de nouveau.", "El valor de {name} tiene caracteres no permitidos. Pégalo de nuevo."],
    ["A program can't take a key named \u{201c}{name}\u{201d}. Use capital letters, digits and underscores.", "Un programme ne peut pas recevoir une clé nommée «\u{a0}{name}\u{a0}». Utilisez des majuscules, des chiffres et des traits de soulignement.", "Un programa no puede recibir una clave llamada «{name}». Usa mayúsculas, dígitos y guiones bajos."],
    ["A server can't take a key named \u{201c}{name}\u{201d}. Use letters, digits and hyphens.", "Un serveur ne peut pas recevoir une clé nommée «\u{a0}{name}\u{a0}». Utilisez des lettres, des chiffres et des traits d'union.", "Un servidor no puede recibir una clave llamada «{name}». Usa letras, dígitos y guiones."],
    ["Add a key named {hole} with its value.", "Ajoutez une clé nommée {hole} avec sa valeur.", "Agrega una clave llamada {hole} con su valor."],
    ["Take the name and password out of the address, and add them as a key.", "Retirez le nom et le mot de passe de l'adresse, et ajoutez-les comme clé.", "Quita el nombre y la contraseña de la dirección y agrégalos como clave."],
    ["Type the server's web address, such as https://example.com/mcp.", "Entrez l'adresse Web du serveur, comme https://example.com/mcp.", "Escribe la dirección web del servidor, como https://example.com/mcp."],
    ["Use an address that starts with https. Plain http only works for this computer.", "Utilisez une adresse qui commence par https. Le http simple ne fonctionne que pour cet ordinateur.", "Usa una dirección que empiece por https. El http simple solo funciona para este equipo."],
    // ai/mcp/saving.rs
    // ai/run/gates.rs, about an MCP server's tool
    ["{name} added or changed this tool.", "{name} a ajouté ou modifié cet outil.", "{name} agregó o cambió esta herramienta."],
    ["MCP server not found.", "Serveur MCP introuvable.", "No se encontró el servidor MCP."],
    ["Add this MCP server before saving a secret.", "Ajoutez ce serveur MCP avant d'enregistrer un secret.", "Agrega este servidor MCP antes de guardar un secreto."],
    ["Add this key name to the server config first.", "Ajoutez d'abord ce nom de clé à la configuration du serveur.", "Primero agrega este nombre de clave a la configuración del servidor."],
    ["Couldn't save the MCP secret in the keychain.", "Impossible d'enregistrer le secret MCP dans le trousseau.", "No se pudo guardar el secreto de MCP en el llavero."],
    ["Couldn't remove the MCP secret from the keychain.", "Impossible de retirer le secret MCP du trousseau.", "No se pudo quitar el secreto de MCP del llavero."],
    ["MCP server `{want}` isn't allowed for this run.", "Le serveur MCP `{want}` n'est pas autorisé pour cette exécution.", "El servidor MCP `{want}` no está permitido para esta ejecución."],
    ["Tool `{tool_name}` wasn't found on `{server_id}`.", "L'outil `{tool_name}` est introuvable sur `{server_id}`.", "No se encontró la herramienta `{tool_name}` en `{server_id}`."],
    ["Tool arguments must be a JSON object.", "Les arguments de l'outil doivent être un objet JSON.", "Los argumentos de la herramienta deben ser un objeto JSON."],
    ["MCP tool `{server_id}/{tool_name}` timed out.", "L'outil MCP `{server_id}/{tool_name}` a mis trop de temps à répondre.", "La herramienta MCP `{server_id}/{tool_name}` tardó demasiado."],
    ["MCP tool `{server_id}/{tool_name}` failed.", "L'outil MCP `{server_id}/{tool_name}` a échoué.", "La herramienta MCP `{server_id}/{tool_name}` falló."],
    ["Couldn't encode the MCP tool response.", "Impossible d'encoder la réponse de l'outil MCP.", "No se pudo codificar la respuesta de la herramienta MCP."],
    ["MCP server `{server_id}` isn't configured.", "Le serveur MCP `{server_id}` n'est pas configuré.", "El servidor MCP `{server_id}` no está configurado."],
    ["Tool `{tool_name}` is blocked on MCP server `{server_id}`.", "L'outil `{tool_name}` est bloqué sur le serveur MCP `{server_id}`.", "La herramienta `{tool_name}` está bloqueada en el servidor MCP `{server_id}`."],
    ["Couldn't create AI settings folder.", "Impossible de créer le dossier des réglages IA.", "No se pudo crear la carpeta de ajustes de IA."],
    ["Couldn't serialize MCP server settings.", "Impossible de préparer les réglages du serveur MCP.", "No se pudieron preparar los ajustes del servidor MCP."],
    ["Couldn't save MCP server settings.", "Impossible d'enregistrer les réglages du serveur MCP.", "No se pudieron guardar los ajustes del servidor MCP."],
    ["This MCP call was denied.", "Cet appel MCP a été refusé.", "Esta llamada MCP se rechazó."],
    // ai/plugin_tools.rs
    ["No plugin tool `{name}` is offered to this run.", "Aucun outil de plugin `{name}` n'est proposé à cette exécution.", "Esta ejecución no dispone de la herramienta de plugin `{name}`."],
    ["This call was denied.", "Cet appel a été refusé.", "Esta llamada se rechazó."],
    // ai/orbs.rs
    ["Orbs run on a paired computer or runner, not on this phone.", "Les Orbs s'exécutent sur un ordinateur ou un exécuteur jumelé, pas sur ce téléphone.", "Los Orbs se ejecutan en un equipo o ejecutor vinculado, no en este teléfono."],
    ["This Orb's file breaks the format ({problem}), so it doesn't run.", "Le fichier de cet Orb ne respecte pas le format ({problem}), et l'Orb ne s'exécute pas.", "El archivo de este Orb no cumple el formato ({problem}), así que no se ejecuta."],
    ["This can only be allowed for now.", "Ceci ne peut être autorisé que pour cette fois.", "Esto solo se puede permitir por ahora."],
    ["This Orb needs no review.", "Cet Orb n'a pas besoin de vérification.", "Este Orb no necesita revisión."],
    ["Give the Orb a name.", "Donnez un nom à l'Orb.", "Ponle un nombre al Orb."],
    ["Add this variable to the Orb's env list and approve it first.", "Ajoutez d'abord cette variable à la liste env de l'Orb et approuvez-la.", "Primero agrega esta variable a la lista env del Orb y apruébala."],
    ["Couldn't save the secret in the keychain.", "Impossible d'enregistrer le secret dans le trousseau.", "No se pudo guardar el secreto en el llavero."],
    ["Couldn't remove the secret from the keychain.", "Impossible de retirer le secret du trousseau.", "No se pudo quitar el secreto del llavero."],
    ["This Orb is still working on its last message.", "Cet Orb travaille encore sur son dernier message.", "Este Orb sigue trabajando en su último mensaje."],
    ["This Orb waits for your answer to its question.", "Cet Orb attend votre réponse à sa question.", "Este Orb espera tu respuesta a su pregunta."],
    ["{0} Review it before it runs.", "{0!} Vérifiez-le avant de l'exécuter.", "{0!} Revísalo antes de que se ejecute."],
    ["This chat offers no tool by this name.", "Ce chat n'offre aucun outil de ce nom.", "Este chat no ofrece ninguna herramienta con ese nombre."],
    ["Noura has no tool by this name.", "Noura n'a aucun outil de ce nom.", "Noura no tiene ninguna herramienta con ese nombre."],
    ["The run ended.", "L'exécution a pris fin.", "La ejecución terminó."],
    ["Noura couldn't read the chat.", "Noura n'a pas pu lire le chat.", "Noura no pudo leer el chat."],
    ["A search needs a query.", "Une recherche a besoin d'une requête.", "Una búsqueda necesita una consulta."],
    ["A page read needs an https address.", "La lecture d'une page nécessite une adresse https.", "Leer una página requiere una dirección https."],
    ["{DEFAULT_ORB_TITLE} has no file, so it takes only a provider, a model and an effort.", "{DEFAULT_ORB_TITLE} n'a pas de fichier et n'accepte qu'un fournisseur, un modèle et un effort.", "{DEFAULT_ORB_TITLE} no tiene archivo, así que solo acepta un proveedor, un modelo y un esfuerzo."],
    ["Noura couldn't save that on this computer.", "Noura n'a pas pu enregistrer cela sur cet ordinateur.", "Noura no pudo guardar eso en este equipo."],
    ["Stop the Orb's run before you delete it.", "Arrêtez l'exécution de l'Orb avant de le supprimer.", "Detén la ejecución del Orb antes de eliminarlo."],
    // ai/orbs/panel.rs
    ["The default Orb doesn't take that.", "L'Orb par défaut n'accepte pas cela.", "El Orb predeterminado no acepta eso."],
    ["Review it first.", "Vérifiez-le d'abord.", "Revísalo primero."],
    // ai/orbs/triggers.rs
    ["when you last used Noura", "à votre dernière utilisation de Noura", "la última vez que usaste Noura"],
    // ai/questions.rs
    ["The answer is empty.", "La réponse est vide.", "La respuesta está vacía."],
    ["This question was answered already.", "Cette question a déjà reçu une réponse.", "Esta pregunta ya se respondió."],
    ["Another device is running this run.", "Un autre appareil exécute déjà ceci.", "Otro dispositivo tiene en marcha esta ejecución."],
    // app/waiting.rs
    ["Couldn't continue", "Impossible de continuer", "No se pudo continuar"],
    ["Couldn't do that", "Impossible de faire cela", "No se pudo hacer eso"],
    // ai/run/budgets.rs
    ["Waiting for your answer", "En attente de votre réponse", "Esperando tu respuesta"],
    ["This run isn't waiting.", "Cette exécution n'est pas en attente.", "Esta ejecución no está en espera."],
    ["This run waits for your answer to its question.", "Cette exécution attend votre réponse à sa question.", "Esta ejecución espera tu respuesta a su pregunta."],
    // ai/attachments.rs
    ["A message takes up to 20 files. Send these, then attach the rest.", "Un message accepte 20 fichiers au plus. Envoyez ceux-ci, puis joignez les autres.", "Un mensaje admite hasta 20 archivos. Envía estos y luego adjunta el resto."],
    ["“{name}” is no longer where it was. Remove it, or attach it again.", "« {name} » n'est plus au même endroit. Retirez-le ou joignez-le à nouveau.", "«{name}» ya no está donde estaba. Quítalo o adjúntalo de nuevo."],
    ["“{name}” is over 50 MB. Remove it, or attach a smaller file.", "« {name} » dépasse 50 Mo. Retirez-le ou joignez un fichier plus petit.", "«{name}» supera los 50 MB. Quítalo o adjunta un archivo más pequeño."],
    ["This workspace ignores files like “{name}”. Remove it to send your message.", "Cet espace de travail ignore les fichiers comme « {name} ». Retirez-le pour envoyer votre message.", "Este espacio de trabajo ignora archivos como «{name}». Quítalo para enviar tu mensaje."],
    ["“{name}” isn't a file anymore. Remove it, or attach it again.", "« {name} » n'est plus un fichier. Retirez-le ou joignez-le à nouveau.", "«{name}» ya no es un archivo. Quítalo o adjúntalo de nuevo."],
    ["“{name}” can't be read. Remove it, or attach it again.", "« {name} » est illisible. Retirez-le ou joignez-le à nouveau.", "«{name}» no se puede leer. Quítalo o adjúntalo de nuevo."],
    ["“{name}” couldn't be copied to the workspace. Remove it, or attach it again.", "« {name} » n'a pas pu être copié dans l'espace de travail. Retirez-le ou joignez-le à nouveau.", "«{name}» no se pudo copiar al espacio de trabajo. Quítalo o adjúntalo de nuevo."],
    // ai/run/driver.rs
    ["This Orb waits for review: its file asks for more than you approved.", "Cet Orb attend une vérification : son fichier demande plus que ce que vous avez approuvé.", "Este Orb espera revisión: su archivo pide más de lo que aprobaste."],
    // ai/run/gates.rs
    ["a note", "une note", "una nota"],
    ["another member", "un autre membre", "otro miembro"],
    ["a file", "un fichier", "un archivo"],
    ["After reading {path}, last edited by {who}.", "Après la lecture de {path}, modifié en dernier par {who!}.", "Después de leer {path}, editado por última vez por {who!}."],
    ["After reading {path}, a file from outside this workspace.", "Après la lecture de {path}, un fichier extérieur à cet espace de travail.", "Después de leer {path}, un archivo de fuera de este espacio de trabajo."],
    ["After reading {path}, a download.", "Après la lecture de {path}, un téléchargement.", "Después de leer {path}, una descarga."],
    ["a web page", "une page web", "una página web"],
    ["After reading {url}.", "Après la lecture de {url}.", "Después de leer {url}."],
    ["After a run whose record can't be read.", "Après une exécution dont le journal est illisible.", "Después de una ejecución cuyo registro no se puede leer."],
    ["After a web search.", "Après une recherche web.", "Después de una búsqueda web."],
    ["After reading a page.", "Après la lecture d'une page.", "Después de leer una página."],
    ["Stopped.", "Arrêté.", "Detenido."],
    ["Undo", "Annuler", "Deshacer"],
    ["Redo", "Rétablir", "Rehacer"],
    ["Rename", "Renommer", "Renombrar"],
    ["Tasks", "Tâches", "Tareas"],
    ["Projects", "Projets", "Proyectos"],
    ["Calendar", "Calendrier", "Calendario"],
    ["Transcription", "Transcription", "Transcripción"],
    ["Dictation", "Dictée", "Dictado"],
    ["Graph", "Graphe", "Grafo"],
    // app/speech.rs
    ["English", "Anglais", "Inglés"],
    ["French", "Français", "Francés"],
    ["German", "Allemand", "Alemán"],
    ["Spanish", "Espagnol", "Español"],
    ["Italian", "Italien", "Italiano"],
    ["Portuguese", "Portugais", "Portugués"],
    ["Dutch", "Néerlandais", "Neerlandés"],
    ["Polish", "Polonais", "Polaco"],
    ["Czech", "Tchèque", "Checo"],
    ["Swedish", "Suédois", "Sueco"],
    ["Danish", "Danois", "Danés"],
    ["Finnish", "Finnois", "Finés"],
    ["Greek", "Grec", "Griego"],
    ["Hungarian", "Hongrois", "Húngaro"],
    ["Romanian", "Roumain", "Rumano"],
    ["Russian", "Russe", "Ruso"],
    ["Ukrainian", "Ukrainien", "Ucraniano"],
    ["Turkish", "Turc", "Turco"],
    ["Arabic", "Arabe", "Árabe"],
    ["Hindi", "Hindi", "Hindi"],
    ["Japanese", "Japonais", "Japonés"],
    ["Korean", "Coréen", "Coreano"],
    ["Chinese", "Chinois", "Chino"],
    ["Vietnamese", "Vietnamien", "Vietnamita"],
    ["Indonesian", "Indonésien", "Indonesio"],
    ["a plugin", "une extension", "un complemento"],
    ["After using {name}.", "Après l'utilisation de {name!}.", "Después de usar {name!}."],
    ["After an MCP tool's result.", "Après le résultat d'un outil MCP.", "Después del resultado de una herramienta MCP."],
    ["After a command's output.", "Après la sortie d'une commande.", "Después de la salida de un comando."],
    ["After untrusted content ({other}).", "Après du contenu non fiable ({other}).", "Después de contenido no fiable ({other})."],
    ["After reading its instructions from another member.", "Après la lecture de ses instructions venant d'un autre membre.", "Después de leer sus instrucciones de otro miembro."],
    ["your workspace", "votre espace de travail", "tu espacio de trabajo"],
    ["After reading {source}, which {who} can't read.", "Après la lecture de {source!}, inaccessible à {who!}.", "Después de leer {source!}, sin acceso para {who!}."],
    ["Noura couldn't save this answer.", "Noura n'a pas pu enregistrer cette réponse.", "Noura no pudo guardar esta respuesta."],
    ["other members", "d'autres membres", "otros miembros"],
    ["Only on this computer", "Seulement sur cet ordinateur", "Solo en este equipo"],
    ["Sends text from {source} to {service}.", "Envoie du texte de {source!} à {service}.", "Envía texto de {source!} a {service}."],
    // ai/suggestions.rs
    ["Noura's settings changed on another device. Try again.", "Les réglages de Noura ont changé sur un autre appareil. Réessayez.", "Los ajustes de Noura cambiaron en otro dispositivo. Inténtalo de nuevo."],
    ["Noura couldn't save its settings.", "Noura n'a pas pu enregistrer ses réglages.", "Noura no pudo guardar sus ajustes."],
    ["Noura can't read Orbs/Suggested.md.", "Noura ne peut pas lire Orbs/Suggested.md.", "Noura no puede leer Orbs/Suggested.md."],
    ["The model's suggestions weren't a list.", "Les suggestions du modèle n'étaient pas une liste.", "Las sugerencias del modelo no eran una lista."],
    ["Noura couldn't write Orbs/Suggested.md.", "Noura n'a pas pu écrire Orbs/Suggested.md.", "Noura no pudo escribir Orbs/Suggested.md."],
    ["Write what the Orb should do.", "Écrivez ce que l'Orb doit faire.", "Escribe lo que debe hacer el Orb."],
    ["Noura can't read that schedule.", "Noura ne peut pas lire cet horaire.", "Noura no puede leer ese horario."],
    // ai/tools.rs
    ["Sends", "Envoie", "Envía"],
    ["Replace", "Remplacer", "Reemplazar"],
    ["With", "Par", "Por"],
    ["This plugin needs a newer version of Noura. Update Noura to use it.", "Cette extension nécessite une version plus récente de Noura. Mettez Noura à jour pour l'utiliser.", "Este complemento necesita una versión más reciente de Noura. Actualiza Noura para usarlo."],
    ["The plugin that offers this tool was turned off.", "L'extension qui offre cet outil a été désactivée.", "Se desactivó el complemento que ofrece esta herramienta."],
    ["Noura stopped before this call finished and won't run it again.", "Noura a cessé de fonctionner avant la fin de cet appel et ne le relancera pas.", "Noura se detuvo antes de que terminara esta llamada y no la repetirá."],
    ["The run reached its limit before this call ran. Call it again if you still need it.", "L'exécution a atteint sa limite avant cet appel. Relancez-le si vous en avez encore besoin.", "La ejecución llegó a su límite antes de esta llamada. Repítela si aún la necesitas."],
    ["This call finished before Noura stopped, and its answer was lost.", "Cet appel s'est terminé avant l'arrêt de Noura, et sa réponse est perdue.", "Esta llamada terminó antes de que Noura se detuviera y su respuesta se perdió."],
    ["This call may have run before the run moved. Check whether it ran before calling it again; running it again asks first.", "Cet appel a peut-être eu lieu avant le déplacement de l'exécution. Vérifiez-le avant de le relancer ; Noura demandera d'abord votre accord.", "Puede que esta llamada se hiciera antes de que la ejecución se moviera. Compruébalo antes de repetirla; Noura pedirá permiso primero."],
    // ai/web.rs
    ["Noura can't read its web search settings on this computer, so it left them as they were.", "Noura ne peut pas lire ses réglages de recherche web sur cet ordinateur et les a laissés tels quels.", "Noura no puede leer sus ajustes de búsqueda web en este equipo, así que los dejó como estaban."],
    ["Web search is off. Turn it on in Settings > Plugins.", "La recherche web est désactivée. Activez-la dans Réglages > Extensions.", "La búsqueda web está desactivada. Actívala en Ajustes > Complementos."],
    ["Noura searches the web or reads a page only when the model asks for that query or address.", "Noura ne cherche sur le web ou ne lit une page que lorsque le modèle demande cette requête ou cette adresse.", "Noura busca en la web o lee una página solo cuando el modelo pide esa consulta o dirección."],
    ["The search services are busy. Try again in a few minutes.", "Les services de recherche sont occupés. Réessayez dans quelques minutes.", "Los servicios de búsqueda están ocupados. Inténtalo de nuevo en unos minutos."],
    ["The search needs a query.", "La recherche a besoin d'une requête.", "La búsqueda necesita una consulta."],
    ["The search query is too long.", "La requête de recherche est trop longue.", "La consulta de búsqueda es demasiado larga."],
    ["Ask for 1 to 10 results.", "Demandez de 1 à 10 résultats.", "Pide de 1 a 10 resultados."],
    ["Noura reads only pages with an HTTPS address.", "Noura ne lit que les pages dont l'adresse est en HTTPS.", "Noura solo lee páginas con una dirección HTTPS."],
    ["The address isn't a full HTTPS address.", "Cette adresse n'est pas une adresse HTTPS complète.", "La dirección no es una dirección HTTPS completa."],
    ["Noura doesn't read pages on this computer or a private network.", "Noura ne lit pas les pages de cet ordinateur ni d'un réseau privé.", "Noura no lee páginas de este equipo ni de una red privada."],
    ["The page sent Noura to too many other addresses.", "La page a renvoyé Noura vers trop d'autres adresses.", "La página envió a Noura a demasiadas direcciones distintas."],
    ["Noura reads only HTML and plain-text pages.", "Noura ne lit que les pages HTML et en texte brut.", "Noura solo lee páginas HTML y de texto sin formato."],
    ["The page is larger than Noura reads.", "La page est trop grande pour Noura.", "La página es más grande de lo que Noura puede leer."],
    ["Noura couldn't read the page.", "Noura n'a pas pu lire la page.", "Noura no pudo leer la página."],
    ["The search took too long. Try again.", "La recherche a pris trop de temps. Réessayez.", "La búsqueda tardó demasiado. Inténtalo de nuevo."],
    ["The site took too long to answer. Try again.", "Le site a mis trop de temps à répondre. Réessayez.", "El sitio tardó demasiado en responder. Inténtalo de nuevo."],
    ["Noura couldn't find the site.", "Noura n'a pas trouvé le site.", "Noura no encontró el sitio."],
    ["Noura couldn't reach the site.", "Noura n'a pas pu joindre le site.", "Noura no pudo conectar con el sitio."],
    ["Noura can't read its web search settings on this computer.", "Noura ne peut pas lire ses réglages de recherche web sur cet ordinateur.", "Noura no puede leer sus ajustes de búsqueda web en este equipo."],
    ["The search didn't work. Try again.", "La recherche n'a pas fonctionné. Réessayez.", "La búsqueda no funcionó. Inténtalo de nuevo."],
    ["Noura couldn't search the web.", "Noura n'a pas pu chercher sur le web.", "Noura no pudo buscar en la web."],
    ["Noura couldn't save the web search setting on this computer.", "Noura n'a pas pu enregistrer le réglage de recherche web sur cet ordinateur.", "Noura no pudo guardar el ajuste de búsqueda web en este equipo."],
    // app.rs
    ["Couldn't update the recent list", "Impossible de mettre à jour la liste des récents", "No se pudo actualizar la lista de recientes"],
    ["Sync needs you", "La synchronisation a besoin de vous", "La sincronización te necesita"],
    ["Noura couldn't open the workspace.", "Noura n'a pas pu ouvrir l'espace de travail.", "Noura no pudo abrir el espacio de trabajo."],
    ["Couldn't open “{name}”", "Impossible d'ouvrir « {name} »", "No se pudo abrir «{name}»"],
    ["Couldn't open the folder", "Impossible d'ouvrir le dossier", "No se pudo abrir la carpeta"],
    ["Couldn't create the workspace", "Impossible de créer l'espace de travail", "No se pudo crear el espacio de trabajo"],
    ["Couldn't open the workspace", "Impossible d'ouvrir l'espace de travail", "No se pudo abrir el espacio de trabajo"],
    ["{path} copies “{name}”, already open from {root}.", "{path} est une copie de « {name} », déjà ouvert depuis {root}.", "{path} es una copia de «{name}», ya abierto desde {root}."],
    // app/ai.rs
    ["Noura doesn't connect to that provider with a key.", "Noura ne se connecte pas à ce fournisseur avec une clé.", "Noura no se conecta a ese proveedor con una clave."],
    ["Paste the provider's key.", "Collez la clé du fournisseur.", "Pega la clave del proveedor."],
    ["Noura couldn't find that run.", "Noura n'a pas trouvé cette exécution.", "Noura no encontró esa ejecución."],
    ["Noura couldn't find that chat.", "Noura n'a pas trouvé ce chat.", "Noura no encontró ese chat."],
    ["Noura couldn't open that chat.", "Noura n'a pas pu ouvrir ce chat.", "Noura no pudo abrir ese chat."],
    ["Noura couldn't start a new chat.", "Noura n'a pas pu commencer un chat.", "Noura no pudo iniciar un chat."],
    ["Noura couldn't send that message.", "Noura n'a pas pu envoyer ce message.", "Noura no pudo enviar ese mensaje."],
    // app/attachment_files.rs
    ["This file is too large to open.", "Ce fichier est trop volumineux pour être ouvert.", "Este archivo es demasiado grande para abrirlo."],
    ["Noura couldn't read that file.", "Noura n'a pas pu lire ce fichier.", "Noura no pudo leer ese archivo."],
    ["Enter a name without slashes.", "Entrez un nom sans barre oblique.", "Escribe un nombre sin barras."],
    ["Noura only adds files inside this workspace.", "Noura n'ajoute des fichiers que dans cet espace de travail.", "Noura solo añade archivos dentro de este espacio de trabajo."],
    ["Noura couldn't add that file.", "Noura n'a pas pu ajouter ce fichier.", "Noura no pudo añadir ese archivo."],
    ["Noura couldn't stop that run.", "Noura n'a pas pu arrêter cette exécution.", "Noura no pudo detener esa ejecución."],
    ["This run can't continue anymore.", "Cette exécution ne peut plus continuer.", "Esta ejecución ya no puede continuar."],
    ["Noura couldn't send your answer.", "Noura n'a pas pu envoyer votre réponse.", "Noura no pudo enviar tu respuesta."],
    ["Answer not sent", "Réponse non envoyée", "Respuesta no enviada"],
    // app/browser_pane.rs
    ["This run has no browser to take over.", "Cette exécution n'a aucun navigateur à contrôler.", "Esta ejecución no tiene un navegador del que tomar el control."],
    ["This run has no browser.", "Cette exécution n'a pas de navigateur.", "Esta ejecución no tiene navegador."],
    ["Browser", "Navigateur", "Navegador"],
    // app/drops.rs
    ["dragging it out", "de le faire glisser", "arrastrarlo fuera"],
    ["Couldn't drag {quoted} out", "Impossible de faire glisser {quoted} hors de Noura", "No se pudo arrastrar {quoted} fuera"],
    ["Noura couldn't start the drag. Try again.", "Noura n'a pas pu lancer le glissement. Réessayez.", "Noura no pudo iniciar el arrastre. Inténtalo de nuevo."],
    ["Couldn't copy the dropped files", "Impossible de copier les fichiers déposés", "No se pudieron copiar los archivos soltados"],
    ["the top of the workspace", "la racine de l'espace de travail", "la raíz del espacio de trabajo"],
    ["Nothing to copy", "Rien à copier", "Nada que copiar"],
    ["Copied {0} items to {place}", "{0} éléments copiés vers {place!}", "Se copiaron {0} elementos en {place!}"],
    ["Copied {0} to {place}", "{0} copié vers {place!}", "Se copió {0} en {place!}"],
    ["Skipped 1 hidden file or link.", "1 fichier ou lien caché ignoré.", "Se omitió 1 archivo o enlace oculto."],
    ["Skipped {count} hidden files or links.", "{count} fichiers ou liens cachés ignorés.", "Se omitieron {count} archivos o enlaces ocultos."],
    // app/file_actions.rs
    ["Couldn't create the note", "Impossible de créer la note", "No se pudo crear la nota"],
    ["Couldn't create the folder", "Impossible de créer le dossier", "No se pudo crear la carpeta"],
    ["moving it", "de le déplacer", "moverlo"],
    ["Couldn't move {0}", "Impossible de déplacer {0}", "No se pudo mover {0}"],
    ["duplicating it", "de le dupliquer", "duplicarlo"],
    ["Couldn't duplicate {0}", "Impossible de dupliquer {0}", "No se pudo duplicar {0}"],
    ["Couldn't show {0}", "Impossible d'afficher {0}", "No se pudo mostrar {0}"],
    ["Couldn't show the workspace", "Impossible d'afficher l'espace de travail", "No se pudo mostrar el espacio de trabajo"],
    ["Couldn't copy the path of {0}", "Impossible de copier le chemin de {0}", "No se pudo copiar la ruta de {0}"],
    ["Couldn't open a terminal", "Impossible d'ouvrir un terminal", "No se pudo abrir una terminal"],
    ["Move {0} to the trash?", "Mettre {0} à la corbeille ?", "¿Mover {0} a la papelera?"],
    ["moving it to the trash", "de le mettre à la corbeille", "moverlo a la papelera"],
    ["Moved {quoted} to the trash", "{quoted} est dans la corbeille", "Se movió {quoted} a la papelera"],
    ["Moved {quoted} to .noura/trash", "{quoted} est dans .noura/trash", "Se movió {quoted} a .noura/trash"],
    ["Couldn't move {quoted} to the trash", "Impossible de mettre {quoted} à la corbeille", "No se pudo mover {quoted} a la papelera"],
    ["renaming it", "de le renommer", "cambiarle el nombre"],
    ["Couldn't rename {0}", "Impossible de renommer {0}", "No se pudo renombrar {0}"],
    ["Couldn't read the files", "Impossible de lire les fichiers", "No se pudieron leer los archivos"],
    // app/grants.rs
    ["That Orb is gone.", "Cet Orb n'existe plus.", "Ese Orb ya no existe."],
    // app/ignored_files.rs
    ["Enter a pattern.", "Entrez un motif.", "Escribe un patrón."],
    // app/links.rs
    ["Couldn't open the link", "Impossible d'ouvrir le lien", "No se pudo abrir el enlace"],
    ["“{path}” isn't in this workspace yet.", "« {path} » n'est pas encore dans cet espace de travail.", "«{path}» aún no está en este espacio de trabajo."],
    ["Section not found", "Section introuvable", "Sección no encontrada"],
    ["“{fragment}” isn't in this note, so check the link.", "« {fragment} » ne figure pas dans cette note ; vérifiez le lien.", "«{fragment}» no está en esta nota; revisa el enlace."],
    // app/mcp.rs
    ["Configuration copied", "Configuration copiée", "Configuración copiada"],
    ["Paste it into your AI tool's MCP settings, then restart it.", "Collez-la dans les réglages MCP de votre outil d'IA, puis redémarrez-le.", "Pégala en los ajustes de MCP de tu herramienta de IA y reiníciala."],
    ["Noura couldn't run the test. Try again.", "Noura n'a pas pu lancer le test. Réessayez.", "Noura no pudo ejecutar la prueba. Inténtalo de nuevo."],
    ["The test stopped before it finished. Try again.", "Le test s'est arrêté avant la fin. Réessayez.", "La prueba se detuvo antes de terminar. Inténtalo de nuevo."],
    // app/notes.rs
    ["Noura couldn't save the note first. {0}", "Noura n'a pas pu enregistrer d'abord la note. {0!}", "Noura no pudo guardar antes la nota. {0!}"],
    ["A file with that name already exists in this folder.", "Un fichier de ce nom existe déjà dans ce dossier.", "Ya existe un archivo con ese nombre en esta carpeta."],
    ["Couldn’t save “{name}” before {doing}", "Impossible d'enregistrer « {name} » avant {doing!}", "No se pudo guardar «{name}» antes de {doing!}"],
    ["Couldn’t save “{name}”", "Impossible d'enregistrer « {name} »", "No se pudo guardar «{name}»"],
    ["{0} Your changes are still in the note.", "{0!} Vos modifications sont toujours dans la note.", "{0!} Tus cambios siguen en la nota."],
    ["Merged changes from another app", "Modifications d'une autre application fusionnées", "Se combinaron cambios de otra aplicación"],
    ["Kept your typing in “{name}” and the other app’s edits.", "Votre texte dans « {name} » et les modifications de l'autre application sont conservés.", "Se conservaron tu texto en «{name}» y los cambios de la otra aplicación."],
    ["It's still saving. Try again in a moment.", "Enregistrement encore en cours. Réessayez dans un instant.", "Aún se está guardando. Inténtalo de nuevo en un momento."],
    // app/notices.rs
    ["Orbs not stopped", "Orbs non arrêtés", "Orbs no detenidos"],
    // app/orbs.rs
    ["No Orb has the ID {id}.", "Aucun Orb n'a l'identifiant {id}.", "Ningún Orb tiene el ID {id}."],
    ["The Orb's file changed elsewhere. Showing the latest version.", "Le fichier de l'Orb a changé ailleurs. Voici la dernière version.", "El archivo del Orb cambió en otro lugar. Se muestra la última versión."],
    ["More than one file holds this Orb's ID, so it doesn't run until only one does.", "Plusieurs fichiers portent l'identifiant de cet Orb. Il ne s'exécutera pas tant qu'il en restera plus d'un.", "Más de un archivo tiene el ID de este Orb, así que no se ejecuta hasta que solo quede uno."],
    ["The Orb's {0} isn't valid: {1}.", "La propriété {0} de l'Orb n'est pas valide : {1}.", "La propiedad {0} del Orb no es válida: {1}."],
    ["{path} already exists. Choose another name.", "{path} existe déjà. Choisissez un autre nom.", "{path} ya existe. Elige otro nombre."],
    // app/ticks.rs
    ["Moved \u{201c}{title}\u{201d}", "«\u{a0}{title}\u{a0}» a été déplacé", "Se movió «{title}»"],
    ["Couldn't move \u{201c}{title}\u{201d}", "Impossible de déplacer «\u{a0}{title}\u{a0}»", "No se pudo mover «{title}»"],
    ["Changed \u{201c}{title}\u{201d}", "«\u{a0}{title}\u{a0}» a été modifié", "Se modificó «{title}»"],
    ["Deleted \u{201c}{title}\u{201d}", "«\u{a0}{title}\u{a0}» a été supprimé", "Se eliminó «{title}»"],
    ["Done. Next: {date}", "Terminé. Prochaine date\u{a0}: {date}", "Hecho. Próxima fecha: {date}"],
    ["Skipped. Next: {date}", "Date sautée. Prochaine\u{a0}: {date}", "Omitido. Próxima fecha: {date}"],
    ["Skipped \u{201c}{title}\u{201d}", "Vous avez sauté «\u{a0}{title}\u{a0}»", "Omitiste «{title}»"],
    ["Checked off \u{201c}{title}\u{201d}", "Vous avez coché «\u{a0}{title}\u{a0}»", "Marcaste «{title}»"],
    ["Couldn't undo it", "Impossible d'annuler", "No se pudo deshacer"],
    ["It changed since, so Noura left it as it is.", "L'élément a changé depuis : Noura l'a laissé tel quel.", "Cambió desde entonces, así que Noura lo dejó como está."],
    ["Noura couldn't save the change. Try again.", "Noura n'a pas pu enregistrer la modification. Réessayez.", "Noura no pudo guardar el cambio. Inténtalo de nuevo."],
    ["Another file has its name now.", "Un autre fichier porte maintenant ce nom.", "Otro archivo tiene ahora ese nombre."],
    ["It's already back in the workspace.", "Il est déjà de retour dans l'espace de travail.", "Ya está de vuelta en el espacio de trabajo."],
    ["The file is still in the trash.", "Le fichier est toujours dans la corbeille.", "El archivo sigue en la papelera."],
    // app/plugins.rs
    ["Your text wasn't saved", "Votre texte n'a pas été enregistré", "Tu texto no se guardó"],
    ["It changed elsewhere.", "Modifié ailleurs.", "Cambió en otro lugar."],
    ["Noura couldn't save this text.", "Noura n'a pas pu enregistrer ce texte.", "Noura no pudo guardar este texto."],
    ["Couldn't move it to the trash", "Impossible de le mettre à la corbeille", "No se pudo mover a la papelera"],
    ["Noura couldn't find it in the workspace.", "Noura ne l'a pas trouvé dans l'espace de travail.", "Noura no lo encontró en el espacio de trabajo."],
    ["Couldn't open it", "Impossible de l'ouvrir", "No se pudo abrir"],
    ["Couldn't turn the plugin on", "Impossible d'activer l'extension", "No se pudo activar el complemento"],
    ["Couldn't turn the plugin off", "Impossible de désactiver l'extension", "No se pudo desactivar el complemento"],
    ["Couldn't add the plugin", "Impossible d'ajouter l'extension", "No se pudo añadir el complemento"],
    ["This copy of Noura can't download that plugin.", "Cette copie de Noura ne peut pas télécharger cette extension.", "Esta copia de Noura no puede descargar ese complemento."],
    ["Try again in Settings > Plugins.", "Réessayez dans Réglages > Extensions.", "Inténtalo de nuevo en Ajustes > Complementos."],
    ["Couldn't remove the plugin", "Impossible de retirer l'extension", "No se pudo quitar el complemento"],
    ["Couldn't run the new build", "Impossible de lancer la nouvelle version", "No se pudo ejecutar la nueva versión"],
    ["Couldn't keep the installed build", "Impossible de garder la version installée", "No se pudo conservar la versión instalada"],
    ["Couldn't check for updates", "Impossible de vérifier les mises à jour", "No se pudieron buscar actualizaciones"],
    ["Couldn't revoke the permission", "Impossible de révoquer l'autorisation", "No se pudo revocar el permiso"],
    ["Couldn't allow the permission", "Impossible d'accorder l'autorisation", "No se pudo conceder el permiso"],
    ["Couldn't start the plugin", "Impossible de démarrer l'extension", "No se pudo iniciar el complemento"],
    // app/settings.rs
    ["Diagnostics copied", "Diagnostic copié", "Diagnóstico copiado"],
    ["Noura left out file names, paths and quoted text.", "Noura a exclu les noms de fichiers, les chemins et le texte cité.", "Noura dejó fuera los nombres de archivo, las rutas y el texto citado."],
    ["Noura only opens links to web pages.", "Noura n'ouvre que les liens vers des pages web.", "Noura solo abre enlaces a páginas web."],
    ["Couldn't open your mail app", "Impossible d'ouvrir votre application de courriel", "No se pudo abrir tu aplicación de correo"],
    ["Write to {address} instead.", "Écrivez plutôt à {address}.", "Escribe a {address}."],
    ["Couldn't open the license list", "Impossible d'ouvrir la liste des licences", "No se pudo abrir la lista de licencias"],
    ["Couldn't open the third-party licenses.", "Impossible d'ouvrir les licences de tiers.", "No se pudieron abrir las licencias de terceros."],
    // app/skills.rs
    ["Fix the skill's SKILL.md, then turn it on.", "Corrigez le fichier SKILL.md de la compétence, puis activez-la.", "Corrige el SKILL.md de la habilidad y luego actívala."],
    ["The skills list changed on another device. Try again.", "La liste des compétences a changé sur un autre appareil. Réessayez.", "La lista de habilidades cambió en otro dispositivo. Inténtalo de nuevo."],
    ["Noura couldn't save the skills list.", "Noura n'a pas pu enregistrer la liste des compétences.", "Noura no pudo guardar la lista de habilidades."],
    ["That skill isn't there anymore.", "Cette compétence n'est plus là.", "Esa habilidad ya no está."],
    ["No app on this computer opens this file.", "Aucune application de cet ordinateur n'ouvre ce fichier.", "Ninguna aplicación de este equipo abre este archivo."],
    // app/viewers.rs
    ["your file manager", "votre gestionnaire de fichiers", "tu gestor de archivos"],
    ["Noura doesn't open apps or scripts. Show the file in {file_manager} and open it there.", "Noura n'ouvre ni applications ni scripts. Affichez le fichier dans {file_manager!} et ouvrez-le là.", "Noura no abre aplicaciones ni scripts. Muestra el archivo en {file_manager!} y ábrelo ahí."],
    ["{relative_path} isn't in the workspace anymore.", "{relative_path} n'est plus dans l'espace de travail.", "{relative_path} ya no está en el espacio de trabajo."],
    // app/waiting.rs
    ["This was answered already.", "Une réponse a déjà été donnée.", "Esto ya se respondió."],
    ["This proposal is no longer waiting.", "Cette proposition n'est plus en attente.", "Esta propuesta ya no está en espera."],
    // commands.rs
    ["Bold", "Gras", "Negrita"],
    ["Italic", "Italique", "Cursiva"],
    ["Underline", "Souligné", "Subrayado"],
    ["Strikethrough", "Barré", "Tachado"],
    ["Link the selected text", "Créer un lien sur le texte sélectionné", "Crear un enlace con el texto seleccionado"],
    ["Inline code", "Code en ligne", "Código en línea"],
    ["Text", "Texte", "Texto"],
    ["Heading 1", "Titre 1", "Título 1"],
    ["Heading 2", "Titre 2", "Título 2"],
    ["Heading 3", "Titre 3", "Título 3"],
    ["Quote", "Citation", "Cita"],
    ["Bulleted list", "Liste à puces", "Lista con viñetas"],
    ["Numbered list", "Liste numérotée", "Lista numerada"],
    ["Checklist", "Liste de contrôle", "Lista de tareas"],
    ["Check or uncheck a task", "Cocher ou décocher une tâche", "Marcar o desmarcar una tarea"],
    ["Nest a list item", "Augmenter le retrait d'un élément de liste", "Aumentar la sangría de un elemento de lista"],
    ["Lift a list item out", "Diminuer le retrait d'un élément de liste", "Reducir la sangría de un elemento de lista"],
    ["Find in the note", "Rechercher dans la note", "Buscar en la nota"],
    ["Open the link at the caret", "Ouvrir le lien au curseur", "Abrir el enlace del cursor"],
    ["Rename the note", "Renommer la note", "Cambiar el nombre de la nota"],
    ["Close a dialog", "Fermer une boîte de dialogue", "Cerrar un diálogo"],
    ["Go to a tab by its number", "Aller à un onglet par son numéro", "Ir a una pestaña por su número"],
    ["Go to the last tab", "Aller au dernier onglet", "Ir a la última pestaña"],
    ["Move up or down", "Monter ou descendre", "Subir o bajar"],
    ["Go to the first or last item", "Aller au premier ou au dernier élément", "Ir al primer o al último elemento"],
    ["Open or close a folder", "Ouvrir ou fermer un dossier", "Abrir o cerrar una carpeta"],
    ["Open a file", "Ouvrir un fichier", "Abrir un archivo"],
    ["Move to the trash", "Mettre à la corbeille", "Mover a la papelera"],
    ["Show an item's menu", "Afficher le menu d'un élément", "Mostrar el menú de un elemento"],
    ["Jump to a name by typing it", "Aller à un nom en le tapant", "Ir a un nombre escribiéndolo"],
    ["Move between tabs", "Passer d'un onglet à l'autre", "Moverse entre pestañas"],
    ["Go to the first or last tab", "Aller au premier ou au dernier onglet", "Ir a la primera o a la última pestaña"],
    ["Show the focused tab", "Afficher l'onglet ciblé", "Mostrar la pestaña enfocada"],
    ["Close the focused tab", "Fermer l'onglet ciblé", "Cerrar la pestaña enfocada"],
    ["Move a page up or down", "Monter ou descendre d'une page", "Subir o bajar una página"],
    ["Find in the PDF", "Rechercher dans le PDF", "Buscar en el PDF"],
    ["Go to the next or previous page", "Aller à la page suivante ou précédente", "Ir a la página siguiente o anterior"],
    ["Go to a page", "Aller à une page", "Ir a una página"],
    // error.rs
    ["This folder's path has characters Noura can't represent. Rename the folder, then try again.", "Le chemin de ce dossier contient des caractères que Noura ne peut pas représenter. Renommez le dossier, puis réessayez.", "La ruta de esta carpeta tiene caracteres que Noura no puede representar. Cambia el nombre de la carpeta e inténtalo de nuevo."],
    ["This file isn't downloaded yet. Try again once it is.", "Ce fichier n'est pas encore téléchargé. Réessayez quand il le sera.", "Este archivo aún no se ha descargado. Inténtalo de nuevo cuando lo esté."],
    ["This folder already has a workspace. Use Open folder to open it.", "Ce dossier contient déjà un espace de travail. Utilisez Ouvrir un dossier pour l'ouvrir.", "Esta carpeta ya tiene un espacio de trabajo. Usa Abrir carpeta para abrirlo."],
    ["Noura can't read the settings file .noura/workspace.yaml, so it left the file as it was.", "Noura ne peut pas lire le fichier de réglages .noura/workspace.yaml et l'a laissé tel quel.", "Noura no puede leer el archivo de ajustes .noura/workspace.yaml, así que lo dejó como estaba."],
    ["This version of Noura can't read this workspace's format, so it left the files as they were.", "Cette version de Noura ne peut pas lire le format de cet espace de travail et a laissé les fichiers tels quels.", "Esta versión de Noura no puede leer el formato de este espacio de trabajo, así que dejó los archivos como estaban."],
    ["A different workspace is now at {path}.", "Un autre espace de travail se trouve maintenant à {path}.", "Ahora hay otro espacio de trabajo en {path}."],
    ["{path} is a link or sits in a linked folder, so Noura won't use it.", "{path} est un lien ou se trouve dans un dossier lié : Noura ne l'utilisera pas.", "{path} es un enlace o está en una carpeta enlazada, así que Noura no lo usará."],
    ["The .noura folder or its settings file in {path} is a link, so Noura won't use it.", "Le dossier .noura ou son fichier de réglages dans {path} est un lien : Noura ne l'utilisera pas.", "La carpeta .noura o su archivo de ajustes en {path} es un enlace, así que Noura no lo usará."],
    ["Something inside {path} is a link, and Noura won't follow it.", "Un élément dans {path} est un lien, et Noura ne le suivra pas.", "Algo dentro de {path} es un enlace, y Noura no lo seguirá."],
    ["Noura can't add its .noura folder to {path}.", "Noura ne peut pas ajouter son dossier .noura à {path}.", "Noura no puede agregar su carpeta .noura a {path}."],
    ["Noura doesn't have permission to read {path}.", "Noura n'a pas l'autorisation de lire {path}.", "Noura no tiene permiso para leer {path}."],
    ["Noura couldn't set up a workspace in {path}.", "Noura n'a pas pu créer un espace de travail dans {path}.", "Noura no pudo crear un espacio de trabajo en {path}."],
    ["Noura couldn't open {path}.", "Noura n'a pas pu ouvrir {path}.", "Noura no pudo abrir {path}."],
    ["{path} has characters in its name Noura can't represent, so Noura left it as it was.", "Le nom de {path} contient des caractères que Noura ne peut pas représenter. Noura l'a laissé tel quel.", "{path} tiene en su nombre caracteres que Noura no puede representar, así que Noura lo dejó como estaba."],
    ["{path} is a link or sits in a linked folder, so Noura won't change it.", "{path} est un lien ou se trouve dans un dossier lié : Noura ne le modifiera pas.", "{path} es un enlace o está en una carpeta enlazada, así que Noura no lo cambiará."],
    ["Noura only changes files inside this workspace.", "Noura ne modifie que les fichiers de cet espace de travail.", "Noura solo cambia archivos dentro de este espacio de trabajo."],
    ["Skills in .agents/skills change only in your own editor.", "Les compétences de .agents/skills ne se modifient que dans votre propre éditeur.", "Las habilidades de .agents/skills solo se cambian en tu propio editor."],
    ["Noura doesn't keep files in .noura, .git, node_modules or target at the top of the workspace.", "Noura ne garde pas de fichiers dans .noura, .git, node_modules ou target à la racine de l'espace de travail.", "Noura no guarda archivos en .noura, .git, node_modules ni target en la raíz del espacio de trabajo."],
    ["Something named {path} is already there.", "Un élément nommé {path} s'y trouve déjà.", "Ya hay algo llamado {path} ahí."],
    ["Noura can't rename, move or delete a file while it's open for live editing.", "Noura ne peut pas renommer, déplacer ou supprimer un fichier ouvert pour l'édition en direct.", "Noura no puede renombrar, mover ni eliminar un archivo mientras está abierto para edición en vivo."],
    ["That folder holds this workspace, so Noura can't copy it here.", "Ce dossier contient cet espace de travail : Noura ne peut pas le copier ici.", "Esa carpeta contiene este espacio de trabajo, así que Noura no puede copiarla aquí."],
    ["Noura can't copy a folder into itself.", "Noura ne peut pas copier un dossier dans lui-même.", "Noura no puede copiar una carpeta dentro de sí misma."],
    ["The settings file .noura/workspace.yaml changed on disk since Noura read it. Try again.", "Le fichier de réglages .noura/workspace.yaml a changé sur le disque depuis sa lecture. Réessayez.", "El archivo de ajustes .noura/workspace.yaml cambió en el disco desde que Noura lo leyó. Inténtalo de nuevo."],
    ["“{pattern}” isn't a valid pattern.", "« {pattern} » n'est pas un motif valide.", "«{pattern}» no es un patrón válido."],
    ["One of the patterns isn't valid.", "Un des motifs n'est pas valide.", "Uno de los patrones no es válido."],
    ["Noura doesn't have permission to change {path}.", "Noura n'a pas l'autorisation de modifier {path}.", "Noura no tiene permiso para cambiar {path}."],
    ["Noura couldn't change {path}.", "Noura n'a pas pu modifier {path}.", "Noura no pudo cambiar {path}."],
    // folder_sync.rs
    ["This workspace is over your plan. Your changes wait here until you upgrade or keep it synced in Account.", "Cet espace de travail dépasse votre forfait. Vos modifications attendent ici jusqu'à ce que vous passiez à un forfait supérieur ou choisissiez de le garder synchronisé dans Compte.", "Este espacio de trabajo supera tu plan. Tus cambios esperan aquí hasta que mejores el plan o elijas mantenerlo sincronizado en Cuenta."],
    ["A workspace can't hold another one.", "Un espace de travail ne peut pas en contenir un autre.", "Un espacio de trabajo no puede contener otro."],
    ["This workspace is over your plan. Your changes wait on this computer.", "Cet espace de travail dépasse votre forfait. Vos modifications attendent sur cet ordinateur.", "Este espacio de trabajo supera tu plan. Tus cambios esperan en este equipo."],
    ["Noura can't find this workspace's folder.", "Noura ne trouve pas le dossier de cet espace de travail.", "Noura no encuentra la carpeta de este espacio de trabajo."],
    ["This workspace is over its owner's plan. Your changes wait on this computer.", "Cet espace de travail dépasse le forfait de son propriétaire. Vos modifications attendent sur cet ordinateur.", "Este espacio de trabajo supera el plan de su propietario. Tus cambios esperan en este equipo."],
    ["The server went back to an older state without reporting a restore, so sync stopped.", "Le serveur est revenu à un état antérieur sans signaler de restauration : la synchronisation s'est arrêtée.", "El servidor volvió a un estado anterior sin informar de una restauración, así que la sincronización se detuvo."],
    ["Sync waits for changes the server skipped.", "La synchronisation attend des modifications que le serveur a sautées.", "La sincronización espera cambios que el servidor omitió."],
    ["The server was restored from a backup. Noura checked it and kept syncing.", "Le serveur a été restauré à partir d'une sauvegarde. Noura l'a vérifié et continue de synchroniser.", "El servidor se restauró desde una copia de seguridad. Noura lo comprobó y siguió sincronizando."],
    ["The server was restored from a backup that lacks your latest devices. Reset your devices to go on.", "Le serveur a été restauré à partir d'une sauvegarde sans vos derniers appareils. Réinitialisez vos appareils pour continuer.", "El servidor se restauró desde una copia de seguridad sin tus últimos dispositivos. Restablece tus dispositivos para continuar."],
    ["The server was restored from a backup that lacks devices of account {0}. Sync waits until they reset their devices and an owner or admin accepts.", "Le serveur a été restauré à partir d'une sauvegarde sans certains appareils du compte {0}. La synchronisation attend que cette personne réinitialise ses appareils et qu'un propriétaire ou un administrateur l'accepte.", "El servidor se restauró desde una copia de seguridad sin algunos dispositivos de la cuenta {0}. La sincronización espera a que esa persona los restablezca y a que un propietario o administrador lo acepte."],
    ["The server lost part of this workspace.", "Le serveur a perdu une partie de cet espace de travail.", "El servidor perdió parte de este espacio de trabajo."],
    ["This server lost your account.", "Ce serveur a perdu votre compte.", "Este servidor perdió tu cuenta."],
    ["The owner closed this workspace.", "Le propriétaire a fermé cet espace de travail.", "El propietario cerró este espacio de trabajo."],
    ["Another device removed your account from this workspace. Sync stopped.", "Un autre appareil a retiré votre compte de cet espace de travail. La synchronisation s'est arrêtée.", "Otro dispositivo quitó tu cuenta de este espacio de trabajo. La sincronización se detuvo."],
    ["Another device deleted this part of the workspace. Sync stopped.", "Un autre appareil a supprimé cette partie de l'espace de travail. La synchronisation s'est arrêtée.", "Otro dispositivo eliminó esta parte del espacio de trabajo. La sincronización se detuvo."],
    ["Another device took this computer's access to the workspace. Sync stopped.", "Un autre appareil a retiré à cet ordinateur l'accès à l'espace de travail. La synchronisation s'est arrêtée.", "Otro dispositivo quitó a este equipo el acceso al espacio de trabajo. La sincronización se detuvo."],
    ["a link to another place", "un lien vers un autre endroit", "un enlace a otro lugar"],
    ["a name here has characters sync can't carry", "un nom ici contient des caractères que la synchronisation ne prend pas en charge", "un nombre aquí tiene caracteres que la sincronización no admite"],
    ["its path can't be carried", "son chemin ne peut pas être synchronisé", "su ruta no se puede sincronizar"],
    ["Noura can't read it", "Noura ne peut pas le lire", "Noura no puede leerlo"],
    ["it isn't downloaded from the cloud yet", "il n'est pas encore téléchargé depuis le nuage", "aún no se ha descargado de la nube"],
    ["another file has the same ID", "un autre fichier a le même identifiant", "otro archivo tiene el mismo ID"],
    ["it's above the limit of 2 GiB for one file", "il dépasse la limite de 2 Gio par fichier", "supera el límite de 2 GiB por archivo"],
    ["it's larger than this workspace's plan allows for one file", "il dépasse la taille par fichier permise par le forfait de cet espace de travail", "supera el tamaño por archivo que permite el plan de este espacio de trabajo"],
    ["it waits until you confirm who may see this folder", "il attend que vous confirmiez qui peut voir ce dossier", "espera a que confirmes quién puede ver esta carpeta"],
    ["it stays on this computer", "il reste sur cet ordinateur", "se queda en este equipo"],
    ["it moved into or out of a restricted folder", "il est entré dans un dossier restreint ou en est sorti", "entró en una carpeta restringida o salió de ella"],
    ["your role can't edit here, so your change stays on this computer", "votre rôle ne permet pas de modifier ici : votre modification reste sur cet ordinateur", "tu rol no permite editar aquí, así que tu cambio se queda en este equipo"],
    ["it waits until Noura finishes bringing in changes", "il attend que Noura finisse d'intégrer des modifications", "espera a que Noura termine de incorporar cambios"],
    // grants.rs
    ["Noura can't reach this computer's key in the system's credential store.", "Noura ne peut pas accéder à la clé de cet ordinateur dans le trousseau du système.", "Noura no puede acceder a la clave de este equipo en el almacén de credenciales del sistema."],
    ["Only a call's approval signs here.", "Seule l'approbation d'un appel se signe ici.", "Aquí solo se firma la aprobación de una llamada."],
    ["Noura can't read this Orb's approvals.", "Noura ne peut pas lire les approbations de cet Orb.", "Noura no puede leer las aprobaciones de este Orb."],
    ["Noura couldn't save the pending approval.", "Noura n'a pas pu enregistrer l'approbation en attente.", "Noura no pudo guardar la aprobación pendiente."],
    // items.rs
    ["{0} isn't a note, so Noura left it as it was.", "{0} n'est pas une note : Noura l'a laissé tel quel.", "{0} no es una nota, así que Noura lo dejó como estaba."],
    ["in this folder", "dans ce dossier", "en esta carpeta"],
    ["at the top of the workspace", "à la racine de l'espace de travail", "en la raíz del espacio de trabajo"],
    ["No item has the ID {id}.", "Aucun élément n'a l'identifiant {id}.", "Ningún elemento tiene el ID {id}."],
    ["More than one file uses this ID, so Noura won't change any of them. Remove the id line from the copy, then try again.", "Plusieurs fichiers utilisent cet identifiant : Noura n'en modifiera aucun. Retirez la ligne id de la copie, puis réessayez.", "Más de un archivo usa este ID, así que Noura no cambiará ninguno. Quita la línea id de la copia e inténtalo de nuevo."],
    ["Noura only reads files inside this workspace.", "Noura ne lit que les fichiers de cet espace de travail.", "Noura solo lee archivos dentro de este espacio de trabajo."],
    ["{relative_path} isn't a Markdown or plain-text file.", "{relative_path} n'est ni un fichier Markdown ni un fichier texte.", "{relative_path} no es un archivo Markdown ni de texto sin formato."],
    ["{relative_path} isn't UTF-8 text, so Noura can't read it.", "{relative_path} n'est pas du texte UTF-8 : Noura ne peut pas le lire.", "{relative_path} no es texto UTF-8, así que Noura no puede leerlo."],
    ["{relative_path} changed since you read it, so Noura left it as it was. Read it again, then make the change.", "{relative_path} a changé depuis votre lecture : Noura l'a laissé tel quel. Relisez-le, puis faites la modification.", "{relative_path} cambió desde que lo leíste, así que Noura lo dejó como estaba. Léelo de nuevo y haz el cambio."],
    ["{relative_path} isn't in the workspace.", "{relative_path} n'est pas dans l'espace de travail.", "{relative_path} no está en el espacio de trabajo."],
    // link_report.rs
    ["No file is at this path", "Aucun fichier à ce chemin", "No hay ningún archivo en esta ruta"],
    // login.rs
    ["Noura has no permission to change login items.", "Noura n'a pas l'autorisation de modifier les éléments d'ouverture.", "Noura no tiene permiso para cambiar los elementos de inicio de sesión."],
    ["This computer doesn't let Noura change login items.", "Cet ordinateur ne permet pas à Noura de modifier les éléments d'ouverture.", "Este equipo no permite que Noura cambie los elementos de inicio de sesión."],
    ["Windows keeps Noura's startup task off", "Windows garde la tâche de démarrage de Noura désactivée", "Windows mantiene desactivada la tarea de inicio de Noura"],
    ["Couldn't add Noura to login items.", "Impossible d'ajouter Noura aux éléments d'ouverture.", "No se pudo agregar Noura a los elementos de inicio de sesión."],
    ["Couldn't remove Noura from login items.", "Impossible de retirer Noura des éléments d'ouverture.", "No se pudo quitar Noura de los elementos de inicio de sesión."],
    // mcp_setup.rs
    ["Noura can't write a configuration, because the path of the folder Noura is in, {0}, has characters a configuration can't hold. Move Noura to a folder whose path has only standard characters, then open Settings again.", "Noura ne peut pas écrire de configuration, car le chemin du dossier où elle se trouve, {0}, contient des caractères qu'une configuration ne prend pas en charge. Déplacez Noura vers un dossier dont le chemin n'a que des caractères standards, puis rouvrez les réglages.", "Noura no puede escribir una configuración, porque la ruta de la carpeta donde está, {0}, tiene caracteres que una configuración no admite. Mueve Noura a una carpeta cuya ruta solo tenga caracteres estándar y vuelve a abrir Ajustes."],
    ["Couldn't write the configuration. Open Settings again to retry.", "Impossible d'écrire la configuration. Rouvrez les réglages pour réessayer.", "No se pudo escribir la configuración. Vuelve a abrir Ajustes para reintentar."],
    // members.rs
    ["Can't reach the sync server. Noura keeps trying.", "Impossible de joindre le serveur de synchronisation. Noura réessaie.", "No se puede conectar con el servidor de sincronización. Noura sigue intentando."],
    ["Sign in and turn on sync to invite people.", "Connectez-vous et activez la synchronisation pour inviter des gens.", "Inicia sesión y activa la sincronización para invitar a personas."],
    ["Turn on sync to invite people.", "Activez la synchronisation pour inviter des gens.", "Activa la sincronización para invitar a personas."],
    ["Owner", "Propriétaire", "Propietario"],
    ["Admin", "Administrateur", "Administrador"],
    ["Viewer", "Lecteur", "Lector"],
    ["waiting for them to accept", "en attente de son acceptation", "a la espera de que acepte"],
    ["accepted, waiting for approval", "acceptée, en attente d'approbation", "aceptada, a la espera de aprobación"],
    ["A former member. Once approved, it can read what members wrote while it was away.", "Ancien membre. Une fois approuvée, cette personne pourra lire ce que les membres ont écrit pendant son absence.", "Antiguo miembro. Una vez que lo apruebes, podrá leer lo que los miembros escribieron en su ausencia."],
    ["Restricted folder {0}", "Dossier restreint {0}", "Carpeta restringida {0}"],
    ["Had access before. Granted again, it can read what was written while it was away.", "Cette personne avait déjà accès. Si vous lui redonnez l'accès, elle pourra lire ce qui a été écrit pendant son absence.", "Ya tuvo acceso antes. Si se lo das de nuevo, podrá leer lo que se escribió en su ausencia."],
    ["1 more person", "1 personne de plus", "1 persona más"],
    ["{n} more people", "{n} personnes de plus", "{n} personas más"],
    ["1 file in {folder} waits for you. Confirming shows it to {people}.", "1 fichier dans {folder} vous attend. Confirmer le montre à {people!}.", "1 archivo en {folder} te espera. Al confirmar, se muestra a {people!}."],
    ["{count} files in {folder} wait for you. Confirming shows them to {people}.", "{count} fichiers dans {folder} vous attendent. Confirmer les montre à {people!}.", "{count} archivos en {folder} te esperan. Al confirmar, se muestran a {people!}."],
    ["You moved {0} files into a restricted folder. Anyone who reads their old folder keeps their earlier versions.", "Vous avez déplacé {0} fichiers dans un dossier restreint. Toute personne qui lit leur ancien dossier garde leurs versions antérieures.", "Moviste {0} archivos a una carpeta restringida. Quien lea su carpeta anterior conserva sus versiones anteriores."],
    ["You moved {path} into a restricted folder. Anyone who reads its old folder keeps its earlier versions.", "Vous avez déplacé {path} dans un dossier restreint. Toute personne qui lit son ancien dossier garde ses versions antérieures.", "Moviste {path} a una carpeta restringida. Quien lea su carpeta anterior conserva sus versiones anteriores."],
    ["can read", "lecture", "puede leer"],
    ["can edit", "modification", "puede editar"],
    // notes.rs
    ["The file changed in another app.", "Le fichier a changé dans une autre application.", "El archivo cambió en otra aplicación."],
    ["The file was moved or deleted outside Noura.", "Le fichier a été déplacé ou supprimé hors de Noura.", "El archivo se movió o eliminó fuera de Noura."],
    ["Noura can't read this file as text because it isn't UTF-8.", "Noura ne peut pas lire ce fichier comme du texte, car il n'est pas en UTF-8.", "Noura no puede leer este archivo como texto porque no es UTF-8."],
    ["The file is online-only now. Download it, then try again.", "Le fichier est maintenant seulement en ligne. Téléchargez-le, puis réessayez.", "El archivo ahora solo está en línea. Descárgalo e inténtalo de nuevo."],
    ["The file on disk isn't UTF-8 text Noura can read anymore.", "Le fichier sur le disque n'est plus du texte UTF-8 lisible par Noura.", "El archivo del disco ya no es texto UTF-8 que Noura pueda leer."],
    ["Noura can't read the file's properties anymore.", "Noura ne peut plus lire les propriétés du fichier.", "Noura ya no puede leer las propiedades del archivo."],
    ["The file changed outside Noura while it was saving.", "Le fichier a changé hors de Noura pendant l'enregistrement.", "El archivo cambió fuera de Noura mientras se guardaba."],
    ["The disk is full. Free some space and try again.", "Le disque est plein. Libérez de l'espace et réessayez.", "El disco está lleno. Libera espacio e inténtalo de nuevo."],
    ["Noura doesn't have permission to change this file.", "Noura n'a pas l'autorisation de modifier ce fichier.", "Noura no tiene permiso para cambiar este archivo."],
    ["Noura couldn't write the file to the disk.", "Noura n'a pas pu écrire le fichier sur le disque.", "Noura no pudo escribir el archivo en el disco."],
    ["The properties have no closing --- line.", "Il manque la ligne --- à la fin des propriétés.", "A las propiedades les falta la línea --- de cierre."],
    ["The properties aren’t valid YAML, so fix the text between the --- lines at the top of the file.", "Les propriétés ne sont pas du YAML valide ; corrigez le texte entre les lignes --- en haut du fichier.", "Las propiedades no son YAML válido, así que corrige el texto entre las líneas --- al principio del archivo."],
    ["The properties have an ID but no type.", "Les propriétés ont un identifiant, mais aucun type.", "Las propiedades tienen un ID, pero no un tipo."],
    ["The ID doesn’t match the type.", "L'identifiant ne correspond pas au type.", "El ID no coincide con el tipo."],
    ["Noura can’t read the properties.", "Noura ne peut pas lire les propriétés.", "Noura no puede leer las propiedades."],
    // objects.rs
    ["Noura couldn't read the workspace index. Try again in a moment.", "Noura n'a pas pu lire l'index de l'espace de travail. Réessayez dans un instant.", "Noura no pudo leer el índice del espacio de trabajo. Inténtalo de nuevo en un momento."],
    // operations.rs
    ["A folder can't move into itself or a folder inside it.", "Un dossier ne peut pas être déplacé dans lui-même ou dans un de ses sous-dossiers.", "Una carpeta no puede moverse dentro de sí misma ni de una de sus subcarpetas."],
    ["You can only duplicate files.", "Vous ne pouvez dupliquer que des fichiers.", "Solo puedes duplicar archivos."],
    ["Noura couldn't open the file manager.", "Noura n'a pas pu ouvrir le gestionnaire de fichiers.", "Noura no pudo abrir el gestor de archivos."],
    ["Noura can't open a terminal on this system.", "Noura ne peut pas ouvrir de terminal sur ce système.", "Noura no puede abrir una terminal en este sistema."],
    ["Noura couldn't open a terminal.", "Noura n'a pas pu ouvrir de terminal.", "Noura no pudo abrir una terminal."],
    ["A name can't start or end with a period.", "Un nom ne peut pas commencer ou finir par un point.", "Un nombre no puede empezar ni terminar con un punto."],
    ["That name is too long.", "Ce nom est trop long.", "Ese nombre es demasiado largo."],
    ["A name can't contain / \\ : * ? \" < > or |.", "Un nom ne peut pas contenir / \\ : * ? \" < > ni |.", "Un nombre no puede contener / \\ : * ? \" < > ni |."],
    ["Windows keeps that name for itself. Choose another.", "Windows se réserve ce nom. Choisissez-en un autre.", "Windows reserva ese nombre. Elige otro."],
    ["A file with this name is already here.", "Un fichier porte déjà ce nom à cet endroit.", "Ya hay un archivo con este nombre aquí."],
    ["Choose another location.", "Choisissez un autre emplacement.", "Elige otra ubicación."],
    ["Choose a location.", "Choisissez un emplacement.", "Elige una ubicación."],
    ["Noura couldn't check that folder.", "Noura n'a pas pu vérifier ce dossier.", "Noura no pudo comprobar esa carpeta."],
    ["Noura can't save in {folder}. Choose another folder.", "Noura ne peut pas enregistrer dans {folder}. Choisissez un autre dossier.", "Noura no puede guardar en {folder}. Elige otra carpeta."],
    ["{folder} isn't a folder.", "{folder} n'est pas un dossier.", "{folder} no es una carpeta."],
    ["Something named “{name}” is already {place}.", "Un élément nommé « {name} » existe déjà {place!}.", "Ya hay algo llamado «{name}» {place!}."],
    ["Enter a name.", "Entrez un nom.", "Escribe un nombre."],
    // pdf.rs
    ["This PDF has no pages.", "Ce PDF n'a aucune page.", "Este PDF no tiene páginas."],
    ["Noura couldn't open this PDF.", "Noura n'a pas pu ouvrir ce PDF.", "Noura no pudo abrir este PDF."],
    ["This PDF is larger than 512 MB, the most Noura opens.", "Ce PDF dépasse 512 Mo, la taille maximale que Noura ouvre.", "Este PDF supera los 512 MB, lo máximo que abre Noura."],
    ["This PDF is locked in a way Noura can't unlock yet.", "Ce PDF est verrouillé d'une manière que Noura ne prend pas encore en charge.", "Este PDF está bloqueado de una forma que Noura aún no puede desbloquear."],
    ["Noura couldn't read this PDF. It may be damaged.", "Noura n'a pas pu lire ce PDF. Il est peut-être endommagé.", "Noura no pudo leer este PDF. Puede estar dañado."],
    // plugin-host's manifest.rs: what a plugin may do
    ["Read the files and folders in your workspace.", "Lire les fichiers et dossiers de votre espace de travail.", "Leer los archivos y carpetas de tu espacio de trabajo."],
    ["Add pages to the sidebar.", "Ajouter des pages à la barre latérale.", "Agregar páginas a la barra lateral."],
    ["Add its own kinds of files to your workspace, and create, change, move and delete them.", "Ajouter ses propres types de fichiers à votre espace de travail, et les créer, les modifier, les déplacer et les supprimer.", "Agregar sus propios tipos de archivos a tu espacio de trabajo, y crearlos, cambiarlos, moverlos y eliminarlos."],
    ["Connect to {host}.", "Se connecter à {host}.", "Conectarse a {host}."],
    ["Add commands to search and let other plugins run them.", "Ajouter des commandes à la recherche et laisser les autres extensions les exécuter.", "Agregar comandos a la búsqueda y dejar que otros complementos los ejecuten."],
    ["Run the {command} command of the {plugin} plugin.", "Exécuter la commande {command} de l'extension {plugin}.", "Ejecutar el comando {command} del complemento {plugin}."],
    ["Run the commands the {target} plugin offers.", "Exécuter les commandes qu'offre l'extension {target}.", "Ejecutar los comandos que ofrece el complemento {target}."],
    ["Add sections to the Files page.", "Ajouter des sections à la page Fichiers.", "Agregar secciones a la página Archivos."],
    ["Add a page to Settings.", "Ajouter une page aux réglages.", "Agregar una página a Ajustes."],
    ["Offer tools that AI assistants can use.", "Offrir des outils aux assistants IA.", "Ofrecer herramientas a los asistentes de IA."],
    ["Let AI use its “{tool}” tool without asking you.", "Laisser l'IA utiliser son outil « {tool} » sans vous demander.", "Dejar que la IA use su herramienta «{tool}» sin preguntarte."],
    ["Send your messages, chats and this workspace's content to the AI providers you set up, keep the chats in your workspace, and search the web and read public web pages when the AI asks to.", "Envoyer vos messages, vos conversations et le contenu de cet espace de travail aux fournisseurs d'IA que vous avez configurés, garder les conversations dans votre espace de travail, et chercher sur le web et lire des pages publiques quand l'IA le demande.", "Enviar tus mensajes, tus chats y el contenido de este espacio de trabajo a los proveedores de IA que configuraste, guardar los chats en tu espacio de trabajo, y buscar en la web y leer páginas públicas cuando la IA lo pida."],
    ["Record your microphone and the sound other apps play, and turn speech into text on this computer.", "Enregistrer votre micro et le son des autres applications, et transcrire la parole sur cet ordinateur.", "Grabar tu micrófono y el sonido de otras aplicaciones, y transcribir la voz en este equipo."],
    ["Answer keyboard shortcuts in any app, even with Noura's windows closed: {keys}.", "Répondre à des raccourcis clavier dans toutes les applications, même quand les fenêtres de Noura sont fermées : {keys}.", "Responder a atajos de teclado en cualquier aplicación, incluso con las ventanas de Noura cerradas: {keys}."],
    ["Paste text into the app you're typing in.", "Coller du texte dans l'application où vous écrivez.", "Pegar texto en la aplicación en la que escribes."],
    ["Add items to Noura's menu bar menu.", "Ajouter des éléments au menu de Noura dans la barre des menus.", "Agregar elementos al menú de Noura en la barra de menús."],
    ["Show notifications.", "Afficher des notifications.", "Mostrar notificaciones."],
    ["Schedule reminders.", "Programmer des rappels.", "Programar recordatorios."],
    ["Tell Noura when these happen, so your Orbs can act on them: {titles}.", "Signaler ces événements à Noura pour que vos Orbs puissent agir : {titles}.", "Avisar a Noura cuando ocurran estos eventos, para que tus Orbs puedan actuar: {titles}."],
    // plugins.rs
    ["The download stopped before it finished. Try again.", "Le téléchargement s'est arrêté avant la fin. Réessayez.", "La descarga se detuvo antes de terminar. Inténtalo de nuevo."],
    ["Couldn't save the plugin approvals.", "Impossible d'enregistrer les approbations d'extensions.", "No se pudieron guardar las aprobaciones de complementos."],
    ["It failed to start.", "Son démarrage a échoué.", "No se pudo iniciar."],
    ["Noura couldn't start the download.", "Noura n'a pas pu lancer le téléchargement.", "Noura no pudo iniciar la descarga."],
    ["Noura couldn't read the plugin. Try again.", "Noura n'a pas pu lire l'extension. Réessayez.", "Noura no pudo leer el complemento. Inténtalo de nuevo."],
    ["Noura couldn't start the install.", "Noura n'a pas pu lancer l'installation.", "Noura no pudo iniciar la instalación."],
    ["The install stopped before it finished. Try again.", "L'installation s'est arrêtée avant la fin. Réessayez.", "La instalación se detuvo antes de terminar. Inténtalo de nuevo."],
    ["Noura is installing this plugin already. Try again once it's done.", "Noura installe déjà cette extension. Réessayez quand ce sera fait.", "Noura ya está instalando este complemento. Inténtalo de nuevo cuando termine."],
    ["The plugin didn't install.", "L'extension ne s'est pas installée.", "El complemento no se instaló."],
    ["That isn't a plugin.", "Ce n'est pas une extension.", "Eso no es un complemento."],
    ["Open a workspace to turn plugins on or off.", "Ouvrez un espace de travail pour activer ou désactiver des extensions.", "Abre un espacio de trabajo para activar o desactivar complementos."],
    ["This plugin isn't installed on this device.", "Cette extension n'est pas installée sur cet appareil.", "Este complemento no está instalado en este dispositivo."],
    ["Only plugins from GitHub check for updates.", "Seules les extensions venant de GitHub vérifient les mises à jour.", "Solo los complementos de GitHub buscan actualizaciones."],
    ["Noura couldn't start checking for updates.", "Noura n'a pas pu lancer la vérification des mises à jour.", "Noura no pudo empezar a buscar actualizaciones."],
    ["This plugin isn't on in this workspace.", "Cette extension n'est pas activée dans cet espace de travail.", "Este complemento no está activado en este espacio de trabajo."],
    ["The new build didn't load: {0}", "La nouvelle version ne s'est pas chargée : {0!}", "La nueva versión no se cargó: {0!}"],
    ["It failed too often and stopped for this session.", "Elle a échoué trop souvent et s'est arrêtée pour cette session.", "Falló demasiadas veces y se detuvo durante esta sesión."],
    ["{0} Save the build again to retry.", "{0!} Enregistrez de nouveau la version pour réessayer.", "{0!} Guarda la versión otra vez para reintentar."],
    ["Its plugin isn't running.", "Son extension n'est pas en cours d'exécution.", "Su complemento no está en ejecución."],
    ["No running plugin offers the tool {plugin}/{name}.", "Aucune extension active n'offre l'outil {plugin}/{name}.", "Ningún complemento en ejecución ofrece la herramienta {plugin}/{name}."],
    ["The tool's arguments aren't JSON.", "Les arguments de l'outil ne sont pas du JSON.", "Los argumentos de la herramienta no son JSON."],
    ["The tool's arguments don't match its schema: {0}.", "Les arguments de l'outil ne correspondent pas à son schéma : {0}.", "Los argumentos de la herramienta no coinciden con su esquema: {0}."],
    ["No workspace is open for this tool.", "Aucun espace de travail n'est ouvert pour cet outil.", "No hay ningún espacio de trabajo abierto para esta herramienta."],
    ["You turned {shown} off in this workspace after this connection started, so Noura didn't run its tool. Nothing changed.", "Vous avez désactivé {shown} dans cet espace de travail après le début de cette connexion : Noura n'a pas exécuté son outil. Rien n'a changé.", "Desactivaste {shown} en este espacio de trabajo después de iniciar esta conexión, así que Noura no ejecutó su herramienta. Nada cambió."],
    ["Noura's AI built {shown}, so its tools work only in Noura.", "L'IA de Noura a créé {shown} : ses outils ne fonctionnent que dans Noura.", "La IA de Noura creó {shown}, así que sus herramientas solo funcionan en Noura."],
    ["{shown} is off in this workspace, so Noura didn't run its tool.", "{shown} est désactivé dans cet espace de travail : Noura n'a pas exécuté son outil.", "{shown} está desactivado en este espacio de trabajo, así que Noura no ejecutó su herramienta."],
    ["{shown} isn't installed on this device anymore, so Noura didn't run its tool. Nothing changed.", "{shown} n'est plus installé sur cet appareil : Noura n'a pas exécuté son outil. Rien n'a changé.", "{shown} ya no está instalado en este dispositivo, así que Noura no ejecutó su herramienta. Nada cambió."],
    ["You took back {shown}'s permission to offer tools on this device, so Noura didn't run its tool. Nothing changed.", "Vous avez retiré à {shown} l'autorisation d'offrir des outils sur cet appareil : Noura n'a pas exécuté son outil. Rien n'a changé.", "Retiraste a {shown} el permiso de ofrecer herramientas en este dispositivo, así que Noura no ejecutó su herramienta. Nada cambió."],
    ["No new build of this plugin is waiting.", "Aucune nouvelle version de cette extension n'est en attente.", "No hay ninguna versión nueva de este complemento en espera."],
    ["Noura couldn't read the archive.", "Noura n'a pas pu lire l'archive.", "Noura no pudo leer el archivo comprimido."],
    ["The archive is larger than {0} MB.", "L'archive dépasse {0} Mo.", "El archivo comprimido supera los {0} MB."],
    // plugins/config.rs
    ["The settings file hasn't downloaded yet.", "Le fichier de réglages n'est pas encore téléchargé.", "El archivo de ajustes aún no se ha descargado."],
    ["Noura couldn't read or write the settings.", "Noura n'a pas pu lire ou écrire les réglages.", "Noura no pudo leer ni escribir los ajustes."],
    // plugins/navigation.rs
    ["Noura opens things only when you act.", "Noura n'ouvre des éléments que lorsque vous agissez.", "Noura abre cosas solo cuando tú actúas."],
    ["Noura trashes things only when you act.", "Noura ne met des éléments à la corbeille que lorsque vous agissez.", "Noura mueve cosas a la papelera solo cuando tú actúas."],
    ["Noura opens only web addresses.", "Noura n'ouvre que des adresses web.", "Noura solo abre direcciones web."],
    // plugins/reader.rs
    ["The file is larger than 16 MB.", "Le fichier dépasse 16 Mo.", "El archivo supera los 16 MB."],
    // plugins/worker.rs
    ["Its panel in a note failed: {message}", "Son panneau dans une note a échoué : {message!}", "Su panel en una nota falló: {message!}"],
    ["Its command failed: {message}", "Sa commande a échoué : {message!}", "Su comando falló: {message!}"],
    ["It failed while listing its object types.", "Elle a échoué en listant ses types d'objets.", "Falló al listar sus tipos de objetos."],
    ["Noura didn't add the type {object_type}: {error}", "Noura n'a pas ajouté le type {object_type} : {error!}", "Noura no agregó el tipo {object_type}: {error!}"],
    ["The plugin ran longer than its time limit of {0}, so Noura stopped it.", "L'extension a dépassé sa limite de temps de {0!}, et Noura l'a arrêtée.", "El complemento superó su límite de tiempo de {0!}, así que Noura lo detuvo."],
    ["The plugin needed more than its {0} MB of memory, so Noura stopped it.", "L'extension a dépassé ses {0} Mo de mémoire, et Noura l'a arrêtée.", "El complemento necesitó más de sus {0} MB de memoria, así que Noura lo detuvo."],
    ["The plugin failed too often. Try again in Settings > Plugins.", "L'extension a échoué trop souvent. Réessayez dans Réglages > Extensions.", "El complemento falló demasiadas veces. Inténtalo de nuevo en Ajustes > Complementos."],
    ["This plugin needs a newer version of Noura.", "Cette extension nécessite une version plus récente de Noura.", "Este complemento necesita una versión más reciente de Noura."],
    ["The plugin was busy. Try again.", "L'extension était occupée. Réessayez.", "El complemento estaba ocupado. Inténtalo de nuevo."],
    ["The plugin needs a permission it doesn't have. Check its page in Settings > Plugins.", "Il manque une autorisation à l'extension. Vérifiez sa page dans Réglages > Extensions.", "Al complemento le falta un permiso. Revisa su página en Ajustes > Complementos."],
    ["The plugin doesn't offer this.", "L'extension n'offre pas ceci.", "El complemento no ofrece esto."],
    ["The plugin failed: {error}", "L'extension a échoué : {error}", "El complemento falló: {error}"],
    ["The plugin failed while drawing this view.", "L'extension a échoué en affichant cette vue.", "El complemento falló al dibujar esta vista."],
    ["The plugin failed while handling what you did.", "L'extension a échoué en traitant votre action.", "El complemento falló al procesar lo que hiciste."],
    ["The plugin failed while running it.", "L'extension a échoué pendant son exécution.", "El complemento falló durante su ejecución."],
    ["The plugin failed while listing these rows.", "L'extension a échoué en listant ces lignes.", "El complemento falló al listar estas filas."],
    // problems.rs
    ["{0} has a {1} property that the {plugin} plugin doesn't accept.", "La propriété {1} de {0} n'est pas acceptée par l'extension {plugin}.", "{0} tiene una propiedad {1} que el complemento {plugin} no acepta."],
    ["Noura can't read the properties at the top of {path}.", "Noura ne peut pas lire les propriétés en haut de {path}.", "Noura no puede leer las propiedades al principio de {path}."],
    ["{path} links to an object that no longer exists.", "{path} contient un lien vers un objet qui n'existe plus.", "{path} enlaza a un objeto que ya no existe."],
    ["Noura has no permission to read the folder {path}.", "Noura n'a pas l'autorisation de lire le dossier {path}.", "Noura no tiene permiso para leer la carpeta {path}."],
    ["Noura couldn't update the links in {path}, so check them.", "Noura n'a pas pu mettre à jour les liens dans {path}. Vérifiez-les.", "Noura no pudo actualizar los enlaces de {path}, así que revísalos."],
    ["A name {place} has characters Noura can't represent, so Noura leaves it as it is. Rename it in another app to use it in Noura.", "Un nom {place!} contient des caractères que Noura ne peut pas représenter. Noura le laisse tel quel. Renommez-le dans une autre application pour l'utiliser dans Noura.", "Un nombre {place!} tiene caracteres que Noura no puede representar, así que lo deja como está. Cámbialo en otra aplicación para usarlo en Noura."],
    // recents.rs
    ["Couldn't update recent workspaces.", "Impossible de mettre à jour les espaces de travail récents.", "No se pudieron actualizar los espacios de trabajo recientes."],
    // remote_images.rs
    ["That address isn’t an image.", "Cette adresse n'est pas une image.", "Esa dirección no es una imagen."],
    ["The image is larger than 20 MB.", "L'image dépasse 20 Mo.", "La imagen supera los 20 MB."],
    ["The image took too long to load.", "L'image a mis trop de temps à charger.", "La imagen tardó demasiado en cargarse."],
    ["Noura loads images only from web addresses.", "Noura ne charge que les images d'adresses web.", "Noura solo carga imágenes desde direcciones web."],
    ["Noura doesn’t load images from this computer or a private network.", "Noura ne charge pas d'images de cet ordinateur ni d'un réseau privé.", "Noura no carga imágenes de este equipo ni de una red privada."],
    ["Noura couldn’t load the image.", "Noura n'a pas pu charger l'image.", "Noura no pudo cargar la imagen."],
    // search.rs
    ["Search isn't available right now.", "La recherche n'est pas disponible pour le moment.", "La búsqueda no está disponible ahora."],
    ["Enter a folder inside this workspace as the file tree shows it, such as Notes or Notes/Ideas.", "Entrez un dossier de cet espace de travail tel qu'il s'affiche dans l'arborescence, comme Notes ou Notes/Idées.", "Escribe una carpeta de este espacio de trabajo tal como aparece en el árbol de archivos, como Notas o Notas/Ideas."],
    // shares.rs
    ["Sign in and turn on sync to share.", "Connectez-vous et activez la synchronisation pour partager.", "Inicia sesión y activa la sincronización para compartir."],
    // The speech crate
    ["Noura can't use the microphone. Allow it in your system's privacy settings.", "Noura n'a pas accès au micro. Autorisez Noura dans les réglages de confidentialité de votre système.", "Noura no puede usar el micrófono. Permite el acceso en los ajustes de privacidad de tu sistema."],
    ["Connect a microphone and try again.", "Branchez un micro et réessayez.", "Conecta un micrófono e inténtalo de nuevo."],
    ["Another app is using the microphone. Close it and try again.", "Une autre application utilise le micro. Fermez-la et réessayez.", "Otra aplicación está usando el micrófono. Ciérrala e inténtalo de nuevo."],
    ["The microphone stopped working. Check it and try again.", "Le micro a cessé de fonctionner. Vérifiez-le et réessayez.", "El micrófono dejó de funcionar. Revísalo e inténtalo de nuevo."],
    ["That microphone isn't connected. Connect it or choose another.", "Ce micro n'est pas branché. Branchez-le ou choisissez-en un autre.", "Ese micrófono no está conectado. Conéctalo o elige otro."],
    ["Noura can't record system audio on this computer.", "Noura ne peut pas enregistrer l'audio système sur cet ordinateur.", "Noura no puede grabar el audio del sistema en este equipo."],
    ["Noura can't record the microphone on this device.", "Noura ne peut pas enregistrer le micro sur cet appareil.", "Noura no puede grabar el micrófono en este dispositivo."],
    ["Noura can't paste into other apps on this device.", "Noura ne peut pas coller dans d'autres apps sur cet appareil.", "Noura no puede pegar en otras apps en este dispositivo."],
    ["Noura found no sound server to record system audio from. Start PipeWire or PulseAudio and try again.", "Noura n'a trouvé aucun serveur de son pour enregistrer l'audio système. Démarrez PipeWire ou PulseAudio et réessayez.", "Noura no encontró ningún servidor de sonido para grabar el audio del sistema. Inicia PipeWire o PulseAudio e inténtalo de nuevo."],
    ["System audio didn't start. Try again.", "L'audio système n'a pas démarré. Réessayez.", "El audio del sistema no se inició. Inténtalo de nuevo."],
    ["Noura can't record system audio. It needs macOS 14.4 or later and the permission to record system audio.", "Noura ne peut pas enregistrer l'audio système. Il faut macOS 14.4 ou une version plus récente et l'autorisation d'enregistrer l'audio système.", "Noura no puede grabar el audio del sistema. Necesita macOS 14.4 o posterior y permiso para grabar el audio del sistema."],
    ["Noura can't record system audio from this output device. Choose another in your system's sound settings.", "Noura ne peut pas enregistrer l'audio système de cet appareil de sortie. Choisissez-en un autre dans les réglages de son de votre système.", "Noura no puede grabar el audio del sistema de este dispositivo de salida. Elige otro en los ajustes de sonido de tu sistema."],
    ["Free up {size} MB to download this model.", "Libérez {size} Mo pour télécharger ce modèle.", "Libera {size} MB para descargar este modelo."],
    ["Free up {size} GB to download this model.", "Libérez {size} Go pour télécharger ce modèle.", "Libera {size} GB para descargar este modelo."],
    ["The download stopped. Check your connection and try again.", "Le téléchargement s'est arrêté. Vérifiez votre connexion et réessayez.", "La descarga se detuvo. Revisa tu conexión e inténtalo de nuevo."],
    ["The download stopped getting data. Check your connection and try again.", "Le téléchargement ne reçoit plus de données. Vérifiez votre connexion et réessayez.", "La descarga dejó de recibir datos. Revisa tu conexión e inténtalo de nuevo."],
    ["The downloaded model was damaged. Download it again.", "Le modèle téléchargé était endommagé. Téléchargez-le de nouveau.", "El modelo descargado estaba dañado. Descárgalo de nuevo."],
    ["The catalog names no repository.", "Le catalogue n'indique aucun dépôt.", "El catálogo no indica ningún repositorio."],
    ["Noura couldn't load the model. Download it again in Settings.", "Noura n'a pas pu charger le modèle. Téléchargez-le de nouveau dans les réglages.", "Noura no pudo cargar el modelo. Descárgalo de nuevo en Ajustes."],
    ["Noura couldn't transcribe this audio. Try another model in Settings.", "Noura n'a pas pu transcrire cet audio. Essayez un autre modèle dans les réglages.", "Noura no pudo transcribir este audio. Prueba otro modelo en Ajustes."],
    ["Download {model} in Settings first.", "Téléchargez d'abord {model} dans les réglages.", "Primero descarga {model} en Ajustes."],
    ["Download {model} first.", "Téléchargez d'abord {model}.", "Primero descarga {model}."],
    ["Download a speech model in Settings first.", "Téléchargez d'abord un modèle vocal dans les réglages.", "Primero descarga un modelo de voz en Ajustes."],
    ["Noura has no such model. Choose another in Settings.", "Noura n'a pas ce modèle. Choisissez-en un autre dans les réglages.", "Noura no tiene ese modelo. Elige otro en Ajustes."],
    ["A recording needs at least one source.", "Un enregistrement a besoin d'au moins une source.", "Una grabación necesita al menos una fuente."],
    ["Noura is recording.", "Noura enregistre.", "Noura está grabando."],
    ["The recording has stopped.", "L'enregistrement est arrêté.", "La grabación se detuvo."],
    ["The recording was cancelled.", "L'enregistrement a été annulé.", "La grabación se canceló."],
    ["The recording hasn't finished yet.", "L'enregistrement n'est pas encore terminé.", "La grabación aún no ha terminado."],
    ["The recording hasn't finished, or you already said how it ended.", "L'enregistrement n'est pas terminé, ou sa fin a déjà été indiquée.", "La grabación no ha terminado, o ya se indicó cómo terminó."],
    ["This recording's audio is gone.", "L'audio de cet enregistrement n'existe plus.", "El audio de esta grabación ya no existe."],
    ["Noura couldn't write the audio.", "Noura n'a pas pu écrire l'audio.", "Noura no pudo escribir el audio."],
    ["Noura couldn't write its speech files. Check the disk.", "Noura n'a pas pu écrire ses fichiers vocaux. Vérifiez le disque.", "Noura no pudo escribir sus archivos de voz. Revisa el disco."],
    ["Noura couldn't save its speech choices.", "Noura n'a pas pu enregistrer vos choix pour la voix.", "Noura no pudo guardar tus opciones de voz."],
    ["Noura couldn't use the clipboard. Try again.", "Noura n'a pas pu utiliser le presse-papiers. Réessayez.", "Noura no pudo usar el portapapeles. Inténtalo de nuevo."],
    ["Noura couldn't press keys in the other app. Allow Noura in your system's accessibility settings.", "Noura n'a pas pu saisir de texte dans l'autre application. Autorisez Noura dans les réglages d'accessibilité de votre système.", "Noura no pudo pulsar teclas en la otra aplicación. Permite el acceso de Noura en los ajustes de accesibilidad de tu sistema."],
    ["Noura was busy and couldn't paste. Try again.", "Noura n'a pas pu coller à temps. Réessayez.", "Noura no pudo pegar a tiempo. Inténtalo de nuevo."],
    ["Noura was busy and couldn't copy. Try again.", "Noura n'a pas pu copier à temps. Réessayez.", "Noura no pudo copiar a tiempo. Inténtalo de nuevo."],
    ["Noura needs wtype, dotool or ydotool to paste under Wayland. Install one.", "Noura a besoin de wtype, dotool ou ydotool pour coller sous Wayland. Installez l'un d'eux.", "Noura necesita wtype, dotool o ydotool para pegar en Wayland. Instala uno."],
    // speech_kernel.rs
    ["Notification", "Notification", "Notificación"],
    ["Noura can't paste here.", "Noura ne peut pas coller ici.", "Noura no puede pegar aquí."],
    ["Noura can't copy here.", "Noura ne peut pas copier ici.", "Noura no puede copiar aquí."],
    ["Noura couldn't save the audio in the workspace. Check the disk.", "Noura n'a pas pu enregistrer l'audio dans l'espace de travail. Vérifiez le disque.", "Noura no pudo guardar el audio en el espacio de trabajo. Revisa el disco."],
    ["Noura couldn't find a free name for the audio.", "Noura n'a pas trouvé de nom libre pour l'audio.", "Noura no encontró un nombre libre para el audio."],
    ["Noura pastes only when you act.", "Noura ne colle que lorsque vous agissez.", "Noura pega solo cuando tú actúas."],
    ["Noura previews only when you act in Settings.", "Noura ne montre un aperçu que lorsque vous agissez dans les réglages.", "Noura muestra una vista previa solo cuando tú actúas en los ajustes."],
    ["Noura shows notifications only when you act.", "Noura n'affiche des notifications que lorsque vous agissez.", "Noura muestra notificaciones solo cuando tú actúas."],
    ["Noura couldn't show the notification.", "Noura n'a pas pu afficher la notification.", "Noura no pudo mostrar la notificación."],
    // sync.rs
    ["A file's path can't sync, because its name doesn't work on every computer.", "Le chemin d'un fichier ne peut pas être synchronisé, car son nom ne fonctionne pas sur tous les ordinateurs.", "La ruta de un archivo no se puede sincronizar porque su nombre no funciona en todos los equipos."],
    // sync/account_heads.rs
    ["The system's credential store failed.", "Le trousseau du système a échoué.", "Falló el almacén de credenciales del sistema."],
    ["Noura can't update this computer's sync records.", "Noura ne peut pas mettre à jour les données de synchronisation de cet ordinateur.", "Noura no puede actualizar los registros de sincronización de este equipo."],
    ["Noura can't read this computer's sync records.", "Noura ne peut pas lire les données de synchronisation de cet ordinateur.", "Noura no puede leer los registros de sincronización de este equipo."],
    // sync/blobs.rs
    ["A file the server sent didn't check out.", "Un fichier envoyé par le serveur n'a pas passé la vérification.", "Un archivo que envió el servidor no pasó la comprobación."],
    ["Noura can't read a file it was uploading.", "Noura ne peut pas lire un fichier en cours d'envoi.", "Noura no puede leer un archivo que estaba subiendo."],
    ["Noura can't keep a file it downloaded.", "Noura ne peut pas garder un fichier téléchargé.", "Noura no puede conservar un archivo que descargó."],
    // sync/device.rs
    ["Enter the server's address, like https://sync.noura.app.", "Entrez l'adresse du serveur, comme https://sync.noura.app.", "Escribe la dirección del servidor, como https://sync.noura.app."],
    ["The server's address must start with https://.", "L'adresse du serveur doit commencer par https://.", "La dirección del servidor debe empezar por https://."],
    ["Enter only the address, like https://sync.noura.app.", "Entrez seulement l'adresse, comme https://sync.noura.app.", "Escribe solo la dirección, como https://sync.noura.app."],
    ["Your browser didn't open.", "Votre navigateur ne s'est pas ouvert.", "Tu navegador no se abrió."],
    ["You refused the sign-in. Sign in again to retry.", "Vous avez refusé la connexion. Reconnectez-vous pour réessayer.", "Rechazaste el inicio de sesión. Vuelve a iniciar sesión para reintentar."],
    ["The sign-in code expired. Sign in again.", "Le code de connexion a expiré. Reconnectez-vous.", "El código de inicio de sesión caducó. Vuelve a iniciar sesión."],
    ["Sign out of another account on this server first.", "Déconnectez-vous d'abord de l'autre compte sur ce serveur.", "Primero cierra la sesión de la otra cuenta en este servidor."],
    // sync/invitations.rs
    ["This invitation link doesn't work. Ask for a new one.", "Ce lien d'invitation ne fonctionne pas. Demandez-en un nouveau.", "Este enlace de invitación no funciona. Pide uno nuevo."],
    ["This invitation is for another sync server.", "Cette invitation est pour un autre serveur de synchronisation.", "Esta invitación es para otro servidor de sincronización."],
    ["Noura can't use its list of invitations.", "Noura ne peut pas utiliser sa liste d'invitations.", "Noura no puede usar su lista de invitaciones."],
    ["An invitation makes someone an admin, an editor or a viewer.", "Une invitation donne le rôle d'administrateur, d'éditeur ou de lecteur.", "Una invitación asigna el rol de administrador, editor o lector."],
    ["Only the device that sent it can copy its link.", "Seul l'appareil qui l'a envoyée peut copier son lien.", "Solo el dispositivo que la envió puede copiar su enlace."],
    // sync/recovery.rs
    ["Keep the kit and its secret apart.", "Conservez la trousse et son secret séparément.", "Guarda el kit y su secreto por separado."],
    ["Choose a new file for the kit; that one exists.", "Choisissez un nouveau fichier pour la trousse ; celui-ci existe déjà.", "Elige un archivo nuevo para el kit; ese ya existe."],
    ["The kit file couldn't be written: {e}", "Impossible d'écrire le fichier de trousse : {e}", "No se pudo escribir el archivo del kit: {e}"],
    ["Noura couldn't save the new kit's file, and the old kit no longer works. Export a kit again.", "Noura n'a pas pu enregistrer le fichier de la nouvelle trousse, et l'ancienne ne fonctionne plus. Exportez de nouveau une trousse.", "Noura no pudo guardar el archivo del kit nuevo y el anterior ya no funciona. Exporta un kit de nuevo."],
    ["The kit file couldn't be read: {e}", "Impossible de lire le fichier de trousse : {e}", "No se pudo leer el archivo del kit: {e}"],
    ["Save the kit outside every workspace, so it never syncs.", "Enregistrez la trousse hors de tout espace de travail pour qu'elle ne se synchronise jamais.", "Guarda el kit fuera de cualquier espacio de trabajo para que nunca se sincronice."],
    ["Sign in or sign out of the account on this server before you recover.", "Connectez-vous au compte sur ce serveur ou déconnectez-vous-en avant la récupération.", "Inicia o cierra sesión en la cuenta de este servidor antes de recuperarla."],
    ["This kit belongs to another sync server.", "Cette trousse appartient à un autre serveur de synchronisation.", "Este kit pertenece a otro servidor de sincronización."],
    // sync/registry.rs
    ["Noura can't use its list of synced folders.", "Noura ne peut pas utiliser sa liste de dossiers synchronisés.", "Noura no puede usar su lista de carpetas sincronizadas."],
    // sync/removal.rs
    ["Noura can't remove this device.", "Noura ne peut pas retirer cet appareil.", "Noura no puede quitar este dispositivo."],
    // sync/shares.rs
    ["Noura can't use its list of share links.", "Noura ne peut pas utiliser sa liste de liens de partage.", "Noura no puede usar su lista de enlaces compartidos."],
    ["This note is too large to share. A shared note holds at most 960 KB.", "Cette note est trop volumineuse pour être partagée. Une note partagée contient au plus 960 Ko.", "Esta nota es demasiado grande para compartirla. Una nota compartida admite como máximo 960 KB."],
    ["Noura can't encrypt this note.", "Noura ne peut pas chiffrer cette note.", "Noura no puede cifrar esta nota."],
    ["A link expires in 1 to 30 days.", "Un lien expire après 1 à 30 jours.", "Un enlace caduca entre 1 y 30 días."],
    ["Only the device that created a link can update it.", "Seul l'appareil qui a créé un lien peut le mettre à jour.", "Solo el dispositivo que creó un enlace puede actualizarlo."],
    // sync/workspace.rs
    ["Noura can't read this folder.", "Noura ne peut pas lire ce dossier.", "Noura no puede leer esta carpeta."],
    ["Choose an empty folder to download the workspace into.", "Choisissez un dossier vide où télécharger l'espace de travail.", "Elige una carpeta vacía para descargar el espacio de trabajo."],
    ["Noura can't read a file it was syncing.", "Noura ne peut pas lire un fichier en cours de synchronisation.", "Noura no puede leer un archivo que estaba sincronizando."],
    // local-core's engine/typed.rs
    ["Check the files that wait for you in Settings > Sync & Account so syncing can continue.", "Vérifiez les fichiers qui vous attendent dans Réglages > Sync et compte pour que la synchronisation reprenne.", "Revisa los archivos que te esperan en Ajustes > Sync y cuenta para que la sincronización continúe."],
    // sync/workspace/domains.rs
    ["This folder is already inside a restricted folder.", "Ce dossier se trouve déjà dans un dossier restreint.", "Esta carpeta ya está dentro de una carpeta restringida."],
    // sync/workspace/rebuild.rs
    ["That workspace is still open. Choose an empty folder.", "Cet espace de travail est encore ouvert. Choisissez un dossier vide.", "Ese espacio de trabajo sigue abierto. Elige una carpeta vacía."],
    ["Noura can't keep your earlier version.", "Noura ne peut pas garder votre version antérieure.", "Noura no puede conservar tu versión anterior."],
    ["Noura can't read the kept version.", "Noura ne peut pas lire la version conservée.", "Noura no puede leer la versión conservada."],
    ["Restored", "Restauré", "Restaurado"],
    // sync/workspace/restore.rs
    ["Noura can't keep this version.", "Noura ne peut pas garder cette version.", "Noura no puede conservar esta versión."],
    ["Only the workspace's owner can set it up again.", "Seul le propriétaire de l'espace de travail peut le configurer de nouveau.", "Solo el propietario del espacio de trabajo puede volver a configurarlo."],
    // sync/workspace/text.rs
    ["Live editing stopped on this computer.", "L'édition en direct s'est arrêtée sur cet ordinateur.", "La edición en vivo se detuvo en este equipo."],
    ["Noura can't read this note's live document.", "Noura ne peut pas lire le document en direct de cette note.", "Noura no puede leer el documento en vivo de esta nota."],
    // updates.rs
    ["Noura couldn't install version {installing} and kept this version running. Try again later.", "Noura n'a pas pu installer la version {installing} et continue avec celle-ci. Réessayez plus tard.", "Noura no pudo instalar la versión {installing} y siguió con esta. Inténtalo de nuevo más tarde."],
    ["{problem} Version {installing} runs the next time you open Noura.", "{problem!} La version {installing} démarrera à la prochaine ouverture de Noura.", "{problem!} La versión {installing} se usará la próxima vez que abras Noura."],
    ["Couldn't start installing. Quit Noura and open it again.", "Impossible de lancer l'installation. Quittez Noura et rouvrez-la.", "No se pudo empezar la instalación. Cierra Noura y ábrela de nuevo."],
    ["Couldn't finish updating. Try again later.", "Impossible de terminer la mise à jour. Réessayez plus tard.", "No se pudo terminar la actualización. Inténtalo de nuevo más tarde."],
    ["Can't reach the update server. Check your connection.", "Impossible de joindre le serveur de mises à jour. Vérifiez votre connexion.", "No se puede conectar con el servidor de actualizaciones. Revisa tu conexión."],
    ["The download's signature didn't match Noura's key, so Noura deleted it.", "La signature du téléchargement ne correspond pas à la clé de Noura : Noura l'a supprimé.", "La firma de la descarga no coincide con la clave de Noura, así que Noura la eliminó."],
    ["Noura installed version {version} but couldn't restart. Quit Noura and open it again.", "Noura a installé la version {version}, mais n'a pas pu redémarrer. Quittez Noura et rouvrez-la.", "Noura instaló la versión {version}, pero no pudo reiniciarse. Cierra Noura y ábrela de nuevo."],
    ["Couldn't update. Try again later.", "Impossible de faire la mise à jour. Réessayez plus tard.", "No se pudo actualizar. Inténtalo de nuevo más tarde."],
    ["Noura didn't restart, because it couldn't save “{0}”. {1} Save it or trash it, then restart; quitting loses that change.", "Noura n'a pas redémarré, car elle n'a pas pu enregistrer « {0} ». {1!} Enregistrez-le ou mettez-le à la corbeille, puis redémarrez ; quitter fait perdre cette modification.", "Noura no se reinició porque no pudo guardar «{0}». {1!} Guárdalo o muévelo a la papelera y reinicia; si sales, pierdes ese cambio."],
    // viewers.rs
    ["This image is larger than 20 MB, the most Noura shows.", "Cette image dépasse 20 Mo, la taille maximale que Noura affiche.", "Esta imagen supera los 20 MB, lo máximo que muestra Noura."],
    ["Noura couldn't open this image.", "Noura n'a pas pu ouvrir cette image.", "Noura no pudo abrir esta imagen."],
    // workspace.rs
    ["That workspace isn't in the recent list anymore.", "Cet espace de travail n'est plus dans la liste des récents.", "Ese espacio de trabajo ya no está en la lista de recientes."],
    // Parts and whole lines built from several pieces
    ["This computer", "Cet ordinateur", "Este equipo"],
    ["this computer", "cet ordinateur", "este equipo"],
    ["This Mac", "Ce Mac", "Este Mac"],
    ["this Mac", "ce Mac", "este Mac"],
    ["This PC", "Ce PC", "Este PC"],
    ["this PC", "ce PC", "este PC"],
    ["Anywhere", "Partout", "En todas partes"],
    ["Editor", "Éditeur", "Editor"],
    ["admin", "administrateur", "administrador"],
    ["editor", "éditeur", "editor"],
    ["viewer", "lecteur", "lector"],
    ["owner", "propriétaire", "propietario"],
    ["an admin", "administrateur", "administrador"],
    ["an editor", "éditeur", "editor"],
    ["a viewer", "lecteur", "lector"],
    ["device {0}", "l'appareil {0}", "el dispositivo {0}"],
    ["in {folder}", "dans {folder}", "en {folder}"],
    ["1 file", "1 fichier", "1 archivo"],
    ["{0} files", "{0} fichiers", "{0} archivos"],
    ["1 second", "1 seconde", "1 segundo"],
    ["{0} seconds", "{0} secondes", "{0} segundos"],
    ["1 minute", "1 minute", "1 minuto"],
    ["{0} minutes", "{0} minutes", "{0} minutos"],
    ["Device {0} {1!}: recovery kit Device {2}.", "L'appareil {0} {1!} : trousse de récupération, appareil {2}.", "El dispositivo {0} {1!}: kit de recuperación, dispositivo {2}."],
    ["Device {0} {1!}: Device {2}.", "L'appareil {0} {1!} : appareil {2}.", "El dispositivo {0} {1!}: dispositivo {2}."],
    ["Device {0} {1!} in workspace {2} at revision {3}.", "L'appareil {0} {1!} dans l'espace de travail {2}, à la révision {3}.", "El dispositivo {0} {1!} en el espacio de trabajo {2}, en la revisión {3}."],
    ["Moved to {0!}. `{1}` stopped.", "Déplacée vers {0!}. `{1}` s'est arrêtée.", "Se movió a {0!}. `{1}` se detuvo."],
    ["Moved to {0!}. Signs out of {1}.", "Déplacée vers {0!}. Se déconnecte de {1}.", "Se movió a {0!}. Cierra sesión en {1}."],
    ["Moved to {0!}. `{1}` stopped. Signs out of {2}.", "Déplacée vers {0!}. `{1}` s'est arrêtée. Se déconnecte de {2}.", "Se movió a {0!}. `{1}` se detuvo. Cierra sesión en {2}."],
    ["Moved to {0!} while {1!} slept. `{2}` stopped.", "Déplacée vers {0!} pendant la veille de {1!}. `{2}` s'est arrêtée.", "Se movió a {0!} mientras {1!} estaba en reposo. `{2}` se detuvo."],
    ["Moved to {0!} while {1!} slept. Signs out of {2}.", "Déplacée vers {0!} pendant la veille de {1!}. Se déconnecte de {2}.", "Se movió a {0!} mientras {1!} estaba en reposo. Cierra sesión en {2}."],
    ["Moved to {0!} while {1!} slept. `{2}` stopped. Signs out of {3}.", "Déplacée vers {0!} pendant la veille de {1!}. `{2}` s'est arrêtée. Se déconnecte de {3}.", "Se movió a {0!} mientras {1!} estaba en reposo. `{2}` se detuvo. Cierra sesión en {3}."],
    ["Stops `{0}`. Signs out of {1}.", "Arrête `{0}`. Se déconnecte de {1}.", "Detiene `{0}`. Cierra sesión en {1}."],
    ["{path} isn't a folder.", "{path} n'est pas un dossier.", "{path} no es una carpeta."],
    ["{path} isn't there. Connect its drive and try again.", "{path} est introuvable. Branchez son disque et réessayez.", "{path} no está ahí. Conecta su unidad e inténtalo de nuevo."],
    ["The .noura folder in {path} is a link, so Noura won't use it.", "Le dossier .noura dans {path} est un lien : Noura ne l'utilisera pas.", "La carpeta .noura en {path} es un enlace, así que Noura no la usará."],
    ["The settings file .noura/workspace.yaml in {path} is a link, so Noura won't use it.", "Le fichier de réglages .noura/workspace.yaml dans {path} est un lien : Noura ne l'utilisera pas.", "El archivo de ajustes .noura/workspace.yaml en {path} es un enlace, así que Noura no lo usará."],
    ["{path} has no .noura/workspace.yaml. Choose Open folder to make it a new workspace.", "{path} n'a pas de fichier .noura/workspace.yaml. Choisissez Ouvrir un dossier pour en faire un nouvel espace de travail.", "{path} no tiene .noura/workspace.yaml. Elige Abrir carpeta para convertirla en un espacio de trabajo nuevo."],
    ["Noura stopped saving it before the write finished.", "Noura a cessé d'enregistrer avant la fin de l'écriture.", "Noura dejó de guardarlo antes de terminar la escritura."],
    ["{0} use the same ID. Remove the id line from the copy.", "{0} utilisent le même identifiant. Retirez la ligne id de la copie.", "{0} usan el mismo ID. Quita la línea id de la copia."],
    ["{0} use the same ID. Remove the id line from the copies.", "{0} utilisent le même identifiant. Retirez la ligne id des copies.", "{0} usan el mismo ID. Quita la línea id de las copias."],
    // local-core/src/engine/scan.rs
    ["Some files couldn't be checked. They stay as they were until the next check.", "Certains fichiers n'ont pas pu être vérifiés. Ils restent tels quels jusqu'à la prochaine vérification.", "Algunos archivos no se pudieron comprobar. Quedan tal como estaban hasta la próxima comprobación."],
    ["A file or folder name here has characters Noura can't represent, so Noura leaves it as it is. Rename it in another app to use it in Noura.", "Un nom de fichier ou de dossier ici contient des caractères que Noura ne peut pas représenter. Noura le laisse tel quel. Renommez-le dans une autre application pour l'utiliser dans Noura.", "Un nombre de archivo o carpeta aquí tiene caracteres que Noura no puede representar, así que lo deja como está. Cámbialo en otra aplicación para usarlo en Noura."],
    ["This file can't be read. Check that you have permission to open it.", "Ce fichier ne peut pas être lu. Vérifiez que vous avez l'autorisation de l'ouvrir.", "Este archivo no se puede leer. Comprueba que tienes permiso para abrirlo."],
    ["This folder can't be opened. Check that you have permission to open it.", "Ce dossier ne peut pas être ouvert. Vérifiez que vous avez l'autorisation de l'ouvrir.", "Esta carpeta no se puede abrir. Comprueba que tienes permiso para abrirla."],
    // folder_sync.rs, the files sync skips
    ["The workspace folder: a link to another place", "Le dossier de l'espace de travail : un lien vers un autre endroit", "La carpeta del espacio de trabajo: un enlace a otro lugar"],
    ["The workspace folder: a name here has characters sync can't carry", "Le dossier de l'espace de travail : un nom ici contient des caractères que la synchronisation ne prend pas en charge", "La carpeta del espacio de trabajo: un nombre aquí tiene caracteres que la sincronización no admite"],
    ["The workspace folder: its path can't be carried", "Le dossier de l'espace de travail : son chemin ne peut pas être synchronisé", "La carpeta del espacio de trabajo: su ruta no se puede sincronizar"],
    ["The workspace folder: Noura can't read it", "Le dossier de l'espace de travail : Noura ne peut pas le lire", "La carpeta del espacio de trabajo: Noura no puede leerlo"],
    ["The workspace folder: it isn't downloaded from the cloud yet", "Le dossier de l'espace de travail : il n'est pas encore téléchargé depuis le nuage", "La carpeta del espacio de trabajo: aún no se ha descargado de la nube"],
    ["The workspace folder: another file has the same ID", "Le dossier de l'espace de travail : un autre fichier a le même identifiant", "La carpeta del espacio de trabajo: otro archivo tiene el mismo ID"],
    ["The workspace folder: it's above the limit of 2 GiB for one file", "Le dossier de l'espace de travail : il dépasse la limite de 2 Gio par fichier", "La carpeta del espacio de trabajo: supera el límite de 2 GiB por archivo"],
    ["The workspace folder: it's larger than this workspace's plan allows for one file", "Le dossier de l'espace de travail : il dépasse la taille par fichier permise par le forfait de cet espace de travail", "La carpeta del espacio de trabajo: supera el tamaño por archivo que permite el plan de este espacio de trabajo"],
    ["The workspace folder: it waits until you confirm who may see this folder", "Le dossier de l'espace de travail : il attend que vous confirmiez qui peut voir ce dossier", "La carpeta del espacio de trabajo: espera a que confirmes quién puede ver esta carpeta"],
    ["The workspace folder: it moved into or out of a restricted folder", "Le dossier de l'espace de travail : il est entré dans un dossier restreint ou en est sorti", "La carpeta del espacio de trabajo: entró en una carpeta restringida o salió de ella"],
    ["The workspace folder: your role can't edit here, so your change stays on this computer", "Le dossier de l'espace de travail : votre rôle ne permet pas de modifier ici : votre modification reste sur cet ordinateur", "La carpeta del espacio de trabajo: tu rol no permite editar aquí, así que tu cambio se queda en este equipo"],
    ["The workspace folder: it waits until Noura finishes bringing in changes", "Le dossier de l'espace de travail : il attend que Noura finisse d'intégrer des modifications", "La carpeta del espacio de trabajo: espera a que Noura termine de incorporar cambios"],
    ["{path}: a link to another place", "{path} : un lien vers un autre endroit", "{path}: un enlace a otro lugar"],
    ["{path}: a name here has characters sync can't carry", "{path} : un nom ici contient des caractères que la synchronisation ne prend pas en charge", "{path}: un nombre aquí tiene caracteres que la sincronización no admite"],
    ["{path}: its path can't be carried", "{path} : son chemin ne peut pas être synchronisé", "{path}: su ruta no se puede sincronizar"],
    ["{path}: Noura can't read it", "{path} : Noura ne peut pas le lire", "{path}: Noura no puede leerlo"],
    ["{path}: it isn't downloaded from the cloud yet", "{path} : il n'est pas encore téléchargé depuis le nuage", "{path}: aún no se ha descargado de la nube"],
    ["{path}: another file has the same ID", "{path} : un autre fichier a le même identifiant", "{path}: otro archivo tiene el mismo ID"],
    ["{path}: it's above the limit of 2 GiB for one file", "{path} : il dépasse la limite de 2 Gio par fichier", "{path}: supera el límite de 2 GiB por archivo"],
    ["{path}: it's larger than this workspace's plan allows for one file", "{path} : il dépasse la taille par fichier permise par le forfait de cet espace de travail", "{path}: supera el tamaño por archivo que permite el plan de este espacio de trabajo"],
    ["{path}: it waits until you confirm who may see this folder", "{path} : il attend que vous confirmiez qui peut voir ce dossier", "{path}: espera a que confirmes quién puede ver esta carpeta"],
    ["{path}: it moved into or out of a restricted folder", "{path} : il est entré dans un dossier restreint ou en est sorti", "{path}: entró en una carpeta restringida o salió de ella"],
    ["{path}: your role can't edit here, so your change stays on this computer", "{path} : votre rôle ne permet pas de modifier ici : votre modification reste sur cet ordinateur", "{path}: tu rol no permite editar aquí, así que tu cambio se queda en este equipo"],
    ["{path}: it waits until Noura finishes bringing in changes", "{path} : il attend que Noura finisse d'intégrer des modifications", "{path}: espera a que Noura termine de incorporar cambios"],
    // More
    ["You", "Vous", "Tú"],
    ["1 device", "1 appareil", "1 dispositivo"],
    ["{0} devices", "{0} appareils", "{0} dispositivos"],
    ["You, owner, {1!}", "Vous, propriétaire, {1!}", "Tú, propietario, {1!}"],
    ["You, admin, {1!}", "Vous, administrateur, {1!}", "Tú, administrador, {1!}"],
    ["You, editor, {1!}", "Vous, éditeur, {1!}", "Tú, editor, {1!}"],
    ["You, viewer, {1!}", "Vous, lecteur, {1!}", "Tú, lector, {1!}"],
    ["Account {0}, owner, {1!}", "Compte {0}, propriétaire, {1!}", "Cuenta {0}, propietario, {1!}"],
    ["Account {0}, admin, {1!}", "Compte {0}, administrateur, {1!}", "Cuenta {0}, administrador, {1!}"],
    ["Account {0}, editor, {1!}", "Compte {0}, éditeur, {1!}", "Cuenta {0}, editor, {1!}"],
    ["Account {0}, viewer, {1!}", "Compte {0}, lecteur, {1!}", "Cuenta {0}, lector, {1!}"],
    ["{0}, owner, {1!}", "{0}, propriétaire, {1!}", "{0}, propietario, {1!}"],
    ["{0}, admin, {1!}", "{0}, administrateur, {1!}", "{0}, administrador, {1!}"],
    ["{0}, editor, {1!}", "{0}, éditeur, {1!}", "{0}, editor, {1!}"],
    ["{0}, viewer, {1!}", "{0}, lecteur, {1!}", "{0}, lector, {1!}"],
    ["You, can read", "Vous, lecture", "Tú, puede leer"],
    ["You, can edit", "Vous, modification", "Tú, puede editar"],
    ["You, manages", "Vous, gestion", "Tú, administra"],
    ["Account {0}, can read", "Compte {0}, lecture", "Cuenta {0}, puede leer"],
    ["Account {0}, can edit", "Compte {0}, modification", "Cuenta {0}, puede editar"],
    ["Account {0}, manages", "Compte {0}, gestion", "Cuenta {0}, administra"],
    ["{0}, can read", "{0}, lecture", "{0}, puede leer"],
    ["{0}, can edit", "{0}, modification", "{0}, puede editar"],
    ["{0}, manages", "{0}, gestion", "{0}, administra"],
    ["manages", "gestion", "administra"],
    ["{0!} invitation, {1!}, expires {2}", "Invitation de {0!}, {1!}, expire le {2}", "Invitación de {0!}, {1!}, caduca el {2}"],
    ["{0!} invitation, accepted", "Invitation de {0!}, acceptée", "Invitación de {0!}, aceptada"],
    ["The workspace folder", "Le dossier de l'espace de travail", "La carpeta del espacio de trabajo"],
    ["Noura stopped before this answer finished.", "Noura a cessé de fonctionner avant la fin de cette réponse.", "Noura se detuvo antes de terminar esta respuesta."],
    ["Development builds don't update themselves.", "Les versions de développement ne se mettent pas à jour automatiquement.", "Las versiones de desarrollo no se actualizan solas."],
    ["This copy doesn't update itself. Get updates from noura.app.", "Cette copie ne se met pas à jour automatiquement. Obtenez les mises à jour sur noura.app.", "Esta copia no se actualiza sola. Obtén las actualizaciones en noura.app."],
    ["This copy can't check for updates. Download new versions from noura.app.", "Cette copie ne peut pas vérifier les mises à jour. Téléchargez les nouvelles versions sur noura.app.", "Esta copia no puede buscar actualizaciones. Descarga las versiones nuevas en noura.app."],
    ["Noura updates with your system.", "Noura se met à jour avec votre système.", "Noura se actualiza con tu sistema."],
    ["The Microsoft Store updates this copy.", "Le Microsoft Store met cette copie à jour.", "Microsoft Store actualiza esta copia."],
    ["This build doesn't update itself.", "Cette version ne se met pas à jour automatiquement.", "Esta versión no se actualiza sola."],
    ["You opened Noura from a temporary folder that goes away when Noura quits, so an AI tool couldn't start it later. Open Noura from its AppImage, then open Settings again.", "Vous avez ouvert Noura depuis un dossier temporaire qui disparaît quand Noura se ferme : un outil d'IA ne pourrait pas le lancer plus tard. Ouvrez Noura depuis son AppImage, puis rouvrez les Réglages.", "Abriste Noura desde una carpeta temporal que desaparece cuando Noura se cierra, así que una herramienta de IA no podría iniciarlo después. Abre Noura desde su AppImage y vuelve a abrir Ajustes."],
    ["macOS runs this copy of Noura from a temporary folder that changes each time you open it, so an AI tool couldn't start it later. Move Noura to your Applications folder, open it from there, then open Settings again.", "macOS exécute cette copie de Noura depuis un dossier temporaire qui change à chaque ouverture : un outil d'IA ne pourrait pas la lancer plus tard. Déplacez Noura dans votre dossier Applications, ouvrez-la à partir de là, puis rouvrez les Réglages.", "macOS ejecuta esta copia de Noura desde una carpeta temporal que cambia cada vez que la abres, así que una herramienta de IA no podría iniciarla después. Mueve Noura a tu carpeta Aplicaciones, ábrela desde ahí y vuelve a abrir Ajustes."],
    ["Recovery kit", "Trousse de récupération", "Kit de recuperación"],
    ["Revoked recovery kit", "Trousse de récupération révoquée", "Kit de recuperación revocado"],
    ["Noura couldn't open this app data folder's profile.", "Noura n'a pas pu ouvrir le profil de ce dossier de données.", "Noura no pudo abrir el perfil de esta carpeta de datos."],
    ["Pay on {0}", "Payer sur {0}", "Pagar en {0}"],
    ["Sign in to {0}", "Se connecter à {0}", "Iniciar sesión en {0}"],
    ["Pay", "Payer", "Pagar"],
    ["Sign in", "Se connecter", "Iniciar sesión"],
    ["Read a page", "Lire une page", "Leer una página"],
    ["Continued on {name}.", "Poursuivie sur {name!}.", "Continuó en {name!}."],
    ["The AI run stopped", "L'exécution de l'IA s'est arrêtée", "La ejecución de la IA se detuvo"],
    ["This Orb waits for review", "Cet Orb attend une révision", "Este Orb espera una revisión"],
    ["Two devices ran this at once", "Deux appareils ont exécuté ceci en même temps", "Dos dispositivos ejecutaron esto a la vez"],
    ["Noura stopped before the AI run finished", "Noura a cessé de fonctionner avant la fin de l'exécution de l'IA", "Noura se detuvo antes de que terminara la ejecución de la IA"],
    ["After reading {0}, last edited by another member.", "Après la lecture de {0}, modifié en dernier par un autre membre.", "Después de leer {0}, editado por última vez por otro miembro."],
    ["You turned off a plugin this answer used.", "Vous avez désactivé une extension utilisée par cette réponse.", "Desactivaste un complemento que usó esta respuesta."],
    ["The answer failed.", "La réponse a échoué.", "La respuesta falló."],
    ["Not finished.", "Non terminée.", "Sin terminar."],
    ["You denied this call, so it didn't run.", "Vous avez refusé cet appel, il ne s'est donc pas exécuté.", "Rechazaste esta llamada, así que no se ejecutó."],
    ["This call failed.", "Cet appel a échoué.", "Esta llamada falló."],
    ["Noura stopped before this call finished and won't rerun it.", "Noura a cessé de fonctionner avant la fin de cet appel et ne le relancera pas.", "Noura se detuvo antes de que terminara esta llamada y no la repetirá."],
    ["Noura's settings can't be written", "Impossible d'écrire les réglages de Noura", "No se pueden escribir los ajustes de Noura"],
    ["Open a workspace first.", "Ouvrez d'abord un espace de travail.", "Abre primero un espacio de trabajo."],
    ["The chat changed elsewhere. Showing the latest version.", "Le chat a été modifié ailleurs. Voici la dernière version.", "El chat cambió en otro lugar. Se muestra la última versión."],
    ["No workspace is open", "Aucun espace de travail n'est ouvert", "No hay ningún espacio de trabajo abierto"],
    ["The AI run ended before its request left", "L'exécution de l'IA s'est terminée avant l'envoi de sa demande", "La ejecución de la IA terminó antes de enviar su solicitud"],
    ["The AI provider stream ended without a terminal response", "Le fournisseur d'IA a interrompu sa réponse avant la fin", "El proveedor de IA interrumpió su respuesta antes de terminar"],
    ["Noura couldn't do that.", "Noura n'a pas pu faire cela.", "Noura no pudo hacer eso."],
    ["That shortcut isn't on.", "Ce raccourci n'est pas activé.", "Ese atajo no está activado."],
    ["Noura uses these keys for {0!}.", "Noura utilise ces touches pour {0!}.", "Noura usa estas teclas para {0!}."],
    ["Your desktop", "Votre bureau", "Tu escritorio"],
    ["Your device", "Votre appareil", "Tu dispositivo"],
    ["Use modifiers such as ⌃ Control or ⌥ Option, then one key, as in ⌥Space.", "Utilisez des touches comme ⌃ Contrôle ou ⌥ Option, puis une autre touche, comme ⌥Espace.", "Usa teclas como ⌃ Control u ⌥ Opción y luego otra tecla, como ⌥Espacio."],
    ["Use modifiers such as Ctrl or Alt, then one key, as in Alt+Space.", "Utilisez des touches comme Ctrl ou Alt, puis une autre touche, comme Alt+Espace.", "Usa teclas como Ctrl o Alt y luego otra tecla, como Alt+Espacio."],
    ["The ID {0} belongs to another command.", "L'identifiant {0} appartient à une autre commande.", "El ID {0} pertenece a otro comando."],
    ["One of the shortcuts of {0} belongs to another command.", "Un des raccourcis de {0} appartient à une autre commande.", "Uno de los atajos de {0} pertenece a otro comando."],
    ["Names can't contain \\ / : * ? \" < > or |.", "Les noms ne peuvent pas contenir \\ / : * ? \" < > ou |.", "Los nombres no pueden contener \\ / : * ? \" < > ni |."],
    ["Names can't start with a dot.", "Les noms ne peuvent pas commencer par un point.", "Los nombres no pueden empezar con un punto."],
    ["Names can't start or end with a space.", "Les noms ne peuvent ni commencer ni finir par une espace.", "Los nombres no pueden empezar ni terminar con un espacio."],
    ["The object isn't in a folder of its own.", "L'objet n'est pas dans son propre dossier.", "El objeto no está en su propia carpeta."],
    ["The folder holds another folder.", "Le dossier contient un autre dossier.", "La carpeta contiene otra carpeta."],
    ["The folder holds a note the plugin can't move.", "Le dossier contient une note que l'extension ne peut pas déplacer.", "La carpeta contiene una nota que el complemento no puede mover."],
    ["The folder holds a file this plugin can't change.", "Le dossier contient un fichier que cette extension ne peut pas modifier.", "La carpeta contiene un archivo que este complemento no puede cambiar."],
    ["The object's file doesn't hold its properties anymore.", "Le fichier de l'objet ne contient plus ses propriétés.", "El archivo del objeto ya no contiene sus propiedades."],
    ["Noura couldn't finish the object call.", "Noura n'a pas pu terminer l'opération.", "Noura no pudo completar la operación."],
    ["Noura couldn't read the workspace.", "Noura n'a pas pu lire l'espace de travail.", "Noura no pudo leer el espacio de trabajo."],
    ["The virtual list {list} can't show {elsewhere}.", "La liste virtuelle {list} ne peut pas s'afficher ici ({elsewhere}).", "La lista virtual {list} no se puede mostrar aquí ({elsewhere})."],
    ["A graph can't show {elsewhere}.", "Un graphe ne peut pas s'afficher ici ({elsewhere}).", "Un grafo no se puede mostrar aquí ({elsewhere})."],
    ["The page has no virtual list {node}.", "La page n'a pas de liste virtuelle {node}.", "La página no tiene la lista virtual {node}."],
    ["Noura has no permission to read {path}.", "Noura n'a pas l'autorisation de lire {path}.", "Noura no tiene permiso para leer {path}."],
    ["Noura closed before the tool ran.", "L'outil n'a pas démarré avant la fermeture de Noura.", "Noura se cerró antes de ejecutar la herramienta."],
    ["Run leases can't start.", "Impossible de réserver l'exécution pour cet appareil.", "No se puede reservar la ejecución para este dispositivo."],
    ["Run blobs can't start.", "Impossible de préparer les fichiers de l'exécution.", "No se pueden preparar los archivos de la ejecución."],
    ["Noura can't read a run blob.", "Noura ne peut pas lire un fichier de l'exécution.", "Noura no puede leer un archivo de la ejecución."],
    ["Only the workspace's owner or an admin can rename it.", "Seul le propriétaire ou un administrateur peut renommer l'espace de travail.", "Solo el propietario o un administrador puede cambiar el nombre del espacio de trabajo."],
    ["The .noura folder in {path} is a link", "Le dossier .noura dans {path} est un lien", "La carpeta .noura en {path} es un enlace"],
    ["The settings file .noura/workspace.yaml in {path} is a link", "Le fichier de réglages .noura/workspace.yaml dans {path} est un lien", "El archivo de ajustes .noura/workspace.yaml en {path} es un enlace"],
    ["Go to Calendar", "Aller au Calendrier", "Ir a Calendario"],
    ["Go to Chat", "Aller au Chat", "Ir a Chat"],
    ["Go to Graph", "Aller au Graphe", "Ir a Grafo"],
    ["Go to Files", "Aller aux Fichiers", "Ir a Archivos"],
    ["Go to Tasks", "Aller aux Tâches", "Ir a Tareas"],
    ["Go to Projects", "Aller aux Projets", "Ir a Proyectos"],
    ["Go to Orbs", "Aller aux Orbs", "Ir a Orbs"],
    ["Go to Transcription", "Aller à la Transcription", "Ir a Transcripción"],
    ["Go to Dictation", "Aller à la Dictée", "Ir a Dictado"],
    ["Go to {0!}", "Aller à {0!}", "Ir a {0!}"],
    ["Open a page", "Ouvrir une page", "Abrir una página"],
    ["File tree", "Arborescence", "Árbol de archivos"],
    ["The image has no pixels.", "L'image n'a aucun pixel.", "La imagen no tiene píxeles."],
    ["Noura couldn't scale the image.", "Noura n'a pas pu redimensionner l'image.", "Noura no pudo cambiar el tamaño de la imagen."],
    ["Noura doesn't draw compressed SVG", "Noura n'affiche pas les SVG compressés", "Noura no muestra SVG comprimidos"],
    ["Other AI apps", "Autres apps IA", "Otras apps de IA"],
    ["Best all-around choice for English dictation", "Le meilleur choix général pour la dictée en anglais", "La mejor opción general para dictar en inglés"],
    ["Fast and accurate transcription in many European languages", "Transcription rapide et précise dans de nombreuses langues européennes", "Transcripción rápida y precisa en muchos idiomas europeos"],
    ["Tiny, fast, and runs well on any hardware", "Très petit et rapide, fonctionne bien sur tout appareil", "Muy pequeño y rápido, funciona bien en cualquier equipo"],
    ["Consistently strong in many languages, best for Greek and Polish", "Solide dans de nombreuses langues, le meilleur pour le grec et le polonais", "Sólido en muchos idiomas, el mejor para griego y polaco"],
    ["Broadest language support, but may run a bit slow", "Prend en charge le plus de langues, mais peut être un peu lent", "Admite la mayor cantidad de idiomas, pero puede ser algo lento"],
    ["Multilingual, very accurate in Italian and Spanish. Best on Apple Silicon or discrete GPUs", "Multilingue, très précis en italien et en espagnol. Idéal avec Apple Silicon ou un GPU dédié", "Multilingüe, muy preciso en italiano y español. Ideal con Apple Silicon o una GPU dedicada"],
    ["Best accuracy across 25 European languages", "La meilleure précision dans 25 langues européennes", "La mejor precisión en 25 idiomas europeos"],
    ["Fast and accurate, great overall multilingual pick", "Rapide et précis, un excellent choix multilingue", "Rápido y preciso, una gran opción multilingüe"],
    ["Excellent English only model, runs on any hardware", "Excellent modèle pour l'anglais seulement, fonctionne sur tout appareil", "Excelente modelo solo para inglés, funciona en cualquier equipo"],
    ["Best for Chinese, Cantonese, and Asian languages with English", "Le meilleur pour le chinois, le cantonais et les langues asiatiques mêlées d'anglais", "El mejor para chino, cantonés e idiomas asiáticos con inglés"],
    ["Best for Japanese, good at Thai, Indonesian, Malay", "Le meilleur pour le japonais, bon en thaï, en indonésien et en malais", "El mejor para japonés, bueno en tailandés, indonesio y malayo"],
    ["Most accurate small model for European languages", "Le petit modèle le plus précis pour les langues européennes", "El modelo pequeño más preciso para idiomas europeos"],
    ["Very accurate English. Slow without a GPU.", "Très précis en anglais. Lent sans GPU.", "Muy preciso en inglés. Lento sin GPU."],
    ["Best for Arabic and Arabic/English speakers", "Le meilleur pour l'arabe et pour qui mêle l'arabe et l'anglais", "El mejor para árabe y para quienes mezclan árabe e inglés"],
    ["Good for Mandarin, English, Japanese", "Bon en mandarin, en anglais et en japonais", "Bueno en mandarín, inglés y japonés"],
    ["Russian only.", "Russe seulement.", "Solo ruso."],
    ["Best for Russian dictation. English may be unreliable.", "Le meilleur pour la dictée en russe. L'anglais peut manquer de fiabilité.", "El mejor para dictar en ruso. El inglés puede ser poco fiable."],
    ["Extremely fast English transcription, best on GPU", "Transcription très rapide de l'anglais, idéale avec un GPU", "Transcripción muy rápida del inglés, ideal con GPU"],
    ["Accurate with translation support. Best with GPU", "Précis, avec traduction. Idéal avec un GPU", "Preciso, con traducción. Ideal con GPU"],
    ["For clinicians dictating notes. Poor on general speech", "Pour les notes cliniques dictées. Peu précis pour le langage courant", "Para dictar notas clínicas. Poco preciso con el habla general"],
    ["Tiny English model, virtually instant even on CPU", "Très petit modèle pour l'anglais, presque instantané même sans GPU", "Modelo muy pequeño para inglés, casi instantáneo incluso sin GPU"],
    ["For overlapping speakers in meetings, not for solo dictation", "Pour les réunions où plusieurs personnes parlent en même temps, pas pour dicter en solo", "Para reuniones donde varias personas hablan a la vez, no para dictar a solas"],
    ["Top accuracy across languages. Best on Apple Silicon or a GPU", "Précision maximale dans toutes les langues. Idéal avec Apple Silicon ou un GPU", "Máxima precisión en todos los idiomas. Ideal con Apple Silicon o una GPU"],
    ["Instant Mandarin, Japanese, Korean on any machine. Weak Cantonese", "Mandarin, japonais et coréen instantanés sur tout appareil. Faible en cantonais", "Mandarín, japonés y coreano al instante en cualquier equipo. Flojo en cantonés"],
    ["Accurate with translation support. Best on Apple Silicon or a GPU.", "Précis, avec traduction. Idéal avec Apple Silicon ou un GPU.", "Preciso, con traducción. Ideal con Apple Silicon o una GPU."],
    ["Wide language support in a relatively small model.", "De nombreuses langues dans un modèle relativement petit.", "Muchos idiomas en un modelo relativamente pequeño."],
    ["Accurate in many languages. Slow without a GPU", "Précis dans de nombreuses langues. Lent sans GPU", "Preciso en muchos idiomas. Lento sin GPU"],
    ["Taiwan Mandarin with English mixed in. Traditional script, no punctuation", "Mandarin de Taïwan mêlé d'anglais. Écriture traditionnelle, sans ponctuation", "Mandarín de Taiwán mezclado con inglés. Escritura tradicional, sin puntuación"],
    ["Most languages at usable accuracy. Best on Apple Silicon or a GPU.", "Le plus de langues avec une précision correcte. Idéal avec Apple Silicon ou un GPU.", "La mayoría de los idiomas con precisión aceptable. Ideal con Apple Silicon o una GPU."],
    ["Shared spoken-language detector for multilingual transcription models", "Détecteur de langue parlée, partagé par les modèles de transcription multilingues", "Detector de idioma hablado, compartido por los modelos de transcripción multilingües"],
];

/// The names of actions.
#[rustfmt::skip]
const ACTION_ROWS: &[[&str; 3]] = &[
    // approvals.rs
    ["Install {name}?", "Installer {name} ?", "¿Instalar {name}?"],
    ["Update {name}?", "Mettre à jour {name} ?", "¿Actualizar {name}?"],
    // ai/copy.rs
    ["Use Noura's tools", "Utiliser les outils de Noura", "Usar las herramientas de Noura"],
    ["Use {plugin}", "Utiliser {plugin}", "Usar {plugin}"],
    ["Use {plugin}: {name}", "Utiliser {plugin} : {name}", "Usar {plugin}: {name}"],
    ["Read the whole workspace", "Lire tout l'espace de travail", "Leer todo el espacio de trabajo"],
    ["Read {0}", "Lire {0}", "Leer {0}"],
    ["Change files in the whole workspace", "Modifier les fichiers de tout l'espace de travail", "Cambiar archivos en todo el espacio de trabajo"],
    ["Change files in {0}", "Modifier les fichiers dans {0}", "Cambiar archivos en {0}"],
    ["Reach {host}", "Joindre {host}", "Conectarse con {host}"],
    ["Run code", "Exécuter du code", "Ejecutar código"],
    ["Use a browser", "Utiliser un navigateur", "Usar un navegador"],
    ["Stop asking before changes", "Ne plus demander avant de modifier", "Dejar de preguntar antes de cambiar"],
    // ai/browser.rs
    ["Click {0} on {site}", "Cliquer sur {0} sur {site}", "Hacer clic en {0} en {site}"],
    ["Type in {0} on {site}", "Saisir dans {0} sur {site}", "Escribir en {0} en {site}"],
    ["Pick \"{0}\" in {1} on {site}", "Choisir « {0} » dans {1} sur {site}", "Elegir «{0}» en {1} en {site}"],
    ["Press {0} on {site}", "Appuyer sur {0} sur {site}", "Pulsar {0} en {site}"],
    ["Upload {0} to {site}", "Envoyer {0} vers {site}", "Subir {0} a {site}"],
    // ai/location.rs
    ["Stops `{command}`.", "Arrête `{command}`.", "Detiene `{command}`."],
    ["Signs out of {host}.", "Se déconnecte de {host}.", "Cierra sesión en {host}."],
    // ai/run/gates.rs
    ["Change {path}", "Modifier {path}", "Cambiar {path}"],
    ["Run a command", "Exécuter une commande", "Ejecutar un comando"],
    ["Run {command}", "Exécuter {command}", "Ejecutar {command}"],
    // approvals.rs
    ["Delete {path}", "Supprimer {path}", "Eliminar {path}"],
    ["Open {0}", "Ouvrir {0}", "Abrir {0}"],
    ["Search the web for \"{query}\"", "Chercher « {query} » sur le web", "Buscar «{query}» en la web"],
    ["Add to its memory", "Ajouter à sa mémoire", "Agregar a su memoria"],
    ["Add a routine: {routine}", "Ajouter une routine : {routine}", "Añadir una rutina: {routine}"],
    ["Add a routine: {title} \u{b7} {words}", "Ajouter une routine : {title} \u{b7} {words}", "Añadir una rutina: {title} \u{b7} {words}"],
    // inbox.rs
    ["Show {path} in {manager}", "Afficher {path} dans {manager!}", "Mostrar {path} en {manager!}"],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_and_what_it_fills_in_translate() {
        assert_eq!(
            Lang::Fr.message("Ana Lima (09090909), owner, 2 devices"),
            "Ana Lima (09090909), propriétaire, 2 appareils"
        );
        assert_eq!(Lang::Fr.message("Restored"), "Restauré");
        assert_eq!(
            Lang::Es.message("Couldn't duplicate “Plan”"),
            "No se pudo duplicar «Plan»"
        );
        assert_eq!(
            Lang::Fr.message("Something named “Plan” is already in this folder."),
            "Un élément nommé « Plan » existe déjà dans ce dossier."
        );
        assert_eq!(
            Lang::Fr.message("Something named “Plan” is already in “Docs”."),
            "Un élément nommé « Plan » existe déjà dans « Docs »."
        );
    }

    #[test]
    fn other_text_and_english_stay_as_they_are() {
        assert_eq!(Lang::En.message("Restored"), "Restored");
        assert_eq!(
            Lang::Fr.message("Read the plan again."),
            "Read the plan again."
        );
        assert_eq!(Lang::Fr.message(""), "");
        assert_eq!(Lang::Fr.action("Read Plan"), "Lire Plan");
    }

    #[test]
    fn scan_incomplete_and_user_names_translate_safely() {
        let scan_msg =
            "Some files couldn't be checked. They stay as they were until the next check.";
        assert_eq!(
            Lang::Fr.message(scan_msg),
            "Certains fichiers n'ont pas pu être vérifiés. Ils restent tels quels jusqu'à la prochaine vérification."
        );
        assert_eq!(
            Lang::Es.message(scan_msg),
            "Algunos archivos no se pudieron comprobar. Quedan tal como estaban hasta la próxima comprobación."
        );

        // User-named files, folders, and members matching UI labels stay verbatim.
        assert_eq!(
            Lang::Fr.message("Editor: a link to another place"),
            "Editor : un lien vers un autre endroit"
        );
        assert_eq!(
            Lang::Es.message("Editor: a link to another place"),
            "Editor: un enlace a otro lugar"
        );
        assert_eq!(
            Lang::Fr.message("The workspace folder: a link to another place"),
            "Le dossier de l'espace de travail : un lien vers un autre endroit"
        );
        assert_eq!(
            Lang::Fr.message("Editor, owner, 2 devices"),
            "Editor, propriétaire, 2 appareils"
        );
        assert_eq!(
            Lang::Fr.message("You, owner, 2 devices"),
            "Vous, propriétaire, 2 appareils"
        );
        assert_eq!(
            Lang::Fr.message("Account 09090909, can read"),
            "Compte 09090909, lecture"
        );
        assert_eq!(Lang::Fr.message("Editor, can read"), "Editor, lecture");
    }

    #[test]
    fn a_row_uses_the_same_holes_in_each_language() {
        let holes = |text: &'static str| -> HashSet<&'static str> {
            pieces(text)
                .into_iter()
                .filter_map(|piece| match piece {
                    Piece::Hole { name, .. } => Some(name),
                    Piece::Text(_) => None,
                })
                .collect()
        };
        for [english, french, spanish] in MESSAGE_ROWS.iter().chain(ACTION_ROWS) {
            assert_eq!(holes(english), holes(french), "{english}");
            assert_eq!(holes(english), holes(spanish), "{english}");
        }
    }
}
