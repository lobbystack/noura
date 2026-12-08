//! A note's save as phases: the events that move it and the effects the
//! app carries out for it, driven through `NoteSession`'s step without an
//! app, a workspace, a thread or a clock. Each write's result is the one
//! the workspace engine would give.

use std::time::{Duration, Instant};

use app_core::{
    ConflictChoice, NoteSession, PropertyValue, SAVE_PAUSE,
    note_save::{ReadFor, SaveEffect, SaveEvent, Write, Written},
};
use local_core::{
    ConflictResolution, CoreError, ErrorCategory, RawMarkdownRead, RawSaveInput, RawSaveResult,
};

const ID: &str = "01jbcdefghjkmnpqrstvwxyz0a";

const TICK: SaveEvent<'static> = SaveEvent::Tick { awaiting: false };

/// Long after any edit, when a save on the schedule is due.
const LATER: Duration = Duration::from_secs(60);

fn read(body: &str, revision: &str) -> RawMarkdownRead {
    RawMarkdownRead {
        relative_path: "Plan.md".to_owned(),
        body: body.to_owned(),
        revision: revision.to_owned(),
        uses_crlf: false,
        has_bom: false,
    }
}

/// `Plan.md` holding `body` at revision `r1`.
fn open(body: &str) -> NoteSession {
    NoteSession::from_read_for_testing("Plan.md", read(body, "r1"))
}

fn edited(version: usize, text: &str) -> SaveEvent<'_> {
    SaveEvent::Edited { version, text }
}

/// The text write `effects` holds, and nothing else.
fn text_write(effects: Vec<SaveEffect>) -> RawSaveInput {
    match <[SaveEffect; 1]>::try_from(effects) {
        Ok([SaveEffect::Write(Write::Text(input))]) => input,
        other => panic!("expected a text write, got {other:?}"),
    }
}

fn saved(body: &str, revision: &str) -> SaveEvent<'static> {
    SaveEvent::Written(Written::Text(Ok(RawSaveResult::Saved {
        current: read(body, revision),
        managed_object: None,
    })))
}

fn error(code: &str, category: ErrorCategory) -> CoreError {
    CoreError::new(code, category, "detail", "raw_markdown_save")
}

fn is_edited(effects: &[SaveEffect]) -> bool {
    matches!(effects, [SaveEffect::Edited])
}

fn reason(note: &NoteSession) -> &str {
    &note.save_problem().expect("a save problem").reason
}

#[test]
fn an_edit_schedules_a_save_that_writes_and_is_saved() {
    let start = Instant::now();
    let mut note = open("Body\n");
    assert!(!note.is_unsaved());
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    // Edited: the save waits for typing to pause.
    assert!(is_edited(
        &note.step_for_testing(edited(1, "Body\ntyped\n"), start)
    ));
    assert!(note.is_unsaved());
    assert_eq!(note.next_due_for_testing(false), Some(start + SAVE_PAUSE));
    assert!(
        note.step_for_testing(TICK, start + SAVE_PAUSE / 2)
            .is_empty()
    );

    // Due: the write carries the revision and text Noura read.
    let input = text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));
    assert_eq!(input.relative_path, "Plan.md");
    assert_eq!(input.base_revision, "r1");
    assert_eq!(input.base_body, "Body\n");
    assert_eq!(input.local_body, "Body\ntyped\n");

    // Writing: no other write starts, and nothing is due.
    assert!(note.is_saving());
    assert!(note.is_unsaved());
    assert_eq!(note.next_due_for_testing(false), None);
    assert!(
        note.step_for_testing(SaveEvent::StartWrite, start)
            .is_empty()
    );

    // Saved: the editor learns the file holds its text at version 1.
    let effects = note.step_for_testing(saved("Body\ntyped\n", "r2"), start + SAVE_PAUSE);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(!note.is_saving());
    assert!(!note.is_unsaved());
    assert!(note.save_problem().is_none());
    assert_eq!(note.revision(), "r2");
    let sync = note.take_sync_for_testing().expect("the editor catches up");
    assert_eq!(sync.saved, (1, "Body\ntyped\n".to_owned()));
    assert_eq!(sync.merged, None);
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());
}

