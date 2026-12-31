//! The one way to a record that carries a file (docs/workspace-format/
//! sync-v2.md §9). Signing takes a [`Cleared`] file and sealing takes a
//! [`Sealable`] payload. Only this module makes them, so code that skips
//! the rule in [`super::copies`] doesn't compile.

use sync_protocol::records::{Payload, PayloadKind, marker_content};
use sync_protocol::types::Id;

use super::super::SyncError;
use super::capture::Found;
use super::gains::Shown;
use super::{WorkspaceSync, core};

/// A file whose bytes may be sealed for the readers of one domain.
pub(super) struct Cleared<'a> {
    found: &'a Found,
    to: Option<Id>,
}

impl<'a> Cleared<'a> {
    pub(super) fn found(&self) -> &'a Found {
        self.found
    }

    /// Refuses a file that was cleared for another domain than `domain`.
    pub(super) fn check(&self, domain: Option<Id>) -> Result<(), SyncError> {
        if self.to != domain {
            return Err(SyncError::Invalid(
                "the file was cleared for another folder".into(),
            ));
        }
        Ok(())
    }

    /// A file you chose to share with the readers of `to`.
    pub(super) fn by_your_answer(found: &'a Found, to: Option<Id>) -> Self {
        Self { found, to }
    }

    /// The marker of the restricted domain `to`, which holds no text of
    /// yours.
    pub(super) fn marker(found: &'a Found, to: Id) -> Result<Self, SyncError> {
        if found.bytes.as_deref() != Some(marker_content(&to).as_bytes()) {
            return Err(SyncError::Invalid("not the folder's marker".into()));
        }
        Ok(Self {
            found,
            to: Some(to),
        })
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn for_testing(found: &'a Found, to: Option<Id>) -> Self {
        Self { found, to }
    }
}

/// What [`WorkspaceSync::clear_move`] says about a move.
pub(super) enum Move<'a> {
    Cleared(Cleared<'a>),
    /// The question that the move waits for.
    Asks(Shown),
}

/// A note whose document may go to the readers of the note's domain.
pub(super) struct ClearedNote(());

impl ClearedNote {
    #[cfg(feature = "test-hooks")]
    pub(super) fn for_testing() -> Self {
        Self(())
    }
}

/// A payload that may be sealed for the domain the device works in.
pub(super) struct Sealable(Payload);

impl Sealable {
    pub(super) fn payload(&self) -> &Payload {
        &self.0
    }

    /// The payload of a cleared file.
    pub(super) fn file(payload: Payload, _: &Cleared) -> Self {
        Self(payload)
    }

    /// The payload of a cleared note's document.
    pub(super) fn note(payload: Payload, _: &ClearedNote) -> Self {
        Self(payload)
    }

    /// The payload of a delete, which carries no text.
    pub(super) fn delete(payload: Payload) -> Result<Self, SyncError> {
        if !matches!(payload.kind, PayloadKind::Delete { .. }) {
            return Err(SyncError::Invalid("text goes out once cleared".into()));
        }
        Ok(Self(payload))
    }

    /// The payload of a record this device signed for the same domain
    /// before.
    pub(super) fn again(payload: Payload) -> Self {
        Self(payload)
    }
}

