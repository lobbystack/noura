//! What a failed answer says: one sentence for the code Noura recorded,
//! naming the provider and what to do next. The provider's own words
//! never reach the plugin, only the code.

use plugin_sdk::{
    ai,
    locale::{self, Lang},
};

/// Where you review and limit what Noura uses of your ChatGPT plan.
pub(crate) const MANAGE_USAGE: &str = "https://chatgpt.com/settings/usage";

/// The code of a failure to reach a provider on this computer.
const NOT_RUNNING: &str = "provider_not_running";

/// The provider's name, when there is one to put in a sentence. An empty or
/// missing name reads as the provider.
fn given(provider: Option<&str>) -> Option<&str> {
    provider.filter(|name| !name.trim().is_empty())
}

/// The sentence's subject when this is what the provider did.
fn start(named: Option<&str>, lang: Lang) -> &str {
    named.unwrap_or_else(|| lang.pick("The provider", "Le fournisseur", "El proveedor"))
}

/// What goes after a preposition such as "to" or "of".
fn within(named: Option<&str>, lang: Lang) -> &str {
    named.unwrap_or_else(|| lang.pick("the provider", "le fournisseur", "el proveedor"))
}

/// "Your provider account", "Votre compte chez le fournisseur" or "Tu
/// cuenta del proveedor", with the provider's name when it has one.
fn account(named: Option<&str>, lang: Lang) -> String {
    match (named, lang) {
        (Some(name), Lang::En) => format!("Your {name} account"),
        (None, Lang::En) => "Your provider account".to_owned(),
        (Some(name), Lang::Fr) => format!("Votre compte {name}"),
        (None, Lang::Fr) => "Votre compte chez le fournisseur".to_owned(),
        (Some(name), Lang::Es) => format!("Tu cuenta de {name}"),
        (None, Lang::Es) => "Tu cuenta del proveedor".to_owned(),
    }
}

/// The sentence for an answer that failed with `code`, from the provider
/// named `provider`.
pub(crate) fn line(code: Option<&str>, provider: Option<&str>) -> String {
    line_in(code, provider, locale::lang())
}