#[test]
fn a_write_that_meets_an_outside_edit_goes_to_conflict_and_never_overwrites_it() {
    let start = Instant::now();
    let mut note = open("Line one\n");
    note.step_for_testing(edited(1, "Line one, mine\n"), start);
    text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));
    // Another app changed the same line before the write read the file.
    let effects = note.step_for_testing(
        SaveEvent::Written(Written::Text(Ok(RawSaveResult::Conflict {
            current: read("Line one, theirs\n", "r2"),
            managed_object: None,
        }))),
        start,
    );
    assert!(effects.is_empty(), "{effects:?}");
    let conflict = note.conflict().expect("a conflict");
    assert_eq!(conflict.file_text(), "Line one, theirs\n");
    assert!(conflict.is_reviewing());
    assert_eq!(reason(&note), "The file changed in another app.");
    assert_eq!(note.text(), "Line one, mine\n");
    assert!(note.is_unsaved());

    // Autosave waits for your choice, however long you type.
    assert!(is_edited(
        &note.step_for_testing(edited(2, "Line one, mine!\n"), start)
    ));
    assert_eq!(note.next_due_for_testing(false), None);
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    // Try again still writes, in case the file changed back, but against
    // the revision Noura read: the engine merges or finds the conflict
    // again, and never writes over the other app's edit.
    note.step_for_testing(SaveEvent::SaveSoon, start);
    let input = text_write(note.step_for_testing(SaveEvent::StartWrite, start));
    assert_eq!(input.base_revision, "r1");
    assert_eq!(input.base_body, "Line one\n");
    assert!(
        note.conflict().is_some(),
        "the review stays while it writes"
    );
    note.step_for_testing(
        SaveEvent::Written(Written::Text(Ok(RawSaveResult::Conflict {
            current: read("Line one, theirs\n", "r2"),
            managed_object: None,
        }))),
        start,
    );

    // Your version replaces only the file's version you saw.
    assert!(matches!(
        note.step_for_testing(SaveEvent::Choose(Some(ConflictChoice::Mine)), start)
            .as_slice(),
        [SaveEffect::Show]
    ));
    match note.step_for_testing(SaveEvent::Confirm, start).as_slice() {
        [SaveEffect::Resolve(ConflictChoice::Mine, input)] => {
            assert_eq!(input.current_revision, "r2");
            assert_eq!(input.local_body, "Line one, mine!\n");
            assert!(matches!(
                input.resolution,
                ConflictResolution::ReplaceExternal
            ));
        }
        other => panic!("expected a resolution, got {other:?}"),
    }
}

#[test]
fn a_failed_write_keeps_the_edits_and_try_again_writes_them() {
    let start = Instant::now();
    let mut note = open("Body\n");
    note.step_for_testing(edited(1, "Body\ntyped\n"), start);
    text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));
    let effects = note.step_for_testing(
        SaveEvent::Written(Written::Text(Err(error(
            "disk_full",
            ErrorCategory::Filesystem,
        )))),
        start + SAVE_PAUSE,
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(
        reason(&note),
        "The disk is full. Free some space and try again."
    );
    assert_eq!(note.text(), "Body\ntyped\n");
    assert!(note.is_unsaved());
    assert!(!note.is_saving());

    // Saves wait for the next edit or Try again.
    assert_eq!(note.next_due_for_testing(false), None);
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    // Try again writes the same edits, and the problem goes once they're
    // on disk.
    note.step_for_testing(SaveEvent::SaveSoon, start + LATER);
    let input = text_write(note.step_for_testing(TICK, start + LATER));
    assert_eq!(input.base_revision, "r1");
    assert_eq!(input.local_body, "Body\ntyped\n");
    assert_eq!(
        reason(&note),
        "The disk is full. Free some space and try again.",
        "the problem shows until a save succeeds"
    );
    note.step_for_testing(saved("Body\ntyped\n", "r2"), start + LATER);
    assert!(note.save_problem().is_none());
    assert!(!note.is_unsaved());
}

#[test]
fn an_edit_after_a_failed_write_lets_saves_run_again() {
    let start = Instant::now();
    let mut note = open("Body\n");
    note.step_for_testing(edited(1, "Body\none\n"), start);
    text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));
    note.step_for_testing(
        SaveEvent::Written(Written::Text(Err(error(
            "filesystem_error",
            ErrorCategory::Permission,
        )))),
        start + SAVE_PAUSE,
    );
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    let typed = start + LATER;
    note.step_for_testing(edited(2, "Body\none\ntwo\n"), typed);
    assert!(note.next_due_for_testing(false).is_some());
    let input = text_write(note.step_for_testing(TICK, typed + SAVE_PAUSE));
    assert_eq!(input.local_body, "Body\none\ntwo\n");
}

