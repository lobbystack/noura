//! The review sheet of an Orb that waits for review, the part of an Orb's
//! panel that widens what it may do, and Stop all Orbs (ADR 0009). Only
//! the kernel draws these and signs, so no plugin approves an Orb.

use super::App;
use crate::{AppError, CapabilityChoice, OrbCapabilities, grants::ReviewSheet};

/// Cached [`OrbCapabilities`] keyed by `(ai_version, listing_version, lang)` so
/// drawing the Orb side panel performs zero disk I/O on idle frames.
#[derive(Default)]
pub(super) struct CapabilitiesCache {
    versions: (u64, u64, crate::i18n::Lang),
    by_orb: std::collections::HashMap<String, OrbCapabilities>,
}

fn review_error(error: plugin_host::ServiceError) -> AppError {
    use plugin_host::ServiceError;
    match error {
        ServiceError::NotFound(_) => AppError::new("orb_not_found", "That Orb is gone."),
        ServiceError::Failed(message) => AppError::new("orb_review_failed", message),
        _ => AppError::new("orb_review_failed", "Noura couldn't do that."),
    }
}

impl App {
    /// Open the review sheet for the Orb `id`, which waits for review, as
    /// its Review action does.
    pub fn review_orb(&mut self, id: &str) -> Result<(), AppError> {
        self.session.ai.review_orb(id).map_err(review_error)
    }

    /// What the review sheet shows, while it's open.
    pub fn orb_review(&self) -> Option<ReviewSheet> {
        self.session.ai.orb_review()
    }

    /// Answer an Orb's review: `approve == true` signs a grant for what its
    /// file asks for; `approve == false` keeps it paused and dismisses its
    /// inline permission card for this session.
    pub fn answer_orb_review(&mut self, id: &str, approve: bool) -> Result<(), AppError> {
        self.session
            .ai
            .answer_orb_review(id, approve)
            .map_err(review_error)
    }

    /// Retry reading this device's signing key from the credential store
    /// (bypassing the cached failure TTL) and re-evaluate paused Orbs.
    pub fn retry_orb_grant(&mut self) -> Result<(), AppError> {
        self.session.ai.retry_orb_grant().map_err(review_error)
    }

    /// What the panel of the Orb `id` shows of what it may do: Runs on,
    /// Access, Connected tools and Routines. Cached until the AI service,
    /// workspace files or display language change so idle frames read no file.
    pub fn orb_capabilities(&self, id: &str) -> Result<OrbCapabilities, AppError> {
        let versions = (
            self.session.ai.version(),
            self.session.listing_version(),
            self.lang(),
        );
        {
            let mut cache = self
                .orb_capabilities_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if cache.versions != versions {
                cache.versions = versions;
                cache.by_orb.clear();
            }
            if let Some(hit) = cache.by_orb.get(id) {
                return Ok(hit.clone());
            }
        }
        let computed = self.session.ai.orb_capabilities(id).map_err(review_error)?;
        let mut cache = self
            .orb_capabilities_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache.versions == versions {
            cache.by_orb.insert(id.to_owned(), computed.clone());
        }
        Ok(computed)
    }

    /// Make `choice` from the Orb `id`'s panel. The Orb's file changes and
    /// this device signs for the change in the same step, so the Orb
    /// doesn't wait for review over it.
    pub fn choose_orb_capability(
        &mut self,
        id: &str,
        choice: &CapabilityChoice,
    ) -> Result<(), AppError> {
        self.session
            .ai
            .choose_orb_capability(id, choice)
            .map_err(review_error)
    }

    /// Start a conversational routine-creation turn in the Orb `id`'s thread
    /// (called from the `+` button on the kernel-drawn Routines heading).
    pub fn start_create_routine(&mut self, id: &str) -> Result<(), AppError> {
        self.session
            .ai
            .start_create_routine(id)
            .map(|_| ())
            .map_err(review_error)
    }

    /// Stop every Orb of the open workspace: revoke each one's grant on
    /// this device's account and stop their runs. Each waits for review
    /// until you approve it again.
    pub fn stop_all_orbs(&mut self) -> Result<(), AppError> {
        self.session.ai.stop_all_orbs().map_err(review_error)
    }
}