pub(crate) fn line_in(code: Option<&str>, provider: Option<&str>, lang: Lang) -> String {
    let named = given(provider);
    let start = start(named, lang);
    let within = within(named, lang);
    match code.unwrap_or_default() {
        "provider_auth_failed" => match lang {
            Lang::En => format!("{start} refused the key."),
            Lang::Fr => format!("{start} a refusé la clé."),
            Lang::Es => format!("{start} rechazó la clave."),
        },
        "provider_key_missing" => match lang {
            Lang::En => format!("{start} has no key yet, so add one in Settings > Plugins."),
            Lang::Fr => format!("{start} n'a pas encore de clé. Ajoutez-en une dans Réglages > Extensions."),
            Lang::Es => format!("{start} aún no tiene clave. Agrega una en Ajustes > Complementos."),
        },
        "provider_billing" => {
            let account = account(named, lang);
            match lang {
                Lang::En => format!(
                    "{account} is out of credit or at its spending limit, so check its billing."
                ),
                Lang::Fr => format!(
                    "{account} n'a plus de crédit ou atteint sa limite. Vérifiez sa facturation."
                ),
                Lang::Es => format!(
                    "{account} no tiene crédito o alcanzó su límite. Revisa la facturación."
                ),
            }
        }
        "provider_rate_limited" => match lang {
            Lang::En => format!("{start} is limiting requests, so wait a minute before your next message."),
            Lang::Fr => format!("{start} limite les requêtes. Attendez une minute avant votre prochain message."),
            Lang::Es => format!("{start} está limitando las solicitudes. Espera un minuto antes de tu próximo mensaje."),
        },
        "provider_model_not_found" | "provider_model_retired" => match lang {
            Lang::En => {
                format!("{start} doesn't offer this model anymore, so pick another one for this chat.")
            }
            Lang::Fr => {
                format!("{start} ne propose plus ce modèle. Choisissez-en un autre pour ce chat.")
            }
            Lang::Es => {
                format!("{start} ya no ofrece este modelo. Elige otro para este chat.")
            }
        },
        "provider_model_off" => {
            let account = account(named, lang);
            match lang {
                Lang::En => format!(
                    "{account} can't use this model, so turn it on there or pick another one."
                ),
                Lang::Fr => format!(
                    "{account} n'a pas accès à ce modèle. Activez-le ou choisissez-en un autre."
                ),
                Lang::Es => format!(
                    "{account} no puede usar este modelo. Actívalo o elige otro."
                ),
            }
        }
        "provider_too_long" => lang
            .pick(
                "This chat is too long for the model, so start a new chat.",
                "Ce chat est trop long pour le modèle. Démarrez un nouveau chat.",
                "Este chat es demasiado largo para el modelo. Inicia uno nuevo.",
            )
            .to_owned(),
        "provider_overloaded" => match lang {
            Lang::En => format!("{start} is down or busy, so wait a few minutes before your next message."),
            Lang::Fr => {
                format!("{start} est indisponible ou surchargé. Attendez quelques minutes avant votre prochain message.")
            }
            Lang::Es => {
                format!("{start} no está disponible o está saturado. Espera unos minutos antes de tu próximo mensaje.")
            }
        },
        "provider_unreachable" => match lang {
            Lang::En => {
                format!("Noura couldn't reach {within}, so check your internet connection.")
            }
            Lang::Fr => format!(
                "Noura n'a pas pu joindre {within}. Vérifiez votre connexion Internet."
            ),
            Lang::Es => format!("Noura no pudo conectar con {within}. Revisa tu conexión."),
        },
        NOT_RUNNING => {
            let program = named.unwrap_or_else(|| {
                lang.pick(
                    "The program that runs the model",
                    "Le programme qui fait tourner le modèle",
                    "El programa que ejecuta el modelo",
                )
            });
            match lang {
                Lang::En => {
                    format!("{program} isn't running on this computer, so start it before your next message.")
                }
                Lang::Fr => {
                    format!("{program} n'est pas ouvert sur cet ordinateur. Lancez-le avant votre prochain message.")
                }
                Lang::Es => {
                    format!("{program} no está abierto en este equipo. Ábrelo antes de tu próximo mensaje.")
                }
            }
        }
        "provider_connection_lost" => match lang {
            Lang::En => format!("The connection to {within} dropped, so send a message to continue."),
            Lang::Fr => format!("La connexion avec {within} a été interrompue. Envoyez un message pour continuer."),
            Lang::Es => format!("Se perdió la conexión con {within}. Envía un mensaje para continuar."),
        },
        "provider_rejected" => match lang {
            Lang::En => {
                format!("{start} turned down this request, so send another message or pick another model.")
            }
            Lang::Fr => {
                format!("{start} a refusé cette requête. Envoyez un autre message ou choisissez un autre modèle.")
            }
            Lang::Es => {
                format!("{start} rechazó esta solicitud. Envía otro mensaje o elige otro modelo.")
            }
        },
        "provider_plan_limit" => lang
            .pick(
                "Noura used its share of your ChatGPT plan, so check Manage usage below.",
                "Noura a utilisé sa part de votre forfait ChatGPT. Vérifiez Gérer l'utilisation ci-dessous.",
                "Noura usó su parte de tu plan ChatGPT. Revisa Administrar uso abajo.",
            )
            .to_owned(),
        "provider_signed_out" => match lang {
            Lang::En => format!("Noura is signed out of {within}, so sign in again in Settings > Plugins."),
            Lang::Fr => match named {
                Some(name) => format!("Noura n'a plus accès à {name}. Reconnectez-vous dans Réglages > Extensions."),
                None => "Noura n'a plus accès au fournisseur. Reconnectez-vous dans Réglages > Extensions.".to_owned(),
            },
            Lang::Es => format!("Noura cerró sesión en {within}. Inicia sesión de nuevo en Ajustes > Complementos."),
        },
        "provider_stream_incomplete" => match lang {
            Lang::En => format!("{start} stopped before the answer finished, so send a message to continue."),
            Lang::Fr => format!("{start} s'est arrêté avant la fin de la réponse. Envoyez un message pour continuer."),
            Lang::Es => format!("{start} se detuvo antes de terminar la respuesta. Envía un mensaje para continuar."),
        },
        "provider_not_found" => lang
            .pick(
                "This chat's provider is gone or turned off, so choose another in Settings > Plugins.",
                "Le fournisseur de ce chat a été supprimé ou désactivé. Choisissez-en un autre dans Réglages > Extensions.",
                "El proveedor de este chat se eliminó o desactivó. Elige otro en Ajustes > Complementos.",
            )
            .to_owned(),
        "credential_store_error" => lang
            .pick(
                "Noura couldn't read the key from the keychain, so add it again in Settings > Plugins.",
                "Noura n'a pas pu lire la clé dans le trousseau. Ajoutez-la de nouveau dans Réglages > Extensions.",
                "Noura no pudo leer la clave del llavero. Agrégala de nuevo en Ajustes > Complementos.",
            )
            .to_owned(),
        code if code.starts_with("provider_") || code.is_empty() => match lang {
            Lang::En => format!("{start} couldn't answer, so send a message to continue."),
            Lang::Fr => format!("{start} n'a pas pu répondre. Envoyez un message pour continuer."),
            Lang::Es => format!("{start} no pudo responder. Envía un mensaje para continuar."),
        },
        _ => lang
            .pick(
                "Noura couldn't finish this answer, so send a message to continue.",
                "Noura n'a pas pu terminer cette réponse. Envoyez un message pour continuer.",
                "Noura no pudo terminar esta respuesta. Envía un mensaje para continuar.",
            )
            .to_owned(),
    }
}