impl WorkspaceSync {
    /// The one rule for bytes read from a file, asked just before they are
    /// sealed for `to`: text that this device last knew in a domain fewer
    /// people read goes there only if you say so. `None` means the file now
    /// waits for you and shows as held.
    pub(super) fn clear<'a>(
        &mut self,
        rid: Option<Id>,
        found: &'a Found,
        to: Option<Id>,
    ) -> Result<Option<Cleared<'a>>, SyncError> {
        if self.holds_back(rid, found, to)? {
            return Ok(None);
        }
        Ok(Some(Cleared { found, to }))
    }

    /// The same rule for the note `rid`'s document, which holds what you
    /// typed: `None` when that text belongs to an object fewer people read,
    /// when the note's file waits for you, or while the note is between the
    /// halves of its move. A list of typed words that doesn't read stops
    /// sync elsewhere: what the file holds reaches the document only once
    /// [`Self::clear`] let it.
    pub(super) fn clear_note(&self, rid: &Id) -> Option<ClearedNote> {
        let moving = self.state.deferred_moves.contains_key(rid);
        let object = self.state.objects.get(rid);
        let local = object.and_then(|o| Some((o.domain, o.local.as_ref()?)));
        let stays = local.is_some_and(|(domain, local)| {
            let gains = self.gains(Some(rid), &local.path, None, domain);
            !gains.is_empty() && !gains.only_unread()
        });
        (!moving && !stays && !self.is_left_copy(rid) && !self.parted(rid))
            .then_some(ClearedNote(()))
    }

    /// The same rule for `rid`'s move to `to`, which waits in the list of
    /// moves instead, until your answers cover everything in the file.
    pub(super) fn clear_move<'a>(
        &self,
        rid: &Id,
        found: &'a Found,
        to: Option<Id>,
    ) -> Result<Move<'a>, SyncError> {
        let path = &found.file.relative_path;
        self.engine.follow_waiting(path).map_err(core)?;
        let gains = self.gains(Some(rid), path, Some(found), to);
        let answers = self.confirmed_moves.get(rid).map_or(&[][..], Vec::as_slice);
        Ok(match gains.question(answers) {
            Some(question) => Move::Asks(question),
            None => Move::Cleared(Cleared { found, to }),
        })
    }

    /// Bytes that `rid` already had in its own domain, which a rewrite
    /// seals again for the same readers.
    pub(super) fn clear_again<'a>(
        &self,
        rid: &Id,
        found: &'a Found,
    ) -> Result<Cleared<'a>, SyncError> {
        let object = self.state.objects.get(rid);
        let had = object.is_some_and(|object| {
            object.states.values().any(|state| {
                let content = state.content.as_ref();
                content.is_some_and(|c| !c.delete && c.revision == found.revision)
            })
        });
        if !had {
            return Err(SyncError::Invalid("sync never had those bytes".into()));
        }
        Ok(Cleared {
            found,
            to: self.object_domain(rid),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn sources(folder: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.file_name().is_some_and(|name| name != "cleared.rs") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                found.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }

    /// The compiler can't see a call that goes around [`super::Sealable`], or
    /// one that claims your answer, or one that counts a file as gone
    /// without a look, so each of those is listed here. A new line needs a
    /// reason why it can't show restricted text to more people.
    #[test]
    fn every_way_around_the_rule_is_listed() {
        let mut files = Vec::new();
        let sync = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sync");
        sources(&sync, &mut files);
        let mut calls = Vec::new();
        for (name, text) in &files {
            for call in [
                "seal_payload(",
                "Sealable::again(",
                "Cleared::by_your_answer(",
                "Gone::by_your_answer(",
                "Gone::by_sync(",
            ] {
                let count = text.matches(call).count();
                if count > 0 {
                    calls.push(format!("{name}: {count} {call}"));
                }
            }
        }
        calls.sort();
        let expected = [
            // Your answer: Sync anyway, for a copy and for a file of its own.
            "copies.rs: 2 Cleared::by_your_answer(",
            // The copy went to the trash, or another object's file took its
            // place.
            "copies.rs: 2 Gone::by_sync(",
            // Your answer about a copy: the trash, or a file of its own.
            "copies.rs: 3 Gone::by_your_answer(",
            // This device's own account-scoped display name, never workspace text.
            "device_names.rs: 1 seal_payload(",
            // A test hook.
            "domains.rs: 1 Gone::by_your_answer(",
            // A new domain's marker.
            "domains.rs: 1 seal_payload(",
            // The file whose place you let another one take.
            "moves.rs: 1 Gone::by_your_answer(",
            // Cursors, and how busy the computer is.
            "presence.rs: 2 seal_payload(",
            // The delete you chose for a held version.
            "rebuild.rs: 1 Gone::by_your_answer(",
            // A delete the log had before the server's restore.
            "restore.rs: 1 Gone::by_sync(",
            // The delete you chose in a conflict.
            "workspace.rs: 1 Gone::by_your_answer(",
            // A delete the server refused, or one under a new key.
            "workspace.rs: 2 Gone::by_sync(",
            // A record of the outbox under a new key or behind the ones that
            // can go out first, for the same domain.
            "workspace.rs: 2 Sealable::again(",
            // The one place for records, and your profile.
            "workspace.rs: 2 seal_payload(",
        ];
        assert_eq!(calls, expected);
    }
}
