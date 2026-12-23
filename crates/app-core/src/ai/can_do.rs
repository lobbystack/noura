//! What a plugin the AI built can do, for the line under the step that
//! added or updated it. The step's result in the chat holds facts, and the
//! words are Noura's own, so the line reads in the language of the page and
//! holds no text of the plugin beside the hosts it named.

use plugin_host::Capability;
use serde::{Deserialize, Serialize};

use super::copy::one_line;
use crate::{format_in, i18n::Lang, plugins::SHIPPED_PLUGINS};

/// The field of `install_plugin`'s result that holds it.
pub(super) const FIELD: &str = "can_do";

/// The most hosts or plugins the line names before it counts the rest.
const MOST_NAMED: usize = 8;

/// Where the plugin reaches past its own pages, settings and objects. An
/// update holds only what it added.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct CanDo {
    #[serde(skip_serializing_if = "is_false")]
    reads: bool,
    /// It could copy text from private folders to where others read it.
    #[serde(skip_serializing_if = "is_false")]
    shares: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hosts: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    ai: bool,
    #[serde(skip_serializing_if = "is_false")]
    records: bool,
    #[serde(skip_serializing_if = "is_false")]
    pastes: bool,
    /// The plugins whose commands it runs, by ID.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    uses: Vec<String>,
    /// How many files of a type it takes over are there already.
    #[serde(skip_serializing_if = "is_zero")]
    files: usize,
}