/// What a failed answer in history says: what happened, in the past, with
/// no instruction for your next message and nothing pointing below it.
pub(crate) fn past_line(code: Option<&str>, provider: Option<&str>) -> String {
    past_line_in(code, provider, locale::lang())
}

pub(crate) fn past_line_in(code: Option<&str>, provider: Option<&str>, lang: Lang) -> String {
    let named = given(provider);
    let start = start(named, lang);
    let within = within(named, lang);
    match code.unwrap_or_default() {
        "provider_auth_failed" => match lang {
            Lang::En => format!("{start} refused the key."),
            Lang::Fr => format!("{start} a refusé la clé."),
            Lang::Es => format!("{start} rechazó la clave."),
        },
        "provider_key_missing" => match lang {
            Lang::En => format!("{start} had no key."),
            Lang::Fr => format!("{start} n'avait pas de clé."),
            Lang::Es => format!("{start} no tenía clave."),
        },
        "provider_billing" => {
            let account = account(named, lang);
            match lang {
                Lang::En => {
                    format!("{account} was out of credit or at its spending limit.")
                }
                Lang::Fr => {
                    format!("{account} n'avait plus de crédit ou avait atteint sa limite.")
                }
                Lang::Es => {
                    format!("{account} se quedó sin crédito o alcanzó su límite.")
                }
            }
        }
        "provider_rate_limited" => match lang {
            Lang::En => format!("{start} was limiting requests."),
            Lang::Fr => format!("{start} limitait les requêtes."),
            Lang::Es => format!("{start} estaba limitando las solicitudes."),
        },
        "provider_model_not_found" | "provider_model_retired" => match lang {
            Lang::En => format!("{start} no longer offered this model."),
            Lang::Fr => format!("{start} ne proposait plus ce modèle."),
            Lang::Es => format!("{start} ya no ofrecía este modelo."),
        },
        "provider_model_off" => {
            let account = account(named, lang);
            match lang {
                Lang::En => format!("{account} couldn't use this model."),
                Lang::Fr => format!("{account} n'avait pas accès à ce modèle."),
                Lang::Es => format!("{account} no podía usar este modelo."),
            }
        }
        "provider_too_long" => lang
            .pick(
                "This chat was too long for the model.",
                "Ce chat était trop long pour le modèle.",
                "Este chat era demasiado largo para el modelo.",
            )
            .to_owned(),
        "provider_overloaded" => match lang {
            Lang::En => format!("{start} was down or busy."),
            Lang::Fr => format!("{start} était indisponible ou surchargé."),
            Lang::Es => format!("{start} no estaba disponible o estaba saturado."),
        },
        "provider_unreachable" => match lang {
            Lang::En => format!("Noura couldn't reach {within}."),
            Lang::Fr => format!("Noura n'a pas pu joindre {within}."),
            Lang::Es => format!("Noura no pudo conectar con {within}."),
        },
        NOT_RUNNING => {
            let program = named.unwrap_or_else(|| {
                lang.pick(
                    "The program that runs the model",
                    "Le programme qui fait tourner le modèle",
                    "El programa que ejecuta el modelo",
                )
            });
            match lang {
                Lang::En => format!("{program} wasn't running on this computer."),
                Lang::Fr => format!("{program} n'était pas ouvert sur cet ordinateur."),
                Lang::Es => format!("{program} no estaba abierto en este equipo."),
            }
        }
        "provider_connection_lost" => match lang {
            Lang::En => format!("The connection to {within} dropped."),
            Lang::Fr => format!("La connexion avec {within} a été interrompue."),
            Lang::Es => format!("Se perdió la conexión con {within}."),
        },
        "provider_rejected" => match lang {
            Lang::En => format!("{start} turned down this request."),
            Lang::Fr => format!("{start} a refusé cette requête."),
            Lang::Es => format!("{start} rechazó esta solicitud."),
        },
        "provider_plan_limit" => lang
            .pick(
                "Noura used its share of your ChatGPT plan.",
                "Noura a utilisé sa part de votre forfait ChatGPT.",
                "Noura usó su parte de tu plan ChatGPT.",
            )
            .to_owned(),
        "provider_signed_out" => match lang {
            Lang::En => format!("Noura was signed out of {within}."),
            Lang::Fr => match named {
                Some(name) => format!("Noura n'avait plus accès à {name}."),
                None => "Noura n'avait plus accès au fournisseur.".to_owned(),
            },
            Lang::Es => format!("Noura cerró sesión en {within}."),
        },
        "provider_stream_incomplete" => match lang {
            Lang::En => format!("{start} stopped before the answer finished."),
            Lang::Fr => format!("{start} s'est arrêté avant la fin de la réponse."),
            Lang::Es => format!("{start} se detuvo antes de terminar la respuesta."),
        },
        "provider_not_found" => lang
            .pick(
                "This chat's provider was gone or turned off.",
                "Le fournisseur de ce chat a été supprimé ou désactivé.",
                "El proveedor de este chat se eliminó o desactivó.",
            )
            .to_owned(),
        "credential_store_error" => lang
            .pick(
                "Noura couldn't read the key from the keychain.",
                "Noura n'a pas pu lire la clé dans le trousseau.",
                "Noura no pudo leer la clave del llavero.",
            )
            .to_owned(),
        code if code.starts_with("provider_") || code.is_empty() => match lang {
            Lang::En => format!("{start} couldn't answer."),
            Lang::Fr => format!("{start} n'a pas pu répondre."),
            Lang::Es => format!("{start} no pudo responder."),
        },
        _ => lang
            .pick(
                "Noura couldn't finish this answer.",
                "Noura n'a pas pu terminer cette réponse.",
                "Noura no pudo terminar esta respuesta.",
            )
            .to_owned(),
    }
}

