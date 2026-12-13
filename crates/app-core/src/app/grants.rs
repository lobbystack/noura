//! The review sheet of an Orb that waits for review, and Stop all Orbs
//! (ADR 0009). Only the kernel draws the sheet and signs, so no plugin
//! approves an Orb.

use super::App;
use crate::{AppError, grants::OrbReview};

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
    pub fn orb_review(&self) -> Option<OrbReview> {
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

    /// Stop every Orb of the open workspace: revoke each one's grant on
    /// this device's account and stop their runs. Each waits for review
    /// until you approve it again.
    pub fn stop_all_orbs(&mut self) -> Result<(), AppError> {
        self.session.ai.stop_all_orbs().map_err(review_error)
    }
}