#[test]
fn a_note_whose_file_goes_away_while_it_writes_keeps_its_text_and_restores() {
    let start = Instant::now();
    let mut note = open("Body\n");
    note.step_for_testing(edited(1, "Body\ntyped\n"), start);
    text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));

    // The files change while the write runs: the note looks once it's in.
    assert!(
        note.step_for_testing(SaveEvent::FilesChanged, start)
            .is_empty()
    );
    let effects = note.step_for_testing(
        SaveEvent::Written(Written::Text(Err(error(
            "raw_markdown_missing",
            ErrorCategory::Validation,
        )))),
        start + SAVE_PAUSE,
    );
    assert!(matches!(effects.as_slice(), [SaveEffect::LookAgain]));
    assert!(note.is_deleted());
    assert_eq!(
        reason(&note),
        "The file was moved or deleted outside Noura."
    );
    assert_eq!(note.text(), "Body\ntyped\n");
    assert!(note.is_unsaved());

    // Autosave waits for Restore.
    assert_eq!(note.next_due_for_testing(false), None);
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    // The look finds the file still gone.
    let effects = note.step_for_testing(SaveEvent::FilesChanged, start);
    assert!(matches!(
        effects.as_slice(),
        [SaveEffect::Read(ReadFor::Check)]
    ));
    let missing = Err(error("raw_markdown_missing", ErrorCategory::Validation));
    assert!(
        note.step_for_testing(SaveEvent::Read(ReadFor::Check, missing), start)
            .is_empty()
    );
    assert!(note.is_deleted());

    // Restore writes the note's text back where its file was.
    match note.step_for_testing(SaveEvent::Restore, start).as_slice() {
        [SaveEffect::Restore(input)] => {
            assert_eq!(input.relative_path, "Plan.md");
            assert_eq!(input.body, "Body\ntyped\n");
        }
        other => panic!("expected a restore, got {other:?}"),
    }
    let effects =
        note.step_for_testing(SaveEvent::Restored(Ok(read("Body\ntyped\n", "r2"))), start);
    assert!(matches!(effects.as_slice(), [SaveEffect::Restored]));
    assert!(!note.is_deleted());
    assert!(!note.is_unsaved());
    assert!(note.save_problem().is_none());
    assert_eq!(note.revision(), "r2");
}

#[test]
fn a_gone_file_that_comes_back_saves_at_once() {
    let start = Instant::now();
    let mut note = open("Body\n");
    note.step_for_testing(edited(1, "Body\ntyped\n"), start);
    assert!(matches!(
        note.step_for_testing(SaveEvent::FilesChanged, start)
            .as_slice(),
        [SaveEffect::Read(ReadFor::Check)]
    ));
    let missing = Err(error("raw_markdown_missing", ErrorCategory::Validation));
    let effects = note.step_for_testing(SaveEvent::Read(ReadFor::Check, missing), start);
    assert!(matches!(effects.as_slice(), [SaveEffect::Show]));
    assert!(note.is_deleted());
    assert_eq!(
        note.step_for_testing(SaveEvent::Restore, start).len(),
        1,
        "a gone note offers Restore"
    );

    let back = Ok(read("Body\n", "r1"));
    let effects = note.step_for_testing(SaveEvent::Read(ReadFor::Check, back), start);
    assert!(matches!(effects.as_slice(), [SaveEffect::StartWrite]));
    assert!(!note.is_deleted());
    assert!(note.save_problem().is_none());
    assert!(
        note.step_for_testing(SaveEvent::Restore, start).is_empty(),
        "nothing to restore once the file is back"
    );
    let input = text_write(note.step_for_testing(SaveEvent::StartWrite, start));
    assert_eq!(input.local_body, "Body\ntyped\n");
}

#[test]
fn an_edit_during_a_write_schedules_another_save_after_it() {
    let start = Instant::now();
    let mut note = open("Body\n");
    note.step_for_testing(edited(1, "Body\none\n"), start);
    let first = text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));
    assert_eq!(first.local_body, "Body\none\n");

    let typed = start + SAVE_PAUSE + Duration::from_millis(100);
    assert!(is_edited(
        &note.step_for_testing(edited(2, "Body\none\ntwo\n"), typed)
    ));
    assert!(
        note.step_for_testing(TICK, typed + LATER).is_empty(),
        "one write at a time"
    );

    let effects = note.step_for_testing(saved("Body\none\n", "r2"), typed);
    assert!(effects.is_empty(), "{effects:?}");
    let sync = note.take_sync_for_testing().expect("the editor catches up");
    assert_eq!(sync.saved, (1, "Body\none\n".to_owned()));
    assert!(note.is_unsaved());
    assert!(!note.is_saving());
    assert_eq!(note.next_due_for_testing(false), Some(typed + SAVE_PAUSE));

    // The edit's own save starts from what the first one wrote.
    let second = text_write(note.step_for_testing(TICK, typed + SAVE_PAUSE));
    assert_eq!(second.base_revision, "r2");
    assert_eq!(second.base_body, "Body\none\n");
    assert_eq!(second.local_body, "Body\none\ntwo\n");
}