pub(crate) fn speaks_for(code: &str) -> bool {
    code.starts_with("provider_") || code == "credential_store_error"
}

/// The name of the provider `id` among `providers` that failed with `code`:
/// the one you gave it, or its program's when that isn't running.
pub(crate) fn provider_name<'a>(
    code: Option<&str>,
    id: Option<&str>,
    providers: &'a [ai::Provider],
) -> Option<&'a str> {
    let id = id?;
    providers
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| match provider.kind.as_str() {
            "ollama" if code == Some(NOT_RUNNING) => "Ollama",
            "lm_studio" if code == Some(NOT_RUNNING) => "LM Studio",
            _ => provider.name.as_str(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODES: [&str; 17] = [
        "provider_auth_failed",
        "provider_key_missing",
        "provider_billing",
        "provider_rate_limited",
        "provider_model_not_found",
        "provider_model_off",
        "provider_too_long",
        "provider_overloaded",
        "provider_unreachable",
        "provider_connection_lost",
        "provider_not_running",
        "provider_rejected",
        "provider_plan_limit",
        "provider_signed_out",
        "provider_stream_incomplete",
        "provider_not_found",
        "credential_store_error",
    ];

    #[test]
    fn each_code_names_the_provider_and_the_next_step_in_one_sentence() {
        for code in [
            "provider_auth_failed",
            "provider_key_missing",
            "provider_billing",
            "provider_rate_limited",
            "provider_model_not_found",
            "provider_model_off",
            "provider_overloaded",
            "provider_unreachable",
            "provider_connection_lost",
            "provider_not_running",
            "provider_rejected",
            "provider_stream_incomplete",
            "provider_request_failed",
        ] {
            let line = line(Some(code), Some("Anthropic"));
            assert!(line.contains("Anthropic"), "{code}: {line}");
            assert!(line.ends_with('.'), "{code}: {line}");
            assert_eq!(line.matches(". ").count(), 0, "{code}: {line}");
        }
        assert_eq!(
            line(Some("provider_billing"), Some("Anthropic")),
            "Your Anthropic account is out of credit or at its spending limit, so check its billing."
        );
    }

    #[test]
    fn an_unknown_provider_reads_as_the_provider() {
        assert_eq!(
            line(Some("provider_auth_failed"), None),
            "The provider refused the key."
        );
        assert_eq!(
            line(Some("provider_unreachable"), Some(" ")),
            "Noura couldn't reach the provider, so check your internet connection."
        );
    }

    #[test]
    fn billing_and_model_off_read_naturally_without_a_provider_name() {
        assert_eq!(
            line_in(Some("provider_billing"), None, Lang::En),
            "Your provider account is out of credit or at its spending limit, so check its billing."
        );
        assert_eq!(
            line_in(Some("provider_billing"), Some("OpenAI"), Lang::En),
            "Your OpenAI account is out of credit or at its spending limit, so check its billing."
        );
        assert_eq!(
            line_in(Some("provider_billing"), None, Lang::Fr),
            "Votre compte chez le fournisseur n'a plus de crédit ou atteint sa limite. Vérifiez sa facturation."
        );
        assert_eq!(
            line_in(Some("provider_billing"), Some("OpenAI"), Lang::Fr),
            "Votre compte OpenAI n'a plus de crédit ou atteint sa limite. Vérifiez sa facturation."
        );
        assert_eq!(
            line_in(Some("provider_billing"), None, Lang::Es),
            "Tu cuenta del proveedor no tiene crédito o alcanzó su límite. Revisa la facturación."
        );
        assert_eq!(
            line_in(Some("provider_billing"), Some("OpenAI"), Lang::Es),
            "Tu cuenta de OpenAI no tiene crédito o alcanzó su límite. Revisa la facturación."
        );
        assert_eq!(
            line_in(Some("provider_model_off"), None, Lang::En),
            "Your provider account can't use this model, so turn it on there or pick another one."
        );
        assert_eq!(
            line_in(Some("provider_model_off"), None, Lang::Fr),
            "Votre compte chez le fournisseur n'a pas accès à ce modèle. Activez-le ou choisissez-en un autre."
        );
        assert_eq!(
            line_in(Some("provider_model_off"), None, Lang::Es),
            "Tu cuenta del proveedor no puede usar este modelo. Actívalo o elige otro."
        );
        assert_eq!(
            line_in(Some("provider_signed_out"), None, Lang::Fr),
            "Noura n'a plus accès au fournisseur. Reconnectez-vous dans Réglages > Extensions."
        );
        for lang in [Lang::En, Lang::Fr, Lang::Es] {
            for code in CODES {
                for line in [
                    line_in(Some(code), None, lang),
                    past_line_in(Some(code), None, lang),
                ] {
                    for broken in [
                        "Your the provider",
                        "Votre compte le fournisseur",
                        "Votre compte du fournisseur",
                        "à le fournisseur",
                        "Tu cuenta de el proveedor",
                        "de le fournisseur",
                    ] {
                        assert!(!line.contains(broken), "{code} in {lang:?}: {line}");
                    }
                    assert!(line.ends_with('.'), "{code} in {lang:?}: {line}");
                }
            }
        }
    }

    #[test]
    fn past_lines_say_what_happened_without_next_steps() {
        for lang in [Lang::En, Lang::Fr, Lang::Es] {
            for code in CODES
                .iter()
                .chain(&["provider_request_failed", "filesystem_error"])
            {
                let line = past_line_in(Some(code), Some("OpenAI"), lang);
                for instruction in [
                    "next message",
                    "send a message",
                    "send another",
                    "Manage usage",
                    "below",
                    "Settings > Plugins",
                    "prochain message",
                    "Envoyez un message",
                    "Gérer l'utilisation",
                    "ci-dessous",
                    "Réglages > Extensions",
                    "próximo mensaje",
                    "Envía un mensaje",
                    "Administrar uso",
                    "abajo",
                    "Ajustes > Complementos",
                ] {
                    assert!(
                        !line.contains(instruction),
                        "{code} in {lang:?} says {instruction:?}: {line}"
                    );
                }
                assert!(line.ends_with('.'), "{code} in {lang:?}: {line}");
            }
        }
        assert_eq!(
            past_line_in(Some("provider_rate_limited"), Some("OpenAI"), Lang::En),
            "OpenAI was limiting requests."
        );
        assert_eq!(
            past_line_in(Some("provider_overloaded"), None, Lang::En),
            "The provider was down or busy."
        );
        assert_eq!(
            past_line_in(Some("provider_model_off"), None, Lang::Fr),
            "Votre compte chez le fournisseur n'avait pas accès à ce modèle."
        );
        assert_eq!(
            past_line_in(Some("provider_plan_limit"), None, Lang::En),
            "Noura used its share of your ChatGPT plan."
        );
        assert_eq!(
            past_line_in(Some("ai_request_failed"), None, Lang::En),
            "Noura couldn't finish this answer."
        );
    }

    /// Ollama and LM Studio go by their own names, whatever you called the provider.
    #[test]
    fn a_program_that_isn_t_running_goes_by_its_name() {
        let providers = [
            ("own", "ollama", "My models"),
            ("lm_custom", "lm_studio", "My studio"),
            ("lm", "openai", "LM Studio"),
        ]
        .map(|(id, kind, name)| ai::Provider {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            model: "llama3".to_owned(),
        });
        for (id, start) in [
            (Some("own"), "Ollama"),
            (Some("lm_custom"), "LM Studio"),
            (Some("lm"), "LM Studio"),
            (None, "The program that runs the model"),
        ] {
            let name = provider_name(Some(NOT_RUNNING), id, &providers);
            assert_eq!(
                line(Some(NOT_RUNNING), name),
                format!(
                    "{start} isn't running on this computer, so start it before your next message."
                )
            );
        }
        assert_eq!(
            provider_name(Some("provider_rejected"), Some("own"), &providers),
            Some("My models")
        );
    }

    #[test]
    fn a_code_of_noura_s_own_reads_as_noura_s() {
        assert_eq!(
            line(Some("filesystem_error"), Some("Anthropic")),
            "Noura couldn't finish this answer, so send a message to continue."
        );
        assert!(!speaks_for("filesystem_error"));
        assert!(speaks_for("provider_billing"));
        assert_eq!(
            line_in(Some("provider_auth_failed"), None, Lang::Fr),
            "Le fournisseur a refusé la clé."
        );
        assert_eq!(
            line_in(Some("provider_auth_failed"), None, Lang::Es),
            "El proveedor rechazó la clave."
        );
    }
}
