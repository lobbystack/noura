//! The review sheet of an Orb that waits for review, the part of an Orb's
//! panel that widens what it may do, and Stop all Orbs (ADR 0009). Only
//! the kernel draws these and signs, so no plugin approves an Orb.

use super::App;
use crate::{AppError, CapabilityChoice, OrbCapabilities, grants::ReviewSheet};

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

    /// Answer the review sheet of the Orb `id`: Approve signs a grant of
    /// what its file asks for; Keep paused leaves it waiting.
    pub fn answer_orb_review(&mut self, id: &str, approve: bool) -> Result<(), AppError> {
        self.session
            .ai
            .answer_orb_review(id, approve)
            .map_err(review_error)
    }

    /// What the panel of the Orb `id` shows of what it may do: Runs on,
    /// Ask before changes and Full access.
    pub fn orb_capabilities(&self, id: &str) -> Result<OrbCapabilities, AppError> {
        self.session.ai.orb_capabilities(id).map_err(review_error)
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

    /// Stop every Orb of the open workspace: revoke each one's grant on
    /// this device's account and stop their runs. Each waits for review
    /// until you approve it again.
    pub fn stop_all_orbs(&mut self) -> Result<(), AppError> {
        self.session.ai.stop_all_orbs().map_err(review_error)
    }
}
