//! Checking a provider's key when you save it, off the window's thread.
//!
//! A key the provider refuses is never saved. One it couldn't check is,
//! and stays marked until an answer or another check shows it works.

use std::sync::Arc;

use local_core::{AiKeyCheck, AiKeyState, AiProviderConfig};

use super::{Ai, AiProviderInput, Ended, lock, provider_choices};
use crate::AppError;

/// How the last key you saved is doing, for the provider with this catalog
/// ID. There is none once a key is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiKeyTry {
    pub provider: String,
    pub state: AiKeyTryState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiKeyTryState {
    Checking,
    /// The provider refused the key, so Noura didn't save it.
    Refused,
    /// The key couldn't be saved, and why.
    Failed(String),
}

/// The check under way or its bad end, and how many came before it.
#[derive(Default)]
pub(crate) struct KeyTries {
    last: Option<AiKeyTry>,
    count: u64,
}

impl Ai {
    pub(crate) fn key_try(&self) -> Option<AiKeyTry> {
        lock(&self.key_tries).last.clone()
    }

    /// Forget the check: what it finds changes nothing anymore.
    pub(crate) fn drop_key_try(&self) {
        let mut tries = lock(&self.key_tries);
        tries.count += 1;
        if tries.last.take().is_some() {
            drop(tries);
            self.changed();
        }
    }

    /// Check `key` with the catalog provider `id`, then save it unless the
    /// provider refuses it.
    pub(crate) fn try_key(self: &Arc<Self>, id: &str, key: &str) -> Result<(), AppError> {
        let input = self.connection(id, key)?;
        let mut provider = config_of(&input);
        provider.id = id.to_owned();
        let count = {
            let mut tries = lock(&self.key_tries);
            tries.count += 1;
            tries.last = Some(AiKeyTry {
                provider: id.to_owned(),
                state: AiKeyTryState::Checking,
            });
            tries.count
        };
        self.changed();
        let key = zeroize::Zeroizing::new(key.trim().to_owned());
        let tried = id.to_owned();
        self.check_off_thread(provider, key, move |ai, said| {
            if lock(&ai.key_tries).count != count {
                return;
            }
            let state = match said {
                AiKeyCheck::Refused => Some(AiKeyTryState::Refused),
                AiKeyCheck::Accepted | AiKeyCheck::Unknown => match ai.save_provider(input) {
                    Ok(saved) => {
                        if said == AiKeyCheck::Unknown {
                            ai.mark_key(&saved, None, Some(AiKeyState::Unchecked));
                        }
                        None
                    }
                    Err(error) => Some(AiKeyTryState::Failed(error.message)),
                },
            };
            let mut tries = lock(&ai.key_tries);
            if tries.count == count {
                tries.last = state.map(|state| AiKeyTry {
                    provider: tried,
                    state,
                });
            }
        });
        Ok(())
    }

    /// Check the saved key of the provider `id` again, and mark it with
    /// what the provider says.
    pub(crate) fn check_saved_key(self: &Arc<Self>, id: &str) {
        let Some((provider, key)) = self
            .store()
            .ok()
            .and_then(|store| store.provider_and_key(id).ok().flatten())
        else {
            return;
        };
        let reference = provider.credential_ref.clone();
        let id = id.to_owned();
        self.check_off_thread(provider, key.into(), move |ai, said| {
            let state = match said {
                AiKeyCheck::Accepted => None,
                AiKeyCheck::Refused => Some(AiKeyState::Refused),
                AiKeyCheck::Unknown => Some(AiKeyState::Unchecked),
            };
            ai.mark_key(&id, reference.as_deref(), state);
        });
    }

    /// Keep what an answer from `provider` showed about its key.
    pub(super) fn key_answered(&self, provider: &AiProviderConfig, ended: &Ended) {
        let state = match ended {
            Ended::Completed => None,
            Ended::Failed(error) if error.code == "provider_auth_failed" => {
                Some(AiKeyState::Refused)
            }
            _ => return,
        };
        if let Some(reference) = &provider.credential_ref {
            self.mark_key(&provider.id, Some(reference), state);
        }
    }

    /// Mark the key of the provider `id`, unless it isn't `reference`'s
    /// anymore.
    fn mark_key(&self, id: &str, reference: Option<&str>, state: Option<AiKeyState>) {
        let Ok(store) = self.store() else { return };
        match store.set_key_state(id, reference, state) {
            Ok(true) => self.changed(),
            Ok(false) => {}
            Err(error) => tracing::warn!(code = %error.code, "a key's state wasn't kept"),
        }
    }

    /// Ask `provider` about `key` on a thread of its own, as answers do, so
    /// the service never ends inside its own runtime.
    fn check_off_thread(
        self: &Arc<Self>,
        provider: AiProviderConfig,
        key: zeroize::Zeroizing<String>,
        done: impl FnOnce(&Self, AiKeyCheck) + Send + 'static,
    ) {
        let ai = self.clone();
        let started = std::thread::Builder::new()
            .name("ai-key-check".to_owned())
            .spawn(move || {
                let client = lock(&ai.client).clone();
                let said = ai.runtime.block_on(client.check_key(&provider, &key));
                done(&ai, said);
                ai.changed();
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the key check's thread didn't start");
            self.drop_key_try();
        }
    }

    /// The provider with catalog ID `id` as saving `key` for it sets it up:
    /// the one you had, or a new one from the catalog, turned on.
    pub(crate) fn connection(&self, id: &str, key: &str) -> Result<AiProviderInput, AppError> {
        let rows = self.provider_rows();
        let Some(choice) = provider_choices(&rows)
            .into_iter()
            .find(|choice| choice.id == id)
        else {
            return Err(AppError::new(
                "provider_kind_invalid",
                "Noura doesn't connect to that provider with a key.",
            ));
        };
        if key.trim().is_empty() {
            return Err(AppError::new(
                "provider_key_missing",
                "Paste the provider's key.",
            ));
        }
        let row = choice
            .provider
            .as_ref()
            .and_then(|id| rows.iter().find(|row| row.id == *id));
        Ok(match row {
            Some(row) => AiProviderInput {
                id: Some(row.id.clone()),
                name: row.name.clone(),
                kind: row.kind.clone(),
                model: row.model.clone(),
                endpoint: row.endpoint.clone(),
                enabled: row.enabled,
                key: Some(key.to_owned()),
                context_window: row.context_window,
                shown_models: Some(row.shown_models.clone()),
                hidden_models: Some(row.hidden_models.clone()),
            },
            None => AiProviderInput {
                id: None,
                name: choice.name.to_owned(),
                kind: choice.kind.to_owned(),
                model: choice.default_model.to_owned(),
                endpoint: choice.endpoint.map(str::to_owned),
                enabled: true,
                key: Some(key.to_owned()),
                // Noura reads each model's window from the catalog, so
                // another model of the provider reads its own.
                context_window: None,
                shown_models: None,
                hidden_models: None,
            },
        })
    }
}

/// What a check needs of the provider `input` describes: where it is and
/// a model it has.
fn config_of(input: &AiProviderInput) -> AiProviderConfig {
    AiProviderConfig {
        id: input.id.clone().unwrap_or_default(),
        kind: input.kind.clone(),
        display_name: input.name.clone(),
        model: input.model.clone(),
        endpoint: input.endpoint.clone(),
        credential_ref: None,
        enabled: true,
        context_window: None,
        shown_models: Vec::new(),
        hidden_models: Vec::new(),
        key_state: None,
    }
}
