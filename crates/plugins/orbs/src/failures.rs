//! What a failed answer says: one sentence for the code Noura recorded,
//! naming the provider and what to do next.

use plugin_sdk::{
    ai,
    locale::{self, Lang},
};

pub(crate) const MANAGE_USAGE: &str = "https://chatgpt.com/settings/usage";

/// The code of a failure to reach a provider on this computer.
const NOT_RUNNING: &str = "provider_not_running";

pub(crate) fn line(code: Option<&str>, provider: Option<&str>) -> String {
    line_in(code, provider, locale::lang())
}

pub(crate) fn line_in(code: Option<&str>, provider: Option<&str>, lang: Lang) -> String {
    let named = provider.filter(|name| !name.trim().is_empty());
    let start =
        named.unwrap_or_else(|| lang.pick("The provider", "Le fournisseur", "El proveedor"));
    let within =
        named.unwrap_or_else(|| lang.pick("the provider", "le fournisseur", "el proveedor"));
    match code.unwrap_or_default() {
        "provider_auth_failed" => match lang {
            Lang::En => format!("{start} didn't accept the key, so update it in Settings > Plugins."),
            Lang::Fr => format!("{start} a refusé la clé. Mettez-la à jour dans Réglages > Extensions."),
            Lang::Es => format!("{start} no aceptó la clave. Actualízala en Ajustes > Complementos."),
        },
        "provider_key_missing" => match lang {
            Lang::En => format!("{start} has no key yet, so add one in Settings > Plugins."),
            Lang::Fr => format!("{start} n'a pas encore de clé. Ajoutez-en une dans Réglages > Extensions."),
            Lang::Es => format!("{start} aún no tiene clave. Agrega una en Ajustes > Complementos."),
        },
        "provider_billing" => match lang {
            Lang::En => format!(
                "Your {within} account is out of credit or at its spending limit, so check its billing."
            ),
            Lang::Fr => format!(
                "Votre compte {within} n'a plus de crédit ou atteint sa limite. Vérifiez sa facturation."
            ),
            Lang::Es => format!(
                "Tu cuenta de {within} no tiene crédito o alcanzó su límite. Revisa la facturación."
            ),
        },
        "provider_rate_limited" => match lang {
            Lang::En => format!("{start} is limiting requests, so wait a minute and try again."),
            Lang::Fr => format!("{start} limite les requêtes. Attendez une minute puis réessayez."),
            Lang::Es => format!("{start} está limitando las solicitudes. Espera un minuto e inténtalo de nuevo."),
        },
        "provider_model_not_found" | "provider_model_retired" => match lang {
            Lang::En => {
                format!("{start} doesn't offer this model anymore, so pick another one for this Orb.")
            }
            Lang::Fr => {
                format!("{start} ne propose plus ce modèle. Choisissez-en un autre pour cet Orb.")
            }
            Lang::Es => {
                format!("{start} ya no ofrece este modelo. Elige otro para este Orb.")
            }
        },
        "provider_too_long" => lang
            .pick(
                "This thread is too long for the model, so start a new run.",
                "Ce fil est trop long pour le modèle. Lancez une nouvelle exécution.",
                "Este hilo es demasiado largo para el modelo. Inicia una nueva ejecución.",
            )
            .to_owned(),
        "provider_overloaded" => match lang {
            Lang::En => format!("{start} is down or busy, so try again in a few minutes."),
            Lang::Fr => {
                format!("{start} est indisponible ou surchargé. Réessayez dans quelques minutes.")
            }
            Lang::Es => {
                format!("{start} no está disponible o está saturado. Inténtalo en unos minutos.")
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
                    format!("{program} isn't running on this computer, so start it and try again.")
                }
                Lang::Fr => {
                    format!("{program} n'est pas ouvert sur cet ordinateur. Lancez-le, puis réessayez.")
                }
                Lang::Es => {
                    format!("{program} no está abierto en este equipo. Ábrelo e inténtalo de nuevo.")
                }
            }
        }
        "provider_connection_lost" => match lang {
            Lang::En => format!("The connection to {within} dropped, so try again."),
            Lang::Fr => format!("La connexion avec {within} a été interrompue. Réessayez."),
            Lang::Es => format!("Se perdió la conexión con {within}. Inténtalo de nuevo."),
        },
        "provider_rejected" => match lang {
            Lang::En => {
                format!("{start} turned down this request, so try again or pick another model.")
            }
            Lang::Fr => {
                format!("{start} a refusé cette requête. Réessayez ou choisissez un autre modèle.")
            }
            Lang::Es => {
                format!("{start} rechazó esta solicitud. Inténtalo de nuevo o elige otro modelo.")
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
            Lang::Fr => {
                format!("Noura n'a plus accès à {within}. Reconnectez-vous dans Réglages > Extensions.")
            }
            Lang::Es => {
                format!("Noura cerró sesión en {within}. Inicia sesión de nuevo en Ajustes > Complementos.")
            }
        },
        "provider_stream_incomplete" => match lang {
            Lang::En => format!("{start} stopped before the answer finished, so try again."),
            Lang::Fr => format!("{start} s'est arrêté avant la fin de la réponse. Réessayez."),
            Lang::Es => format!("{start} se detuvo antes de terminar la respuesta. Inténtalo de nuevo."),
        },
        "provider_not_found" => lang
            .pick(
                "This Orb's provider is gone or turned off, so choose another in Settings > Plugins.",
                "Le fournisseur de cet Orb a été supprimé ou désactivé. Choisissez-en un autre dans Réglages > Extensions.",
                "El proveedor de este Orb se eliminó o desactivó. Elige otro en Ajustes > Complementos.",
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
            Lang::En => format!("{start} couldn't answer, so try again."),
            Lang::Fr => format!("{start} n'a pas pu répondre. Réessayez."),
            Lang::Es => format!("{start} no pudo responder. Inténtalo de nuevo."),
        },
        _ => lang
            .pick(
                "Noura couldn't finish this answer, so try again.",
                "Noura n'a pas pu terminer cette réponse. Réessayez.",
                "Noura no pudo terminar esta respuesta. Inténtalo de nuevo.",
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
            _ => provider.name.as_str(),
        })
}

/// Whether the last answer failed because the program that runs its model
/// isn't running, which **Try again** answers once you started it.
pub(crate) fn not_running(messages: &[ai::Message], run: Option<&ai::Run>) -> bool {
    let answer = messages.last().is_some_and(|message| {
        message.status == ai::MessageStatus::Failed
            && message.error_code.as_deref() == Some(NOT_RUNNING)
    });
    let ended = run.and_then(|run| run.failure.as_ref());
    answer || ended.is_some_and(|failure| failure.code == NOT_RUNNING)
}