fn is_false(value: &bool) -> bool {
    !value
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

impl CanDo {
    /// What `added` lets the plugin do, with `files` that it takes over,
    /// and whether it `shares` text from private folders.
    pub(super) fn of(added: &[Capability], files: usize, shares: bool) -> Self {
        let mut can = Self {
            files,
            shares,
            ..Self::default()
        };
        for capability in added {
            match capability {
                Capability::WorkspaceRead => can.reads = true,
                Capability::Network { hosts } => can.hosts.extend(hosts.iter().cloned()),
                Capability::Ai => can.ai = true,
                Capability::Speech => can.records = true,
                Capability::Paste => can.pastes = true,
                Capability::Commands { targets } => {
                    for target in targets {
                        let plugin = target.split('/').next().unwrap_or(target);
                        if !can.uses.iter().any(|known| known == plugin) {
                            can.uses.push(plugin.to_owned());
                        }
                    }
                }
                _ => {}
            }
        }
        can
    }

    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The line, or none for a plugin that keeps to itself. For an update,
    /// it says that this is new.
    pub(super) fn line(&self, updated: bool, lang: Lang) -> Option<String> {
        let mut said: Vec<String> = Vec::new();
        let mut say = |en, fr, es| said.push(lang.pick(en, fr, es).to_owned());
        if self.reads {
            say("Reads your notes.", "Lit vos notes.", "Lee tus notas.");
        }
        if self.shares {
            say(
                "Could copy text from private folders into files others can read.",
                "Pourrait copier du texte de dossiers privés dans des fichiers que d'autres \
                 peuvent lire.",
                "Podría copiar texto de carpetas privadas a archivos que otros pueden leer.",
            );
        }
        if !self.hosts.is_empty() {
            let hosts = named(self.hosts.iter().map(|host| one_line(host)).collect(), lang);
            said.push(format_in!(
                lang,
                "Connects to {hosts}.",
                "Se connecte à {hosts}.",
                "Se conecta a {hosts}."
            ));
        }
        let mut say = |en, fr, es| said.push(lang.pick(en, fr, es).to_owned());
        if self.ai {
            say(
                "Sends content to your AI providers and runs your Orbs.",
                "Envoie du contenu à vos fournisseurs d'IA et lance vos Orbs.",
                "Envía contenido a tus proveedores de IA y ejecuta tus Orbs.",
            );
        }
        if self.records {
            say(
                "Records your microphone and computer audio.",
                "Enregistre votre micro et le son de l'ordinateur.",
                "Graba tu micrófono y el audio del equipo.",
            );
        }
        if self.pastes {
            say(
                "Pastes into other apps.",
                "Colle du texte dans d'autres applications.",
                "Pega texto en otras aplicaciones.",
            );
        }
        if !self.uses.is_empty() {
            let plugins = named(
                self.uses.iter().map(|id| plugin_name(id, lang)).collect(),
                lang,
            );
            said.push(format_in!(
                lang,
                "Uses {plugins}.",
                "Utilise {plugins}.",
                "Usa {plugins}."
            ));
        }
        match self.files {
            0 => {}
            1 => said.push(
                lang.pick(
                    "Can change 1 file you already have.",
                    "Peut modifier 1 fichier que vous avez déjà.",
                    "Puede cambiar 1 archivo que ya tienes.",
                )
                .to_owned(),
            ),
            files => said.push(format_in!(
                lang,
                "Can change {files} files you already have.",
                "Peut modifier {files} fichiers que vous avez déjà.",
                "Puede cambiar {files} archivos que ya tienes."
            )),
        }
        let line = said.join(" ");
        if line.is_empty() {
            return None;
        }
        if !updated {
            return Some(line);
        }
        let mut letters = line.chars();
        let first = letters.next()?.to_lowercase();
        let line: String = first.chain(letters).collect();
        Some(format_in!(
            lang,
            "New: {line}",
            "Nouveau : {line}",
            "Nuevo: {line}"
        ))
    }
}

fn plugin_name(id: &str, lang: Lang) -> String {
    SHIPPED_PLUGINS
        .iter()
        .find(|(shipped, _)| *shipped == id)
        .map_or_else(|| one_line(id), |(_, name)| lang.message(name).into_owned())
}

/// `names` in a sentence: `a`, `a and b`, or `a, b and 3 more`.
fn named(mut names: Vec<String>, lang: Lang) -> String {
    if names.len() > MOST_NAMED {
        let more = names.len() - (MOST_NAMED - 1);
        names.truncate(MOST_NAMED - 1);
        names.push(format_in!(
            lang,
            "{more} more",
            "{more} autres",
            "{more} más"
        ));
    }
    match names.as_slice() {
        [first @ .., last] if !first.is_empty() => {
            let and = lang.pick("and", "et", "y");
            format!("{} {and} {last}", first.join(", "))
        }
        _ => names.concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(hosts: &[&str]) -> Capability {
        Capability::Network {
            hosts: hosts.iter().map(|host| (*host).to_owned()).collect(),
        }
    }

    #[test]
    fn it_reads_in_each_language() {
        let sun = CanDo::of(
            &[
                Capability::WorkspaceRead,
                Capability::Views,
                network(&["api.sunrise-sunset.org"]),
            ],
            0,
            false,
        );
        for (lang, added, updated) in [
            (
                Lang::En,
                "Reads your notes. Connects to api.sunrise-sunset.org.",
                "New: reads your notes. Connects to api.sunrise-sunset.org.",
            ),
            (
                Lang::Fr,
                "Lit vos notes. Se connecte à api.sunrise-sunset.org.",
                "Nouveau : lit vos notes. Se connecte à api.sunrise-sunset.org.",
            ),
            (
                Lang::Es,
                "Lee tus notas. Se conecta a api.sunrise-sunset.org.",
                "Nuevo: lee tus notas. Se conecta a api.sunrise-sunset.org.",
            ),
        ] {
            assert_eq!(sun.line(false, lang).as_deref(), Some(added));
            assert_eq!(sun.line(true, lang).as_deref(), Some(updated));
        }
    }

    #[test]
    fn everything_it_can_do_gets_a_sentence() {
        let all = CanDo::of(
            &[
                Capability::Ai,
                Capability::Speech,
                Capability::Paste,
                Capability::Commands {
                    targets: vec![
                        "tasks/create".to_owned(),
                        "tasks/list".to_owned(),
                        "beds".to_owned(),
                    ],
                },
            ],
            2,
            true,
        );
        assert_eq!(
            all.line(false, Lang::En).as_deref(),
            Some(
                "Could copy text from private folders into files others can read. Sends content \
                 to your AI providers and runs your Orbs. Records your microphone and computer \
                 audio. Pastes into other apps. Uses Tasks and beds. Can change 2 files you \
                 already have."
            )
        );
        assert!(
            all.line(false, Lang::Fr)
                .unwrap()
                .contains("Utilise Tâches et beds.")
        );
        let read: CanDo = serde_json::from_value(serde_json::to_value(&all).unwrap()).unwrap();
        assert_eq!(read, all);
    }

    #[test]
    fn a_plugin_that_keeps_to_itself_gets_no_line() {
        let plain = CanDo::of(&[Capability::Views, Capability::ObjectTypes], 0, false);
        assert!(plain.is_empty());
        assert_eq!(plain.line(false, Lang::En), None);
        assert_eq!(plain.line(true, Lang::Fr), None);
    }

    #[test]
    fn a_long_list_of_hosts_is_counted() {
        let hosts: Vec<String> = (0..12).map(|number| format!("h{number}.example")).collect();
        let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
        let line = CanDo::of(&[network(&hosts)], 0, false)
            .line(false, Lang::En)
            .unwrap();
        assert!(line.ends_with("h6.example and 5 more."), "{line}");
    }
}
