//! What a failed answer says: one sentence for the code Noura recorded,
//! naming the provider and what to do next.

use plugin_sdk::ai;

pub(crate) const MANAGE_USAGE: &str = "https://chatgpt.com/settings/usage";

pub(crate) fn line(code: Option<&str>, provider: Option<&str>) -> String {
    let named = provider.filter(|name| !name.trim().is_empty());
    let start = named.unwrap_or("The provider");
    let within = named.unwrap_or("the provider");
    match code.unwrap_or_default() {
        "provider_auth_failed" => {
            format!("{start} didn't accept the key, so update it in AI settings.")
        }
        "provider_key_missing" => format!("{start} has no key yet, so add one in AI settings."),
        "provider_billing" => format!(
            "Your {within} account is out of credit or at its spending limit, so check its billing."
        ),
        "provider_rate_limited" => {
            format!("{start} is limiting requests, so wait a minute and try again.")
        }
        "provider_model_not_found" | "provider_model_retired" => {
            format!("{start} doesn't offer this model anymore, so pick another one for this Orb.")
        }
        "provider_too_long" => {
            "This thread is too long for the model, so start a new run.".to_owned()
        }
        "provider_overloaded" => format!("{start} is down or busy, so try again in a few minutes."),
        "provider_unreachable" => {
            format!("Noura couldn't reach {within}, so check your internet connection.")
        }
        "provider_connection_lost" => {
            format!("The connection to {within} dropped, so try again.")
        }
        "provider_rejected" => {
            format!("{start} turned down this request, so try again or pick another model.")
        }
        "provider_plan_limit" => {
            "Noura used its share of your ChatGPT plan, so check Manage usage below.".to_owned()
        }
        "provider_signed_out" => {
            format!("Noura is signed out of {within}, so sign in again in AI settings.")
        }
        "provider_stream_incomplete" => {
            format!("{start} stopped before the answer finished, so try again.")
        }
        "provider_not_found" => {
            "This Orb's provider is gone or turned off, so choose another in AI settings."
                .to_owned()
        }
        "credential_store_error" => {
            "Noura couldn't read the key from the keychain, so add it again in AI settings."
                .to_owned()
        }
        code if code.starts_with("provider_") || code.is_empty() => {
            format!("{start} couldn't answer, so try again.")
        }
        _ => "Noura couldn't finish this answer, so try again.".to_owned(),
    }
}

pub(crate) fn speaks_for(code: &str) -> bool {
    code.starts_with("provider_") || code == "credential_store_error"
}

pub(crate) fn provider_name<'a>(
    id: Option<&str>,
    providers: &'a [ai::Provider],
) -> Option<&'a str> {
    let id = id?;
    providers
        .iter()
        .find(|provider| provider.id == id)
        .map(|provider| provider.name.as_str())
}