#[test]
fn a_property_edit_waits_after_an_outside_edit_of_the_same_property() {
    let start = Instant::now();
    let file =
        |status: &str| format!("---\nid: note_{ID}\ntype: note\nstatus: {status}\n---\nBody\n");
    let mut note = open(&file("draft"));
    let status = |note: &NoteSession| {
        note.properties()
            .expect("a managed note")
            .into_iter()
            .find(|property| property.key == "status")
            .expect("a status")
            .value
    };

    // Only a property the panel edits in place queues.
    for key in ["id", "missing"] {
        let effects = note.step_for_testing(
            SaveEvent::PropertyEdited {
                key,
                value: serde_json::json!("done"),
            },
            start,
        );
        assert!(effects.is_empty(), "{key}: {effects:?}");
    }
    assert!(!note.is_unsaved());

    let done = || SaveEvent::PropertyEdited {
        key: "status",
        value: serde_json::json!("done"),
    };
    assert!(is_edited(&note.step_for_testing(done(), start)));
    assert!(note.is_unsaved());
    assert_eq!(status(&note), PropertyValue::Text("done".to_owned()));

    // A property edit is due at once, and goes in only while the file
    // still holds the value the panel showed.
    let check = |effects: Vec<SaveEffect>| match <[SaveEffect; 1]>::try_from(effects) {
        Ok(
            [
                SaveEffect::Write(Write::Properties {
                    before,
                    patch,
                    count,
                    ..
                }),
            ],
        ) => {
            assert_eq!(before["status"], Some(serde_json::json!("draft")));
            assert_eq!(patch.properties["status"], serde_json::json!("done"));
            assert_eq!(count, 1);
        }
        other => panic!("expected a property write, got {other:?}"),
    };
    check(note.step_for_testing(TICK, start));

    // Another program changed the same property first: the edit waits,
    // and the panel still shows it.
    let effects = note.step_for_testing(
        SaveEvent::Written(Written::PropertyChanged("status".to_owned())),
        start,
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(
        reason(&note),
        "Another program changed \u{201c}status\u{201d} while you were editing it."
    );
    assert!(note.is_unsaved());
    assert_eq!(status(&note), PropertyValue::Text("done".to_owned()));
    assert!(note.step_for_testing(TICK, start + LATER).is_empty());

    // Try again writes it once more, over the same value.
    note.step_for_testing(SaveEvent::SaveSoon, start + LATER);
    check(note.step_for_testing(TICK, start + LATER));
    let effects = note.step_for_testing(
        SaveEvent::Written(Written::Properties(Ok((1, read(&file("done"), "r2"))))),
        start + LATER,
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert!(!note.is_unsaved());
    assert!(note.save_problem().is_none());
    assert_eq!(status(&note), PropertyValue::Text("done".to_owned()));
}

#[test]
fn discarding_drops_the_edits_and_the_conflict() {
    let start = Instant::now();
    let mut note = open("Line one\n");
    note.step_for_testing(edited(1, "Line one, mine\n"), start);
    text_write(note.step_for_testing(TICK, start + SAVE_PAUSE));

    // Discard waits for a running write, which lands after it.
    note.step_for_testing(SaveEvent::Discard, start);
    assert!(note.is_saving());
    assert_eq!(note.text(), "Line one, mine\n");

    note.step_for_testing(
        SaveEvent::Written(Written::Text(Ok(RawSaveResult::Conflict {
            current: read("Line one, theirs\n", "r2"),
            managed_object: None,
        }))),
        start,
    );
    assert!(note.conflict().is_some());
    note.step_for_testing(SaveEvent::Discard, start);
    assert!(note.conflict().is_none());
    assert!(note.save_problem().is_none());
    assert!(!note.is_unsaved());
    assert_eq!(note.text(), "Line one, theirs\n");
    assert_eq!(note.revision(), "r2");
}
