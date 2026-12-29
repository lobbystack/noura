use std::{collections::BTreeMap, time::Duration};

use local_core::{
    AppendChatContextSummaryInput, AppendChatToolResultInput, AppendChatUserMessageInput,
    BeginChatAssistantInput, BeginChatToolCallInput, ChangeChatRetentionInput, ChatMessageStatus,
    ChatRetention, ConflictResolution, CreateChatInput, CreateObjectInput,
    FinishChatAssistantInput, FinishChatToolCallInput, IndexStatus, ManifestUpdateInput,
    ObjectFilter, ObjectPatch, ParseStatus, ParsedMarkdown, PropertyValue, RawConflictResolveInput,
    RawRestoreInput, RawSaveInput, RawSaveResult, RenameChatInput, SearchInput,
    WORKSPACE_MANIFEST_PATH, WatchFault, WorkspaceEngine, WorkspaceEntryKind, WorkspaceManifest,
    new_object_id, parse_markdown,
};
use tempfile::tempdir;

fn engine() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    (workspace, app_data, engine)
}

fn replace_frontmatter_timestamp(path: &std::path::Path, field: &str, value: &str) {
    let bytes = std::fs::read_to_string(path).unwrap();
    let mut replaced = false;
    let rewritten = bytes
        .lines()
        .map(|line| {
            if line.starts_with(&format!("{field}: ")) {
                replaced = true;
                format!("{field}: {value}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(replaced, "{field} frontmatter field must be present");
    std::fs::write(path, format!("{rewritten}\n")).unwrap();
}

#[test]
fn chats_are_canonical_revision_checked_and_rebuildable() {
    let (workspace, app_data, engine) = engine();
    let created = engine
        .create_chat(CreateChatInput {
            title: "Release planning".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    assert!(
        created
            .value
            .relative_path
            .starts_with("Chats/release-planning--")
    );
    assert!(created.value.relative_path.ends_with("/chat.md"));

    let user = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            content: "What changed?".into(),
            expected_chat_revision: created.revision,
        })
        .unwrap();
    assert!(user.value.relative_path.contains("/messages/"));
    assert!(
        user.value
            .relative_path
            .ends_with(&format!("{}.md", user.value.id))
    );
    let after_user = engine.read_chat(&created.value.id).unwrap();

    let assistant = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            provider_id: "openai".into(),
            model_id: "gpt-5.6".into(),
            expected_chat_revision: after_user.chat.revision,
        })
        .unwrap();
    let after_begin = engine.read_chat(&created.value.id).unwrap();
    let _assistant = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: created.value.id.clone(),
            message_id: assistant.value.id,
            content: "The release is ready.".into(),
            status: ChatMessageStatus::Completed,
            error_code: None,
            expected_chat_revision: after_begin.chat.revision,
            expected_message_revision: assistant.revision,
        })
        .unwrap();
    let after_assistant = engine.read_chat(&created.value.id).unwrap();

    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            tool_call_id: "call_release".into(),
            tool_name: "workspace.search".into(),
            content: "{\"query\":\"release\"}".into(),
            expected_chat_revision: after_assistant.chat.revision,
        })
        .unwrap();
    let after_tool_begin = engine.read_chat(&created.value.id).unwrap();
    engine
        .finish_chat_tool_call(FinishChatToolCallInput {
            chat_id: created.value.id.clone(),
            message_id: tool_call.value.id.clone(),
            content: r#"{"status":"invoked"}"#.into(),
            status: ChatMessageStatus::Completed,
            error_code: None,
            expected_chat_revision: after_tool_begin.chat.revision,
            expected_message_revision: tool_call.revision,
        })
        .unwrap();
    let after_tool_call = engine.read_chat(&created.value.id).unwrap();
    engine
        .append_chat_tool_result(AppendChatToolResultInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            tool_call_id: "call_release".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"result":"Found release notes"}"#.into(),
            expected_chat_revision: after_tool_call.chat.revision,
        })
        .unwrap();
    let after_tool_result = engine.read_chat(&created.value.id).unwrap();
    engine
        .append_chat_context_summary(AppendChatContextSummaryInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            content: "The release discussion is ready to continue.".into(),
            summarizes_through_message_id: tool_call.value.id.clone(),
            expected_chat_revision: after_tool_result.chat.revision,
        })
        .unwrap();
    let read = engine.read_chat(&created.value.id).unwrap();
    assert_eq!(read.messages.len(), 5);
    assert_eq!(read.messages[0].content, "What changed?");
    assert_eq!(read.messages[1].content, "The release is ready.");
    assert!(
        read.messages
            .iter()
            .all(|message| message.status == ChatMessageStatus::Completed)
    );

    let stale = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_release".into(),
            content: "stale".into(),
            expected_chat_revision: created.value.revision,
        })
        .unwrap_err();
    assert_eq!(stale.code, "revision_conflict");

    let index_path = engine.index_path().to_owned();
    drop(engine);
    std::fs::remove_file(index_path).unwrap();
    let rebuilt = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
    let rebuilt_read = rebuilt.read_chat(&created.value.id).unwrap();
    assert_eq!(rebuilt_read.messages.len(), 5);
    assert_eq!(
        rebuilt_read.messages[4].content,
        "The release discussion is ready to continue."
    );
}

#[test]
fn chat_mutation_intents_recover_each_write_failure_across_restart_and_rebuild() {
    for target in ["message", "chat"] {
        let (workspace, app_data, engine) = engine();
        let created = engine
            .create_chat(CreateChatInput {
                title: format!("Recover {target}"),
                retention: None,
                retention_days: None,
            })
            .unwrap();
        let mut events = engine.subscribe();
        engine.fail_chat_mutation_write_for_testing(target, 1);
        let error = engine
            .append_chat_user_message(AppendChatUserMessageInput {
                epoch: None,
                chat_id: created.value.id.clone(),
                run_id: "run_recovery".into(),
                content: format!("recover after {target} write failure"),
                expected_chat_revision: created.revision.clone(),
            })
            .unwrap_err();
        assert_eq!(error.code, "chat_mutation_write_failed");
        assert!(
            events.try_recv().is_err(),
            "failed commits must not emit chat events"
        );

        let index_path = engine.index_path().to_owned();
        drop(engine);
        std::fs::remove_file(index_path).unwrap();
        let reopened =
            WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
        let recovered = reopened.read_chat(&created.value.id).unwrap();
        assert_eq!(
            recovered.messages.len(),
            1,
            "failed {target} write was not recovered"
        );
        assert_eq!(
            recovered.messages[0].content,
            format!("recover after {target} write failure")
        );
        assert!(
            !workspace.path().join(".noura/chat-mutations").exists()
                || workspace
                    .path()
                    .join(".noura/chat-mutations")
                    .read_dir()
                    .unwrap()
                    .next()
                    .is_none()
        );

        let stale = reopened
            .append_chat_user_message(AppendChatUserMessageInput {
                epoch: None,
                chat_id: created.value.id.clone(),
                run_id: "run_stale".into(),
                content: "must not replay as a new message".into(),
                expected_chat_revision: created.revision.clone(),
            })
            .unwrap_err();
        assert_eq!(stale.code, "revision_conflict");
    }
}

#[test]
fn a_chat_change_a_failed_write_cut_off_shows_on_the_read_that_completes_it() {
    let (_workspace, _app_data, engine) = engine();
    let created = engine
        .create_chat(CreateChatInput {
            title: "Complete in session".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    engine.fail_chat_mutation_write_for_testing("chat", 1);
    let error = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: created.value.id.clone(),
            run_id: "run_session".into(),
            content: "written before the chat file failed".into(),
            expected_chat_revision: created.revision,
        })
        .unwrap_err();
    assert_eq!(error.code, "chat_mutation_write_failed");

    // The same engine, with no walk in between: the read finishes the
    // change and lists the message the index never recorded.
    let read = engine.read_chat(&created.value.id).unwrap();
    assert_eq!(read.messages.len(), 1);
    assert_eq!(
        read.messages[0].content,
        "written before the chat file failed"
    );
}

#[test]
fn chat_retention_changes_are_revision_checked_and_durable() {
    let (workspace, _app_data, engine) = engine();
    let created = engine
        .create_chat(CreateChatInput {
            title: "Retention".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let mut events = engine.subscribe();
    let changed = engine
        .change_chat_retention(ChangeChatRetentionInput {
            chat_id: created.value.id.clone(),
            retention: ChatRetention::Ephemeral,
            retention_days: Some(30),
            expected_chat_revision: created.revision.clone(),
        })
        .unwrap();
    assert_eq!(changed.value.retention, ChatRetention::Ephemeral);
    assert_eq!(changed.value.retention_days, Some(30));
    assert_ne!(changed.revision, created.revision);
    assert_eq!(
        events.try_recv().unwrap().event_type,
        "chat:retention-changed"
    );

    let bytes = std::fs::read(workspace.path().join(&changed.value.relative_path)).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.contains("retention: ephemeral\nretention_days: 30\n"));

    let invalid = engine
        .change_chat_retention(ChangeChatRetentionInput {
            chat_id: changed.value.id.clone(),
            retention: ChatRetention::Ephemeral,
            retention_days: None,
            expected_chat_revision: changed.revision.clone(),
        })
        .unwrap_err();
    assert_eq!(invalid.code, "invalid_chat_markdown");

    let permanent = engine
        .change_chat_retention(ChangeChatRetentionInput {
            chat_id: changed.value.id.clone(),
            retention: ChatRetention::Permanent,
            retention_days: None,
            expected_chat_revision: changed.revision,
        })
        .unwrap();
    assert_eq!(permanent.value.retention, ChatRetention::Permanent);
    assert_eq!(permanent.value.retention_days, None);

    let stale = engine
        .change_chat_retention(ChangeChatRetentionInput {
            chat_id: created.value.id,
            retention: ChatRetention::Permanent,
            retention_days: None,
            expected_chat_revision: created.revision,
        })
        .unwrap_err();
    assert_eq!(stale.code, "revision_conflict");
}

#[test]
fn chat_rename_preserves_path_and_is_revision_checked_and_durable() {
    let (workspace, _app_data, engine) = engine();
    let created = engine
        .create_chat(CreateChatInput {
            title: "Initial title".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let path = created.value.relative_path.clone();
    let mut events = engine.subscribe();

    let renamed = engine
        .rename_chat(RenameChatInput {
            chat_id: created.value.id.clone(),
            title: "  Renamed chat  ".into(),
            expected_chat_revision: created.revision.clone(),
        })
        .unwrap();
    assert_eq!(renamed.value.title, "Renamed chat");
    assert_eq!(renamed.value.relative_path, path);
    assert_ne!(renamed.revision, created.revision);
    assert_eq!(events.try_recv().unwrap().event_type, "chat:renamed");

    let bytes = std::fs::read(workspace.path().join(&renamed.value.relative_path)).unwrap();
    assert!(
        std::str::from_utf8(&bytes)
            .unwrap()
            .contains("title: Renamed chat\n")
    );

    let invalid = engine
        .rename_chat(RenameChatInput {
            chat_id: renamed.value.id.clone(),
            title: "Renamed\nchat".into(),
            expected_chat_revision: renamed.revision.clone(),
        })
        .unwrap_err();
    assert_eq!(invalid.code, "chat_title_required");

    let stale = engine
        .rename_chat(RenameChatInput {
            chat_id: renamed.value.id,
            title: "Stale title".into(),
            expected_chat_revision: created.revision,
        })
        .unwrap_err();
    assert_eq!(stale.code, "revision_conflict");
}

#[test]
fn chat_finishes_persist_terminal_statuses_and_partial_content() {
    let (_workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Terminal states".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let cancelled = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_terminal".into(),
            provider_id: "openai".into(),
            model_id: "gpt-5.6".into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    let after_cancelled_begin = engine.read_chat(&chat.value.id).unwrap();
    let cancelled = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: chat.value.id.clone(),
            message_id: cancelled.value.id,
            content: "Partial response".into(),
            status: ChatMessageStatus::Cancelled,
            error_code: None,
            expected_chat_revision: after_cancelled_begin.chat.revision,
            expected_message_revision: cancelled.revision,
        })
        .unwrap();
    assert_eq!(cancelled.value.status, ChatMessageStatus::Cancelled);
    assert_eq!(cancelled.value.content, "Partial response");
    let after_cancelled = engine.read_chat(&chat.value.id).unwrap();

    let invalid_cancelled = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_terminal".into(),
            provider_id: "openai".into(),
            model_id: "gpt-5.6".into(),
            expected_chat_revision: after_cancelled.chat.revision.clone(),
        })
        .unwrap();
    let after_invalid_cancelled_begin = engine.read_chat(&chat.value.id).unwrap();
    let invalid_cancelled = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: chat.value.id.clone(),
            message_id: invalid_cancelled.value.id,
            content: "Partial response".into(),
            status: ChatMessageStatus::Cancelled,
            error_code: Some("cancelled".into()),
            expected_chat_revision: after_invalid_cancelled_begin.chat.revision,
            expected_message_revision: invalid_cancelled.revision,
        })
        .unwrap_err();
    assert_eq!(invalid_cancelled.code, "invalid_chat_markdown");
    let after_cancelled = engine.read_chat(&chat.value.id).unwrap();

    let failed = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_terminal".into(),
            provider_id: "openai".into(),
            model_id: "gpt-5.6".into(),
            expected_chat_revision: after_cancelled.chat.revision,
        })
        .unwrap();
    let after_failed_begin = engine.read_chat(&chat.value.id).unwrap();
    let unsafe_error = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: chat.value.id.clone(),
            message_id: failed.value.id.clone(),
            content: "Provider stopped after partial text".into(),
            status: ChatMessageStatus::Failed,
            error_code: Some("provider failure".into()),
            expected_chat_revision: after_failed_begin.chat.revision.clone(),
            expected_message_revision: failed.revision.clone(),
        })
        .unwrap_err();
    assert_eq!(unsafe_error.code, "invalid_chat_markdown");
    let failed = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: chat.value.id.clone(),
            message_id: failed.value.id,
            content: "Provider stopped after partial text".into(),
            status: ChatMessageStatus::Failed,
            error_code: Some("provider_unavailable".into()),
            expected_chat_revision: after_failed_begin.chat.revision,
            expected_message_revision: failed.revision,
        })
        .unwrap();
    assert_eq!(failed.value.status, ChatMessageStatus::Failed);
    assert_eq!(
        failed.value.error_code.as_deref(),
        Some("provider_unavailable")
    );
    let after_failed = engine.read_chat(&chat.value.id).unwrap();

    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_terminal".into(),
            tool_call_id: "call_terminal".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"query":"terminal"}"#.into(),
            expected_chat_revision: after_failed.chat.revision,
        })
        .unwrap();
    let after_tool_begin = engine.read_chat(&chat.value.id).unwrap();
    let non_terminal = engine
        .finish_chat_tool_call(FinishChatToolCallInput {
            chat_id: chat.value.id.clone(),
            message_id: tool_call.value.id.clone(),
            content: r#"{"retry":true}"#.into(),
            status: ChatMessageStatus::InProgress,
            error_code: None,
            expected_chat_revision: after_tool_begin.chat.revision.clone(),
            expected_message_revision: tool_call.revision.clone(),
        })
        .unwrap_err();
    assert_eq!(non_terminal.code, "chat_message_not_terminal");
    let tool_call = engine
        .finish_chat_tool_call(FinishChatToolCallInput {
            chat_id: chat.value.id,
            message_id: tool_call.value.id,
            content: r#"{"cancelled":true}"#.into(),
            status: ChatMessageStatus::Interrupted,
            error_code: Some("plugin-disabled".into()),
            expected_chat_revision: after_tool_begin.chat.revision,
            expected_message_revision: tool_call.revision,
        })
        .unwrap();
    assert_eq!(tool_call.value.status, ChatMessageStatus::Interrupted);
    assert_eq!(
        tool_call.value.error_code.as_deref(),
        Some("plugin-disabled")
    );
}

#[test]
fn chat_recovery_marks_interrupted_messages_and_retention_trashes_only_safe_directories() {
    let (workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Recovery".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap()
        .value;
    let pending = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: chat.id.clone(),
            run_id: "run_recovery".into(),
            provider_id: "openai".into(),
            model_id: "gpt-5.6".into(),
            expected_chat_revision: chat.revision.clone(),
        })
        .unwrap();
    let recovered = engine.recover_interrupted_chat(&chat.id).unwrap();
    assert_eq!(recovered.messages.len(), 1);
    assert_eq!(recovered.messages[0].id, pending.value.id);
    assert_eq!(recovered.messages[0].status, ChatMessageStatus::Interrupted);

    let retained = engine
        .create_chat(CreateChatInput {
            title: "Keep unknown files".into(),
            retention: Some(ChatRetention::Ephemeral),
            retention_days: Some(30),
        })
        .unwrap()
        .value;
    let retained_dir = workspace
        .path()
        .join(&retained.relative_path)
        .parent()
        .unwrap()
        .to_owned();
    std::fs::write(retained_dir.join("manual.txt"), "do not move").unwrap();
    assert!(
        engine
            .expire_chats("2031-01-01T00:00:00Z")
            .unwrap()
            .is_empty()
    );
    assert!(retained_dir.exists());

    let expiring = engine
        .create_chat(CreateChatInput {
            title: "Expire safely".into(),
            retention: Some(ChatRetention::Ephemeral),
            retention_days: Some(30),
        })
        .unwrap()
        .value;
    let expired = engine.expire_chats("2031-01-01T00:00:00Z").unwrap();
    assert_eq!(expired, vec![expiring.id]);
    assert!(!workspace.path().join(expiring.relative_path).exists());
    assert!(
        workspace
            .path()
            .join(".noura/trash")
            .read_dir()
            .unwrap()
            .next()
            .is_some()
    );
}

#[test]
fn chat_recovery_completes_tool_calls_with_matching_durable_results() {
    let (workspace, app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Recovery tool result".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_recovery".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"query":"status"}"#.into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    let after_call = engine.read_chat(&chat.value.id).unwrap();
    let tool_result = engine
        .append_chat_tool_result(AppendChatToolResultInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_recovery".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"matches":1}"#.into(),
            expected_chat_revision: after_call.chat.revision,
        })
        .unwrap();

    drop(engine);
    let reopened = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
    let recovered = reopened.recover_interrupted_chat(&chat.value.id).unwrap();
    let recovered_call = recovered
        .messages
        .iter()
        .find(|message| message.id == tool_call.value.id)
        .unwrap();
    assert_eq!(recovered_call.status, ChatMessageStatus::Completed);
    assert_eq!(recovered_call.content, r#"{"query":"status"}"#);
    assert!(recovered.messages.iter().any(|message| {
        message.id == tool_result.value.id && message.status == ChatMessageStatus::Completed
    }));
}

#[test]
fn chat_recovery_interrupts_tool_calls_without_matching_durable_results() {
    let (_workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Unmatched recovery result".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_pending".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"query":"status"}"#.into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    let after_call = engine.read_chat(&chat.value.id).unwrap();
    engine
        .append_chat_tool_result(AppendChatToolResultInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_other".into(),
            tool_call_id: "call_pending".into(),
            tool_name: "workspace.list".into(),
            content: r#"{"entries":[]}"#.into(),
            expected_chat_revision: after_call.chat.revision,
        })
        .unwrap();

    let recovered = engine.recover_interrupted_chat(&chat.value.id).unwrap();
    assert_eq!(
        recovered
            .messages
            .iter()
            .find(|message| message.id == tool_call.value.id)
            .unwrap()
            .status,
        ChatMessageStatus::Interrupted
    );
}

#[test]
fn chat_recovery_completes_a_tool_call_whose_result_the_index_has_not_seen() {
    let (workspace, _app_data, engine) = engine();
    // No watcher report marks the index stale, as while another thread's
    // walk or replay has yet to reach the result.
    engine.force_watch_fault(WatchFault::Silent);
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Unindexed result".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_recovery".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"query":"status"}"#.into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    let after_call = engine.read_chat(&chat.value.id).unwrap();
    let tool_result = engine
        .append_chat_tool_result(AppendChatToolResultInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_recovery".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"matches":1}"#.into(),
            expected_chat_revision: after_call.chat.revision,
        })
        .unwrap();
    let path = workspace.path().join(&tool_result.value.relative_path);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    engine.reconcile().unwrap();
    std::fs::write(&path, bytes).unwrap();
    let stale = engine.read_chat(&chat.value.id).unwrap();
    assert!(
        !stale
            .messages
            .iter()
            .any(|message| message.id == tool_result.value.id)
    );

    let recovered = engine.recover_interrupted_chat(&chat.value.id).unwrap();
    let recovered_call = recovered
        .messages
        .iter()
        .find(|message| message.id == tool_call.value.id)
        .unwrap();
    assert_eq!(recovered_call.status, ChatMessageStatus::Completed);
    assert!(
        recovered
            .messages
            .iter()
            .any(|message| message.id == tool_result.value.id)
    );
}

#[test]
fn chat_recovery_interrupts_a_tool_call_whose_result_another_run_wrote() {
    let (_workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Another run's result".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let tool_call = engine
        .begin_chat_tool_call(BeginChatToolCallInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_recovery".into(),
            tool_call_id: "call_pending".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"query":"status"}"#.into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    let after_call = engine.read_chat(&chat.value.id).unwrap();
    // The same call ID and tool name, from another run.
    engine
        .append_chat_tool_result(AppendChatToolResultInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_other".into(),
            tool_call_id: "call_pending".into(),
            tool_name: "workspace.search".into(),
            content: r#"{"matches":1}"#.into(),
            expected_chat_revision: after_call.chat.revision,
        })
        .unwrap();

    let recovered = engine.recover_interrupted_chat(&chat.value.id).unwrap();
    assert_eq!(
        recovered
            .messages
            .iter()
            .find(|message| message.id == tool_call.value.id)
            .unwrap()
            .status,
        ChatMessageStatus::Interrupted
    );
}

#[test]
fn a_chat_message_the_index_missed_shows_on_the_next_read_once_the_index_takes_writes() {
    let (workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Index refuses".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let index = rusqlite::Connection::open(engine.index_path()).unwrap();
    index
        .execute_batch(
            "CREATE TRIGGER refuse_insert BEFORE INSERT ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;
             CREATE TRIGGER refuse_update BEFORE UPDATE ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;",
        )
        .unwrap();

    // The message reaches its file though the index can't record it.
    let appended = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_refused".into(),
            content: "Written past the index".into(),
            expected_chat_revision: chat.revision,
        })
        .unwrap();
    assert!(matches!(appended.index_status, IndexStatus::RepairPending));
    assert!(
        std::fs::read_to_string(workspace.path().join(&appended.value.relative_path))
            .unwrap()
            .contains("Written past the index")
    );
    // The index is stale now, so a read walks the workspace, and fails
    // while the index still refuses what the walk found.
    assert_eq!(
        engine.read_chat(&chat.value.id).unwrap_err().code,
        "index_error"
    );

    index
        .execute_batch("DROP TRIGGER refuse_insert; DROP TRIGGER refuse_update;")
        .unwrap();
    let read = engine.read_chat(&chat.value.id).unwrap();
    assert_eq!(read.chat.revision, appended.chat_revision.unwrap());
    assert!(
        read.messages
            .iter()
            .any(|message| message.id == appended.value.id
                && message.content == "Written past the index")
    );
}

#[test]
fn an_object_the_index_missed_shows_on_the_next_read_once_the_index_takes_writes() {
    let (workspace, _app_data, engine) = engine();
    // No watcher report marks the index stale: only the failed write can.
    engine.force_watch_fault(WatchFault::Silent);
    let index = rusqlite::Connection::open(engine.index_path()).unwrap();
    index
        .execute_batch(
            "CREATE TRIGGER refuse_insert BEFORE INSERT ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;
             CREATE TRIGGER refuse_update BEFORE UPDATE ON files \
               BEGIN SELECT RAISE(ABORT, 'the index refuses writes'); END;",
        )
        .unwrap();

    let created = engine
        .create_object(CreateObjectInput {
            object_type: "task".into(),
            title: "Weed".into(),
            body: String::new(),
            relative_path: None,
            properties: BTreeMap::new(),
        })
        .unwrap();
    assert!(matches!(created.index_status, IndexStatus::RepairPending));
    assert!(
        workspace
            .path()
            .join(&created.value.relative_path)
            .is_file()
    );

    index
        .execute_batch("DROP TRIGGER refuse_insert; DROP TRIGGER refuse_update;")
        .unwrap();
    let listed = engine.list_objects("task").unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|object| object.id.as_str())
            .collect::<Vec<_>>(),
        [created.value.id.as_str()]
    );
}

/// A task in `relative`, with `body`.
fn task_at(engine: &WorkspaceEngine, relative: &str, body: &str) -> local_core::WorkspaceObject {
    engine
        .create_object(CreateObjectInput {
            object_type: "task".into(),
            title: relative
                .rsplit('/')
                .next()
                .unwrap()
                .trim_end_matches(".md")
                .into(),
            body: body.into(),
            relative_path: Some(relative.into()),
            properties: BTreeMap::new(),
        })
        .unwrap()
        .value
}

/// Ticking one task off reads that task's file and no other. An edit the
/// watcher hasn't reported still lists, from the one file it changed.
#[test]
fn listing_after_a_change_reads_only_the_changed_files() {
    let (_workspace, _app_data, engine) = engine();
    engine.force_watch_fault(WatchFault::Silent);
    let tasks: Vec<_> = (0..40)
        .map(|index| task_at(&engine, &format!("Tasks/{index}.md"), "Before"))
        .collect();
    engine.list_objects("task").unwrap();

    let before = engine.work_counts();
    engine
        .update_object(
            &tasks[7].id,
            ObjectPatch {
                title: None,
                body: None,
                properties: BTreeMap::from([("status".into(), "done".into())]),
                remove_properties: Vec::new(),
                expected_revision: tasks[7].revision.clone(),
            },
        )
        .unwrap();
    let listed = engine.list_objects("task").unwrap();
    let ticked = listed.iter().find(|task| task.id == tasks[7].id).unwrap();
    assert_eq!(ticked.properties["status"], "done");
    assert_eq!(engine.work_counts().since(before), Default::default());

    let path = engine.root().join("Tasks/9.md");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("Before", "Beyond")).unwrap();
    let before = engine.work_counts();
    let listed = engine.list_objects("task").unwrap();
    assert_eq!(listed.len(), 40);
    let edited = listed.iter().find(|task| task.id == tasks[9].id).unwrap();
    assert_eq!(edited.body.trim(), "Beyond");
    let cost = engine.work_counts().since(before);
    assert_eq!((cost.walks, cost.objects_listed), (0, 1));
}

/// Before text goes to a plugin, Noura looks at the files behind it. That
/// finds what another app wrote, moved or deleted before the watcher tells,
/// and looks at no other file while nothing changed.
#[test]
fn a_look_at_some_files_finds_what_the_watcher_hasnt_reported() {
    let (_workspace, _app_data, engine) = engine();
    engine.force_watch_fault(WatchFault::Silent);
    let task = task_at(&engine, "Tasks/Weed.md", "Before");
    task_at(&engine, "Tasks/Water.md", "Before");
    let root = engine.root();
    let listed = |id: &str| {
        let listing = engine.current_entries().unwrap();
        let entry = listing
            .entries
            .iter()
            .find(|entry| entry.object_id.as_deref() == Some(id));
        entry.map(|entry| (entry.relative_path.clone(), entry.revision.clone()))
    };
    let first = listed(&task.id).unwrap();
    let paths = ["Tasks/Weed.md".to_owned(), "Tasks/Never.md".to_owned()];

    let (before, version) = (engine.work_counts(), engine.files_version());
    engine.look_at(&paths).unwrap();
    assert_eq!(engine.work_counts().since(before), Default::default());
    assert_eq!(engine.files_version(), version);

    let text = std::fs::read_to_string(root.join("Tasks/Weed.md")).unwrap();
    std::fs::write(root.join("Tasks/Weed.md"), text.replace("Before", "Beyond")).unwrap();
    assert_eq!(listed(&task.id).unwrap(), first);
    engine.look_at(&paths).unwrap();
    assert_ne!(listed(&task.id).unwrap().1, first.1);

    std::fs::rename(root.join("Tasks/Weed.md"), root.join("Moved.md")).unwrap();
    engine.look_at(&paths).unwrap();
    assert_eq!(listed(&task.id).unwrap().0, "Moved.md");

    std::fs::remove_file(root.join("Moved.md")).unwrap();
    engine.look_at(&["Moved.md".to_owned()]).unwrap();
    assert_eq!(listed(&task.id), None);
}

/// The watcher reports `relative` changed, and the engine applies it.
fn report(engine: &WorkspaceEngine, relative: &[&str]) {
    engine.inject_watch_event(
        relative
            .iter()
            .map(|path| engine.root().join(path))
            .collect(),
    );
    engine
        .poll_external_changes(Duration::from_millis(50))
        .unwrap();
}

/// Another app begins to rewrite the file at `relative` in place: it
/// writes the first `written` bytes, and the index reads the file then and
/// finds it malformed. From here on the watcher reports nothing on its
/// own, so nothing marks the index stale. Returns the file's whole text.
fn caught_malformed(engine: &WorkspaceEngine, relative: &str, written: usize) -> Vec<u8> {
    engine.force_watch_fault(WatchFault::Silent);
    let path = engine.root().join(relative);
    let text = std::fs::read(&path).unwrap();
    std::fs::write(&path, &text[..written]).unwrap();
    report(engine, &[relative]);
    text
}

/// The tasks listed, by ID and path.
fn tasks(engine: &WorkspaceEngine) -> Vec<(String, String)> {
    let mut listed: Vec<_> = engine
        .list_objects("task")
        .unwrap()
        .into_iter()
        .map(|object| (object.id, object.relative_path))
        .collect();
    listed.sort();
    listed
}

#[test]
fn an_object_whose_file_the_index_found_malformed_lists_once_the_file_is_well_formed() {
    // Emptied, and cut off inside the frontmatter.
    for written in [0, 12] {
        let (_workspace, _app_data, engine) = engine();
        let created = task_at(&engine, "Weed.md", "Before");
        let text = caught_malformed(&engine, "Weed.md", written);
        assert!(tasks(&engine).is_empty(), "{written} bytes");

        let rewritten = String::from_utf8(text).unwrap().replace("Before", "After");
        std::fs::write(engine.root().join("Weed.md"), rewritten).unwrap();

        let listed = engine.list_objects("task").unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|object| (object.id.as_str(), object.body.trim()))
                .collect::<Vec<_>>(),
            [(created.id.as_str(), "After")],
            "{written} bytes"
        );
        // Once the watcher reports the write, the task lists from the
        // index alone.
        report(&engine, &["Weed.md"]);
        assert_eq!(engine.list_objects("task").unwrap(), listed);
    }
}

#[test]
fn an_object_whose_file_stays_malformed_lists_nowhere() {
    let (_workspace, _app_data, engine) = engine();
    task_at(&engine, "Weed.md", "");
    caught_malformed(&engine, "Weed.md", 12);

    assert!(engine.list_objects("task").unwrap().is_empty());
    assert!(engine.list_objects("note").unwrap().is_empty());
}

#[test]
fn an_object_whose_malformed_file_goes_lists_nowhere() {
    for reported in [false, true] {
        let (_workspace, _app_data, engine) = engine();
        task_at(&engine, "Weed.md", "");
        caught_malformed(&engine, "Weed.md", 0);

        std::fs::remove_file(engine.root().join("Weed.md")).unwrap();
        if reported {
            report(&engine, &["Weed.md"]);
        }

        assert!(tasks(&engine).is_empty(), "reported: {reported}");
        // Its path holds a new task later, which lists alone.
        let new = task_at(&engine, "Weed.md", "");
        assert_eq!(
            tasks(&engine),
            [(new.id, "Weed.md".to_owned())],
            "reported: {reported}"
        );
    }
}

#[test]
fn an_object_whose_malformed_file_moves_lists_at_its_new_path() {
    for (to, reported) in [
        ("Weeding.md", false),
        ("Weeding.md", true),
        ("Later/Weed.md", false),
        ("Later/Weed.md", true),
    ] {
        let (_workspace, _app_data, engine) = engine();
        let created = task_at(&engine, "Weed.md", "");
        let text = caught_malformed(&engine, "Weed.md", 0);

        // The other app finishes the file, then moves or renames it.
        let destination = engine.root().join(to);
        std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
        std::fs::write(engine.root().join("Weed.md"), text).unwrap();
        std::fs::rename(engine.root().join("Weed.md"), &destination).unwrap();
        if reported {
            report(&engine, &["Weed.md", to]);
        }

        assert_eq!(
            tasks(&engine),
            [(created.id.clone(), to.to_owned())],
            "to {to}, reported: {reported}"
        );
    }
}

#[test]
fn a_rebuild_keeps_listing_an_object_whose_file_it_finds_malformed_or_well_formed() {
    for finished_first in [false, true] {
        let (_workspace, _app_data, engine) = engine();
        let created = task_at(&engine, "Weed.md", "");
        let text = caught_malformed(&engine, "Weed.md", 12);

        if finished_first {
            std::fs::write(engine.root().join("Weed.md"), &text).unwrap();
            engine.rebuild_index().unwrap();
        } else {
            engine.rebuild_index().unwrap();
            assert!(tasks(&engine).is_empty());
            std::fs::write(engine.root().join("Weed.md"), &text).unwrap();
        }

        assert_eq!(
            tasks(&engine),
            [(created.id.clone(), "Weed.md".to_owned())],
            "finished first: {finished_first}"
        );
    }
}

#[test]
fn a_malformed_file_that_comes_back_with_another_file_s_id_stops_both() {
    let (_workspace, _app_data, engine) = engine();
    let first = task_at(&engine, "Weed.md", "");
    let text = caught_malformed(&engine, "Weed.md", 0);
    // Meanwhile the other app copies the task to a second file, and the
    // index reads the copy.
    std::fs::write(engine.root().join("Copy.md"), &text).unwrap();
    report(&engine, &["Copy.md"]);
    assert_eq!(tasks(&engine), [(first.id.clone(), "Copy.md".to_owned())]);

    std::fs::write(engine.root().join("Weed.md"), &text).unwrap();
    assert!(tasks(&engine).is_empty(), "two files hold one ID");
    // The index, once it reads the file, agrees.
    report(&engine, &["Weed.md"]);
    assert!(tasks(&engine).is_empty());
    assert_eq!(engine.identity_conflicts().unwrap().len(), 1);
}

#[test]
fn two_malformed_files_that_come_back_with_one_id_both_stay_out() {
    let (_workspace, _app_data, engine) = engine();
    let first = task_at(&engine, "Weed.md", "");
    let second = task_at(&engine, "Water.md", "");
    let text = caught_malformed(&engine, "Weed.md", 0);
    caught_malformed(&engine, "Water.md", 0);

    // The other app writes the first task into both files.
    std::fs::write(engine.root().join("Weed.md"), &text).unwrap();
    std::fs::write(engine.root().join("Water.md"), &text).unwrap();
    assert!(tasks(&engine).is_empty(), "two files hold {}", first.id);

    // Water.md alone takes the second task back.
    let water = String::from_utf8(text)
        .unwrap()
        .replace(&first.id, &second.id);
    std::fs::write(engine.root().join("Water.md"), water).unwrap();
    assert_eq!(
        tasks(&engine),
        [
            (first.id.clone(), "Weed.md".to_owned()),
            (second.id.clone(), "Water.md".to_owned())
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
    );
}

#[test]
fn chat_reads_sort_rfc3339_offsets_by_instant() {
    let (workspace, _app_data, engine) = engine();
    let earlier_chat = engine
        .create_chat(CreateChatInput {
            title: "Earlier instant".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap()
        .value;
    let later_chat = engine
        .create_chat(CreateChatInput {
            title: "Later instant".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap()
        .value;
    replace_frontmatter_timestamp(
        &workspace.path().join(&earlier_chat.relative_path),
        "updated",
        "2026-01-01T00:30:00+01:00",
    );
    replace_frontmatter_timestamp(
        &workspace.path().join(&later_chat.relative_path),
        "updated",
        "2025-12-31T23:45:00Z",
    );

    let chats = engine.list_chats().unwrap();
    let ordered_ids = chats
        .iter()
        .map(|chat| chat.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        ordered_ids[..2],
        [later_chat.id.as_str(), earlier_chat.id.as_str()]
    );

    let first = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: later_chat.id.clone(),
            run_id: "run_sort".into(),
            content: "First instant".into(),
            expected_chat_revision: chats
                .iter()
                .find(|chat| chat.id == later_chat.id)
                .unwrap()
                .revision
                .clone(),
        })
        .unwrap();
    let after_first = engine.read_chat(&later_chat.id).unwrap();
    let second = engine
        .append_chat_user_message(AppendChatUserMessageInput {
            epoch: None,
            chat_id: later_chat.id.clone(),
            run_id: "run_sort".into(),
            content: "Second instant".into(),
            expected_chat_revision: after_first.chat.revision,
        })
        .unwrap();
    replace_frontmatter_timestamp(
        &workspace.path().join(&first.value.relative_path),
        "created",
        "2026-01-01T00:30:00+01:00",
    );
    replace_frontmatter_timestamp(
        &workspace.path().join(&second.value.relative_path),
        "created",
        "2025-12-31T23:45:00Z",
    );

    let messages = engine.read_chat(&later_chat.id).unwrap().messages;
    let ordered_ids = messages
        .iter()
        .map(|message| message.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        ordered_ids,
        [first.value.id.as_str(), second.value.id.as_str()]
    );
}

#[test]
fn notes_support_create_update_move_and_trash() {
    let (workspace, _app_data, engine) = engine();
    let created = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Lifecycle".into(),
            body: "First".into(),
            relative_path: None,
            properties: BTreeMap::new(),
        })
        .unwrap();
    let updated = engine
        .update_object(
            &created.value.id,
            ObjectPatch {
                title: Some("Renamed".into()),
                body: Some("Second".into()),
                properties: BTreeMap::from([("custom".into(), serde_json::json!(true))]),
                remove_properties: Vec::new(),
                expected_revision: created.revision,
            },
        )
        .unwrap();
    let moved = engine
        .move_object(&updated.value.id, "archive/note.md", &updated.revision)
        .unwrap();
    let deleted = engine
        .delete_object(&moved.value.id, &moved.revision)
        .unwrap();
    assert_eq!(deleted.value.id, created.value.id);
    assert!(!workspace.path().join("archive/note.md").exists());
    assert!(
        workspace
            .path()
            .join(".noura/trash")
            .read_dir()
            .unwrap()
            .next()
            .is_some()
    );
}

#[test]
fn idless_markdown_requires_explicit_adoption() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join("draft.md");
    std::fs::write(&path, "# Draft\n\nText\n").unwrap();
    engine.reconcile().unwrap();
    assert!(engine.query_objects(Some("note")).unwrap().is_empty());
    assert_eq!(
        engine
            .search(&SearchInput {
                query: "Draft".into(),
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
    let bytes = std::fs::read(&path).unwrap();
    let revision = blake3::hash(&bytes).to_hex().to_string();
    let adopted = engine
        .adopt_markdown("draft.md", "note", &revision)
        .unwrap();
    assert!(matches!(
        parse_markdown("draft.md", &std::fs::read(path).unwrap()),
        ParsedMarkdown::Managed(_)
    ));
    assert_eq!(adopted.value.title, "draft");
    assert_eq!(adopted.value.body, "# Draft\n\nText\n");
}

#[test]
fn task_project_dated_and_kanban_properties_share_files_as_ordinary_properties() {
    let (_workspace, _app_data, engine) = engine();
    let project = engine
        .create_object(CreateObjectInput {
            object_type: "project".into(),
            title: "Launch".into(),
            body: String::new(),
            relative_path: None,
            properties: BTreeMap::new(),
        })
        .unwrap();
    let task = engine
        .create_object(CreateObjectInput {
            object_type: "task".into(),
            title: "Ship".into(),
            body: "Checklist".into(),
            relative_path: None,
            properties: BTreeMap::from([
                ("project".into(), serde_json::json!(project.value.id)),
                ("due".into(), serde_json::json!("2026-09-04")),
                ("kanban_order".into(), serde_json::json!("a0")),
            ]),
        })
        .unwrap();
    // The kernel adds no task defaults, and its queries name the property.
    assert!(!task.value.properties.contains_key("status"));
    assert_eq!(
        engine
            .query_objects_filtered(&ObjectFilter {
                property: Some(PropertyValue {
                    name: "due".into(),
                    value: serde_json::json!("2026-09-04"),
                }),
                ..ObjectFilter::default()
            })
            .unwrap()
            .into_iter()
            .map(|object| object.id)
            .collect::<Vec<_>>(),
        [task.value.id.as_str()]
    );
    let completed = engine
        .update_object(
            &task.value.id,
            ObjectPatch {
                title: None,
                body: None,
                properties: BTreeMap::from([
                    ("status".into(), serde_json::json!("done")),
                    ("kanban_order".into(), serde_json::json!("z0")),
                ]),
                remove_properties: Vec::new(),
                expected_revision: task.revision,
            },
        )
        .unwrap();
    assert_eq!(completed.value.properties["status"], "done");
    engine
        .delete_object(&project.value.id, &project.revision)
        .unwrap();
    assert!(engine.get_object(&task.value.id).unwrap().is_some());
}

#[test]
fn duplicate_ids_are_indexed_but_block_identity_reads() {
    let (workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "One".into(),
            body: String::new(),
            relative_path: Some("one.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    std::fs::copy(
        workspace.path().join("one.md"),
        workspace.path().join("two.md"),
    )
    .unwrap();
    engine.reconcile().unwrap();
    let error = engine.get_object(&note.value.id).unwrap_err();
    assert_eq!(error.code, "identity_conflict");
}

/// The file at a path says which object it holds, so a copy that shares
/// its original's ID takes its own edits, and the index never redirects
/// them.
#[test]
fn an_update_at_a_path_writes_that_file_even_when_another_shares_its_id() {
    let (workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "One".into(),
            body: "Body\n".into(),
            relative_path: Some("one.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    std::fs::copy(
        workspace.path().join("one.md"),
        workspace.path().join("two.md"),
    )
    .unwrap();
    engine.reconcile().unwrap();
    let original = std::fs::read(workspace.path().join("one.md")).unwrap();

    let updated = engine
        .update_object_at(
            "two.md",
            ObjectPatch {
                title: None,
                body: None,
                properties: BTreeMap::from([("color".into(), serde_json::json!("blue"))]),
                remove_properties: Vec::new(),
                expected_revision: note.revision.clone(),
            },
        )
        .unwrap();

    assert_eq!(updated.value.relative_path, "two.md");
    assert_eq!(
        std::fs::read(workspace.path().join("one.md")).unwrap(),
        original
    );
    let two = std::fs::read_to_string(workspace.path().join("two.md")).unwrap();
    assert!(two.contains("color: blue\n"), "{two:?}");
    assert!(two.ends_with("Body\n"), "{two:?}");

    // The file must still hold the revision the caller read.
    let stale = engine
        .update_object_at(
            "two.md",
            ObjectPatch {
                title: None,
                body: None,
                properties: BTreeMap::from([("color".into(), serde_json::json!("red"))]),
                remove_properties: Vec::new(),
                expected_revision: note.revision.clone(),
            },
        )
        .unwrap_err();
    assert_eq!(stale.code, "revision_conflict");
    assert_eq!(
        std::fs::read_to_string(workspace.path().join("two.md")).unwrap(),
        two
    );
}

#[test]
fn an_update_at_a_path_refuses_traversal_missing_files_and_titles() {
    let (_workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "One".into(),
            body: String::new(),
            relative_path: Some("one.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    let patch = |title: Option<&str>| ObjectPatch {
        title: title.map(str::to_owned),
        body: Some("changed".into()),
        properties: BTreeMap::new(),
        remove_properties: Vec::new(),
        expected_revision: note.revision.clone(),
    };

    let codes: Vec<String> = [
        engine.update_object_at("../one.md", patch(None)),
        engine.update_object_at("gone.md", patch(None)),
        engine.update_object_at("one.md", patch(Some("Two"))),
    ]
    .into_iter()
    .map(|result| result.unwrap_err().code)
    .collect();

    assert_eq!(
        codes,
        ["unsafe_path", "object_not_found", "title_not_supported"]
    );
}

/// A file that another program turned into something other than a managed
/// object refuses property edits and keeps its bytes.
#[test]
fn an_update_at_a_path_refuses_a_file_that_holds_no_managed_object_anymore() {
    let (workspace, _app_data, engine) = engine();
    engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "One".into(),
            body: "Body\n".into(),
            relative_path: Some("one.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();

    for broken in [
        "---\nid: [unclosed\n---\nBody\n",
        "---\ntitle: no id\n---\nBody\n",
        "Body without frontmatter\n",
    ] {
        std::fs::write(workspace.path().join("one.md"), broken).unwrap();
        let read = engine.read_raw_markdown("one.md").unwrap();

        let error = engine
            .update_object_at(
                "one.md",
                ObjectPatch {
                    title: None,
                    body: None,
                    properties: BTreeMap::from([("color".into(), serde_json::json!("blue"))]),
                    remove_properties: Vec::new(),
                    expected_revision: read.revision,
                },
            )
            .unwrap_err();

        assert_eq!(error.code, "object_parse_failed", "{broken:?}");
        assert_eq!(
            std::fs::read_to_string(workspace.path().join("one.md")).unwrap(),
            broken
        );
    }
}

#[test]
fn reconciliation_repairs_an_external_save() {
    let (workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Watch".into(),
            body: "Before".into(),
            relative_path: Some("watch.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    let path = workspace.path().join("watch.md");
    let content = std::fs::read_to_string(&path)
        .unwrap()
        .replace("Before", "After");
    std::fs::write(&path, content).unwrap();
    engine.reconcile().unwrap();
    assert_eq!(
        engine.get_object(&note.value.id).unwrap().unwrap().body,
        "After"
    );
}

#[test]
fn watcher_poll_accepts_an_empty_batch_and_keeps_the_workspace_usable() {
    let (_workspace, _app_data, engine) = engine();
    // Workspace creation can leave inotify events queued on Linux, so drain
    // until the watcher reports an idle batch. The bound still fails the test
    // when a path keeps surfacing.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        let changes = engine
            .poll_external_changes(Duration::from_millis(25))
            .unwrap();
        if changes.is_empty() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "watcher never reported an idle batch: {changes:?}"
        );
    }
    assert_eq!(engine.state().phase, local_core::WorkspacePhase::Ready);
}

#[test]
fn path_traversal_is_rejected_before_a_write() {
    let (_workspace, _app_data, engine) = engine();
    let error = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Unsafe".into(),
            body: String::new(),
            relative_path: Some("../outside.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(error.code, "unsafe_path");
}

#[test]
fn restoring_a_deleted_markdown_file_writes_it_back_and_never_replaces_one() {
    let (workspace, _app_data, engine) = engine();
    let restore = |relative_path: &str| RawRestoreInput {
        relative_path: relative_path.into(),
        body: "one\ntwo\n".into(),
        uses_crlf: true,
        has_bom: false,
    };
    for (unsafe_path, code) in [
        ("../outside.md", "unsafe_path"),
        ("Docs/../../outside.md", "unsafe_path"),
        ("/tmp/outside.md", "absolute_path"),
    ] {
        let error = engine
            .restore_raw_markdown(restore(unsafe_path))
            .unwrap_err();
        assert_eq!(error.code, code, "{unsafe_path}");
    }
    assert!(
        !workspace
            .path()
            .parent()
            .unwrap()
            .join("outside.md")
            .exists()
    );
    #[cfg(unix)]
    {
        let outside = tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), workspace.path().join("Linked")).unwrap();
        let error = engine
            .restore_raw_markdown(restore("Linked/Plan.md"))
            .unwrap_err();
        assert_eq!(error.code, "symlink_escape");
        assert!(!outside.path().join("Plan.md").exists());
    }

    let restored = engine
        .restore_raw_markdown(restore("Docs/Plan.md"))
        .unwrap();
    assert_eq!(
        std::fs::read(workspace.path().join("Docs/Plan.md")).unwrap(),
        b"one\r\ntwo\r\n"
    );
    assert_eq!(
        restored.revision,
        engine.read_raw_markdown("Docs/Plan.md").unwrap().revision
    );

    std::fs::write(workspace.path().join("Docs/Plan.md"), "Another app's\n").unwrap();
    let error = engine
        .restore_raw_markdown(restore("Docs/Plan.md"))
        .unwrap_err();
    assert_eq!(error.code, "raw_markdown_exists");
    assert_eq!(
        std::fs::read(workspace.path().join("Docs/Plan.md")).unwrap(),
        b"Another app's\n"
    );
}

#[test]
fn workspace_entries_classify_visible_workspace_content() {
    let (workspace, _app_data, engine) = engine();
    let managed = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Managed".into(),
            body: String::new(),
            relative_path: Some("docs/managed.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    std::fs::create_dir(workspace.path().join("archive")).unwrap();
    std::fs::write(workspace.path().join("docs/draft.md"), "# Draft\n\nBody\n").unwrap();
    std::fs::write(
        workspace.path().join("docs/broken.md"),
        "---\nid: incomplete\n# Broken\n",
    )
    .unwrap();
    std::fs::write(workspace.path().join("docs/image.png"), [0_u8, 1, 2]).unwrap();

    let entries = engine.list_workspace_entries().unwrap();
    let summary = entries
        .iter()
        .map(|entry| {
            (
                entry.relative_path.as_str(),
                entry.kind,
                entry.parse_status,
                entry.object_type.as_deref(),
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        summary,
        vec![
            ("archive", WorkspaceEntryKind::Folder, None, None),
            ("docs", WorkspaceEntryKind::Folder, None, None),
            (
                "docs/broken.md",
                WorkspaceEntryKind::File,
                Some(ParseStatus::Malformed),
                None,
            ),
            (
                "docs/draft.md",
                WorkspaceEntryKind::File,
                Some(ParseStatus::Unmanaged),
                None,
            ),
            (
                "docs/image.png",
                WorkspaceEntryKind::File,
                Some(ParseStatus::Binary),
                None,
            ),
            (
                "docs/managed.md",
                WorkspaceEntryKind::File,
                Some(ParseStatus::Managed),
                Some("note"),
            ),
        ]
    );
    assert_eq!(
        entries
            .iter()
            .find(|entry| entry.relative_path == "docs/managed.md")
            .and_then(|entry| entry.object_id.as_deref()),
        Some(managed.value.id.as_str())
    );
}

#[test]
fn workspace_entries_apply_manifest_ignores_and_reserved_paths() {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    drop(engine);
    let manifest_path = workspace.path().join(WORKSPACE_MANIFEST_PATH);
    let mut manifest: WorkspaceManifest =
        serde_yaml_ng::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.ignore = vec!["ignored/".into()];
    std::fs::write(&manifest_path, serde_yaml_ng::to_string(&manifest).unwrap()).unwrap();
    std::fs::create_dir_all(workspace.path().join("ignored")).unwrap();
    std::fs::write(workspace.path().join("ignored/hidden.txt"), "hidden").unwrap();
    std::fs::create_dir_all(workspace.path().join(".git")).unwrap();
    std::fs::write(workspace.path().join(".git/config"), "hidden").unwrap();
    std::fs::write(workspace.path().join("visible.txt"), "visible").unwrap();
    let engine = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();

    let paths = engine
        .list_workspace_entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.relative_path)
        .collect::<Vec<_>>();

    assert_eq!(paths, vec!["visible.txt"]);
}

#[test]
fn a_file_is_visible_unless_ignored_reserved_or_dotted() {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    let revision = engine.read_manifest_revision().unwrap().1;
    engine
        .manifest_update(ManifestUpdateInput {
            enabled_plugins: None,
            ignore: Some(vec!["private/".into(), "*.secret.md".into()]),
            expected_updated: None,
            expected_revision: Some(revision),
        })
        .unwrap();

    for visible in ["Notes/Plan.md", "Plan.md", "private-ish/Plan.md"] {
        assert!(engine.is_visible_file(visible).unwrap(), "{visible}");
    }
    for hidden in [
        "private/Plan.md",
        "private/deep/Plan.md",
        "Notes/keys.secret.md",
        ".noura/workspace.yaml",
        ".hidden/Plan.md",
        "Notes/.Plan.md",
        "node_modules/Plan.md",
    ] {
        // A reserved folder fails the path check itself.
        assert!(
            !matches!(engine.is_visible_file(hidden), Ok(true)),
            "{hidden}"
        );
    }
    for unsafe_path in ["../Plan.md", "/etc/Plan.md", "Notes/../../Plan.md", ""] {
        assert!(
            engine.is_visible_file(unsafe_path).is_err(),
            "{unsafe_path}"
        );
    }
}

#[test]
fn workspace_entries_hide_dot_prefixed_paths() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join(".DS_Store"), "metadata").unwrap();
    std::fs::create_dir_all(workspace.path().join(".metadata")).unwrap();
    std::fs::write(workspace.path().join(".metadata/preferences.json"), "{}").unwrap();
    std::fs::write(workspace.path().join("visible.txt"), "visible").unwrap();

    let paths = engine
        .list_workspace_entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.relative_path)
        .collect::<Vec<_>>();

    assert_eq!(paths, vec!["visible.txt"]);
}

#[test]
fn external_move_preserves_managed_identity_in_workspace_entries() {
    let (workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Movable".into(),
            body: String::new(),
            relative_path: Some("before.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    std::fs::create_dir(workspace.path().join("after")).unwrap();
    std::fs::rename(
        workspace.path().join("before.md"),
        workspace.path().join("after/moved.md"),
    )
    .unwrap();

    engine.reconcile().unwrap();
    let entries = engine.list_workspace_entries().unwrap();

    assert_eq!(
        (
            entries
                .iter()
                .any(|entry| entry.relative_path == "before.md"),
            entries
                .iter()
                .find(|entry| entry.relative_path == "after/moved.md")
                .and_then(|entry| entry.object_id.as_deref()),
        ),
        (false, Some(note.value.id.as_str()))
    );
}

#[test]
fn external_delete_disappears_from_entries_and_index() {
    let (workspace, _app_data, engine) = engine();
    let note = engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: "Temporary".into(),
            body: String::new(),
            relative_path: Some("temporary.md".into()),
            properties: BTreeMap::new(),
        })
        .unwrap();
    std::fs::remove_file(workspace.path().join("temporary.md")).unwrap();

    engine.reconcile().unwrap();

    assert_eq!(
        (
            engine
                .list_workspace_entries()
                .unwrap()
                .iter()
                .any(|entry| entry.relative_path == "temporary.md"),
            engine.get_object(&note.value.id).unwrap().is_some(),
        ),
        (false, false)
    );
}

#[cfg(unix)]
#[test]
fn workspace_entries_skip_symlinks() {
    use std::os::unix::fs::symlink;

    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    std::fs::write(outside.path().join("outside.txt"), "outside").unwrap();
    symlink(outside.path(), workspace.path().join("shortcut")).unwrap();

    let entries = engine.list_workspace_entries().unwrap();

    assert!(
        !entries
            .iter()
            .any(|entry| entry.relative_path == "shortcut")
    );
}

#[test]
fn reading_a_file_returns_its_bytes_and_revision_and_stays_inside_the_workspace() {
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir(workspace.path().join("Notes")).unwrap();
    std::fs::write(workspace.path().join("Notes/Plan.md"), "plan").unwrap();

    let (bytes, revision) = engine.read_file("Notes/Plan.md", 1024).unwrap();
    assert_eq!(bytes, b"plan");
    // A viewer reads the same bytes without the revision.
    assert_eq!(
        engine.read_file_bytes("Notes/Plan.md", 1024).unwrap(),
        b"plan"
    );
    let listed = engine.list_workspace_entries().unwrap();
    let plan = listed
        .iter()
        .find(|entry| entry.relative_path == "Notes/Plan.md")
        .unwrap();
    assert_eq!(plan.revision.as_deref(), Some(revision.as_str()));

    for (path, code) in [
        ("../outside.md", "unsafe_path"),
        ("/etc/hosts", "absolute_path"),
        (".noura/workspace.yaml", "reserved_path"),
        ("Notes", "file_not_found"),
        ("Missing.md", "file_not_found"),
    ] {
        let error = engine.read_file(path, 1024).unwrap_err();
        assert_eq!(error.code, code, "{path}");
        let error = engine.read_file_bytes(path, 1024).unwrap_err();
        assert_eq!(error.code, code, "{path}");
    }
    assert_eq!(
        engine.read_file("Notes/Plan.md", 3).unwrap_err().code,
        "file_too_large"
    );
    assert_eq!(
        engine.read_file_bytes("Notes/Plan.md", 3).unwrap_err().code,
        "file_too_large"
    );
}

#[cfg(unix)]
#[test]
fn reading_a_file_refuses_links_out_of_the_workspace() {
    use std::os::unix::fs::symlink;

    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    std::fs::write(outside.path().join("secret.md"), "secret").unwrap();
    symlink(
        outside.path().join("secret.md"),
        workspace.path().join("Link.md"),
    )
    .unwrap();
    symlink(outside.path(), workspace.path().join("Shortcut")).unwrap();
    std::fs::create_dir(workspace.path().join("Notes")).unwrap();
    std::fs::write(workspace.path().join("Notes/Plan.md"), "plan").unwrap();
    // A link that stays inside the workspace is refused too.
    symlink(
        workspace.path().join("Notes"),
        workspace.path().join("Inside"),
    )
    .unwrap();

    for path in ["Link.md", "Shortcut/secret.md", "Inside/Plan.md"] {
        let error = engine.read_file(path, 1024).unwrap_err();
        assert_eq!(error.code, "symlink_escape", "{path}");
        let error = engine.read_file_bytes(path, 1024).unwrap_err();
        assert_eq!(error.code, "symlink_escape", "{path}");
    }
}

#[test]
fn raw_markdown_save_preserves_crlf_and_bom_and_reindexes() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(
        workspace.path().join("scratch.md"),
        b"\xEF\xBB\xBF# Scratch\r\n\r\nlorem\r\n",
    )
    .unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("scratch.md").unwrap();
    assert!(base.has_bom);
    assert!(base.uses_crlf);
    assert!(base.body.starts_with("# Scratch\n"));
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "scratch.md".into(),
            base_revision: base.revision.clone(),
            base_body: base.body.clone(),
            local_body: "# Scratch\n\nlorem\n\nmore\n".into(),
        })
        .unwrap();
    let RawSaveResult::Saved { current, .. } = saved else {
        panic!("expected saved raw markdown, got {saved:?}");
    };
    assert!(current.uses_crlf);
    assert!(current.has_bom);
    assert_eq!(current.body, "# Scratch\n\nlorem\n\nmore\n");
    let bytes = std::fs::read(workspace.path().join("scratch.md")).unwrap();
    assert_eq!(bytes, b"\xEF\xBB\xBF# Scratch\r\n\r\nlorem\r\n\r\nmore\r\n");
}

#[test]
fn raw_markdown_save_keeps_mixed_line_endings() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join("mixed.md");
    let original = b"# Mixed\r\n\r\nfrom windows\r\nfrom unix\nlast\r\n";
    std::fs::write(&path, original).unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("mixed.md").unwrap();
    assert!(base.uses_crlf);

    // Saving the text unchanged writes the same bytes.
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "mixed.md".into(),
            base_revision: base.revision.clone(),
            base_body: base.body.clone(),
            local_body: base.body.clone(),
        })
        .unwrap();
    let RawSaveResult::Saved { current, .. } = saved else {
        panic!("expected a save, got {saved:?}");
    };
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(current.revision, base.revision);

    // An edit changes one line; every other line keeps its ending, and the
    // new line takes the ending most lines use.
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "mixed.md".into(),
            base_revision: current.revision.clone(),
            base_body: current.body.clone(),
            local_body: current.body.replace("last\n", "last\nadded\n"),
        })
        .unwrap();
    let RawSaveResult::Saved { current, .. } = saved else {
        panic!("expected a save, got {saved:?}");
    };
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"# Mixed\r\n\r\nfrom windows\r\nfrom unix\nlast\r\nadded\r\n"
    );

    // An external edit merges with a local one, and both keep their lines'
    // endings.
    std::fs::write(
        &path,
        b"# Mixed\r\n\r\nfrom windows\r\nfrom unix\nexternal\nlast\r\nadded\r\n",
    )
    .unwrap();
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "mixed.md".into(),
            base_revision: current.revision.clone(),
            base_body: current.body.clone(),
            local_body: current.body.replace("# Mixed\n", "# Mixed today\n"),
        })
        .unwrap();
    assert!(matches!(saved, RawSaveResult::Merged { .. }), "{saved:?}");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"# Mixed today\r\n\r\nfrom windows\r\nfrom unix\nexternal\nlast\r\nadded\r\n"
    );
}

#[test]
fn raw_markdown_rejects_traversal_and_files_that_arent_text() {
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir_all(workspace.path().join("notes")).unwrap();
    std::fs::write(workspace.path().join("notes/photo.png"), b"\x89PNG\r\n").unwrap();
    assert!(engine.read_raw_markdown("../outside.md").is_err());
    assert!(engine.read_raw_markdown("../outside.txt").is_err());
    assert!(engine.read_raw_markdown("/etc/hosts.txt").is_err());
    assert!(engine.read_raw_markdown(".noura/history/notes.md").is_err());
    let error = engine.read_raw_markdown("notes/photo.png").unwrap_err();
    assert_eq!(error.code, "invalid_raw_markdown_path");
    let error = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "notes/photo.png".into(),
            base_revision: String::new(),
            base_body: String::new(),
            local_body: "text".into(),
        })
        .unwrap_err();
    assert_eq!(error.code, "invalid_raw_markdown_path");
    assert_eq!(
        std::fs::read(workspace.path().join("notes/photo.png")).unwrap(),
        b"\x89PNG\r\n"
    );
}

#[test]
fn raw_text_saves_keep_a_code_files_bytes_and_stay_out_of_the_index() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join("config.yaml");
    std::fs::write(
        &path,
        b"\xEF\xBB\xBF---\r\nkey: needle\r\nother: 1\nlast: x",
    )
    .unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("config.yaml").unwrap();
    assert!(base.has_bom);
    assert_eq!(base.body, "---\nkey: needle\nother: 1\nlast: x");

    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "config.yaml".into(),
            base_revision: base.revision.clone(),
            base_body: base.body.clone(),
            local_body: base.body.replace("other: 1\n", "other: 2\nnew: 3\n"),
        })
        .unwrap();

    let RawSaveResult::Saved {
        current,
        managed_object,
    } = saved
    else {
        panic!("expected a save, got {saved:?}");
    };
    assert!(managed_object.is_none());
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"\xEF\xBB\xBF---\r\nkey: needle\r\nother: 2\nnew: 3\r\nlast: x"
    );
    assert_eq!(
        current.revision,
        blake3::hash(&std::fs::read(&path).unwrap())
            .to_hex()
            .to_string()
    );
    let found = engine
        .search(&SearchInput {
            query: "needle".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn raw_text_reads_refuse_a_code_file_that_isnt_utf8() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join("latin1.txt");
    std::fs::write(&path, b"caf\xe9\n").unwrap();
    let error = engine.read_raw_markdown("latin1.txt").unwrap_err();
    assert_eq!(error.code, "invalid_utf8");
    let error = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "latin1.txt".into(),
            base_revision: String::new(),
            base_body: String::new(),
            local_body: "cafe\n".into(),
        })
        .unwrap_err();
    assert_eq!(error.code, "invalid_utf8");
    assert_eq!(std::fs::read(&path).unwrap(), b"caf\xe9\n");
}

#[test]
fn reading_a_missing_raw_markdown_file_says_it_is_gone() {
    let (_workspace, _app_data, engine) = engine();
    let error = engine.read_raw_markdown("gone.md").unwrap_err();
    assert_eq!(error.code, "raw_markdown_missing");
}

#[test]
fn markdown_targets_resolve_relative_files_and_reject_workspace_escape() {
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir_all(workspace.path().join("notes")).unwrap();
    std::fs::write(workspace.path().join("image.png"), b"png").unwrap();
    std::fs::write(workspace.path().join("notes/lecture notes.pdf"), b"%PDF").unwrap();
    engine.reconcile().unwrap();
    // A PDF target's escapes decode before the path resolves.
    let (relative, bytes) = engine
        .read_local_asset("notes/source.md", "lecture%20notes.pdf", 1024)
        .unwrap();
    assert_eq!(
        (relative, bytes),
        ("notes/lecture notes.pdf".into(), b"%PDF".to_vec())
    );
    for escape in ["%2e%2e/%2e%2e/outside.pdf", "%zz.pdf", "a%5cb.pdf"] {
        assert!(
            engine
                .read_local_asset("notes/source.md", escape, 1024)
                .is_err(),
            "{escape}"
        );
    }
    let (relative, bytes) = engine
        .read_local_asset("notes/source.md", "../image.png", 1024)
        .unwrap();
    assert_eq!((relative, bytes), ("image.png".into(), b"png".to_vec()));
    assert!(
        engine
            .read_local_asset("notes/source.md", "../../outside.png", 1024)
            .is_err()
    );
}

#[test]
fn raw_markdown_save_reports_managed_identity_after_repair() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("repair.md"), "---\nid: broken\n---\n").unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("repair.md").unwrap();
    let id = new_object_id("note");
    let repaired = format!("---\nid: {id}\ntype: note\n---\n\n# Repaired\n");
    let result = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "repair.md".into(),
            base_revision: base.revision,
            base_body: base.body,
            local_body: repaired,
        })
        .unwrap();
    let RawSaveResult::Saved { managed_object, .. } = result else {
        panic!("expected repaired raw Markdown to save");
    };
    assert_eq!(managed_object.map(|object| object.id), Some(id));
}

#[test]
fn raw_conflict_resolution_snapshots_each_side() {
    let (workspace, app_data, engine) = engine();
    std::fs::write(workspace.path().join("diary.md"), "day one\n").unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("diary.md").unwrap();
    let external = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
    std::fs::write(
        external.root().join("diary.md"),
        "day one\nday two external\n",
    )
    .unwrap();
    external.reconcile().unwrap();
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "diary.md".into(),
            base_revision: base.revision.clone(),
            base_body: base.body.clone(),
            local_body: "day one\nday two local\n".into(),
        })
        .unwrap();
    let RawSaveResult::Conflict { current, .. } = saved else {
        panic!("expected raw conflict, got {saved:?}");
    };
    let adopted = engine
        .resolve_raw_conflict(RawConflictResolveInput {
            relative_path: "diary.md".into(),
            current_revision: current.revision.clone(),
            local_body: "day one\nday two local\n".into(),
            resolution: ConflictResolution::ReplaceExternal,
        })
        .unwrap();
    assert_eq!(adopted.current.body, "day one\nday two local\n");
    let history = workspace.path().join(".noura/history");
    assert!(history.read_dir().unwrap().next().is_some());
}

#[test]
fn a_new_workspace_enables_only_tasks_and_calendar() {
    let (workspace, _app_data, engine) = engine();

    assert_eq!(
        engine.read_manifest().unwrap().enabled_plugins,
        ["calendar", "tasks"]
    );
    let on_disk = std::fs::read_to_string(workspace.path().join(".noura/workspace.yaml")).unwrap();
    assert!(
        on_disk.contains("enabled_plugins:\n- calendar\n- tasks\n"),
        "{on_disk}"
    );
}

#[test]
fn manifest_update_rewrites_enabled_plugins_durably_and_in_memory() {
    let (workspace, _app_data, engine) = engine();
    let before = engine.read_manifest().unwrap();
    let updated = engine
        .manifest_update(ManifestUpdateInput {
            enabled_plugins: Some(vec!["tasks".into(), "notes".into(), "tasks".into()]),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        updated.enabled_plugins,
        vec!["notes".to_owned(), "tasks".to_owned()]
    );
    assert_ne!(updated.updated, before.updated);
    assert_eq!(updated.id, before.id);

    let on_disk = std::fs::read_to_string(workspace.path().join(WORKSPACE_MANIFEST_PATH)).unwrap();
    assert!(on_disk.contains("enabled_plugins:"));
    assert!(on_disk.contains("- notes"));
    assert_eq!(
        engine.read_manifest().unwrap().enabled_plugins,
        updated.enabled_plugins
    );

    let error = engine
        .manifest_update(ManifestUpdateInput {
            enabled_plugins: Some(vec!["calendar".into()]),
            expected_updated: Some(before.updated),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(error.code, "manifest_conflict");
}

#[test]
fn manifest_update_refuses_a_manifest_edited_on_disk_since_its_revision_was_read() {
    let (workspace, _app_data, engine) = engine();
    let manifest_path = workspace.path().join(WORKSPACE_MANIFEST_PATH);
    let (read, revision) = engine.read_manifest_revision().unwrap();
    assert_eq!(read, engine.read_manifest().unwrap());
    // An outside edit that keeps `updated` as it was.
    let edited = std::fs::read_to_string(&manifest_path)
        .unwrap()
        .replace("ignore: []", "ignore:\n- drafts/");
    std::fs::write(&manifest_path, &edited).unwrap();

    let error = engine
        .manifest_update(ManifestUpdateInput {
            ignore: Some(vec!["build/".into()]),
            expected_revision: Some(revision),
            ..Default::default()
        })
        .unwrap_err();

    assert_eq!(error.code, "manifest_conflict");
    assert_eq!(std::fs::read_to_string(&manifest_path).unwrap(), edited);
    let (read, revision) = engine.read_manifest_revision().unwrap();
    assert_eq!(read.ignore, ["drafts/"]);
    let saved = engine
        .manifest_update(ManifestUpdateInput {
            ignore: Some(vec!["drafts/".into(), "build/".into()]),
            expected_revision: Some(revision),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.ignore, ["drafts/", "build/"]);
    assert!(
        std::fs::read_to_string(&manifest_path)
            .unwrap()
            .contains("- build/")
    );
}

#[test]
fn manifest_update_rejects_invalid_fields_and_leaves_no_op_patches_untouched() {
    let (_workspace, _app_data, engine) = engine();
    let unchanged = engine
        .manifest_update(ManifestUpdateInput::default())
        .unwrap();
    let error = engine
        .manifest_update(ManifestUpdateInput {
            enabled_plugins: Some(vec!["".into()]),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(error.code, "invalid_plugin_id");
    assert_eq!(
        engine.read_manifest().unwrap().enabled_plugins,
        unchanged.enabled_plugins
    );
}

#[test]
fn manifest_read_reflects_external_edits_to_workspace_manifest() {
    let (workspace, _app_data, engine) = engine();
    let bytes = std::fs::read_to_string(workspace.path().join(WORKSPACE_MANIFEST_PATH)).unwrap();
    assert!(bytes.contains("ignore: []"));
    std::fs::write(
        workspace.path().join(WORKSPACE_MANIFEST_PATH),
        bytes.replace("ignore: []", "ignore:\n- external/"),
    )
    .unwrap();
    assert_eq!(engine.read_manifest().unwrap().ignore, ["external/"]);
    // The in-memory snapshot follows the file after a durable update.
    engine
        .manifest_update(ManifestUpdateInput {
            ignore: Some(vec!["updated/".into()]),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(engine.read_manifest().unwrap().ignore, ["updated/"]);
    assert_eq!(engine.manifest().ignore, ["updated/"]);
}

fn create_note(
    engine: &WorkspaceEngine,
    title: &str,
) -> local_core::MutationResult<local_core::WorkspaceObject> {
    engine
        .create_object(CreateObjectInput {
            object_type: "note".into(),
            title: title.into(),
            body: "Body text.".into(),
            relative_path: None,
            properties: BTreeMap::new(),
        })
        .unwrap()
}

/// A stand-in for the operating system trash that moves each path into its
/// own folder and records what it received.
fn fake_system_trash() -> (
    tempfile::TempDir,
    std::sync::Arc<std::sync::Mutex<Vec<std::path::PathBuf>>>,
    local_core::SystemTrash,
) {
    let bin = tempdir().unwrap();
    let received = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let destination = bin.path().to_owned();
    let log = received.clone();
    let trash: local_core::SystemTrash = std::sync::Arc::new(move |path: &std::path::Path| {
        let mut log = log.lock().unwrap();
        let target = destination.join(log.len().to_string());
        std::fs::rename(path, target)?;
        log.push(path.to_owned());
        Ok(())
    });
    (bin, received, trash)
}

#[test]
fn deleting_an_object_moves_it_to_the_system_trash() {
    let (workspace, _app_data, engine) = engine();
    let (bin, received, trash) = fake_system_trash();
    engine.set_system_trash(Some(trash));
    let mut events = engine.subscribe();
    let note = create_note(&engine, "Launch brief");
    let original = workspace.path().join(&note.value.relative_path);
    let bytes = std::fs::read(&original).unwrap();

    engine
        .delete_object(&note.value.id, &note.revision)
        .unwrap();
    // The file left the workspace before the call returned.
    assert!(!original.exists());
    // The engine works on the canonical root, which resolves /var to /private/var on macOS.
    let canonical = std::fs::canonicalize(workspace.path())
        .unwrap()
        .join(&note.value.relative_path);
    assert_eq!(*received.lock().unwrap(), [canonical]);
    assert_eq!(std::fs::read(bin.path().join("0")).unwrap(), bytes);
    assert!(
        std::fs::read_dir(workspace.path().join(".noura/trash"))
            .unwrap()
            .next()
            .is_none()
    );
    assert!(engine.get_object(&note.value.id).unwrap().is_none());
    let deleted = std::iter::from_fn(|| events.try_recv().ok())
        .find(|event| event.event_type == "object:deleted")
        .unwrap();
    assert!(deleted.payload["trashPath"].is_null());
}

#[test]
fn deleting_falls_back_to_the_workspace_trash_when_the_system_refuses() {
    let (workspace, _app_data, engine) = engine();
    engine.set_system_trash(Some(std::sync::Arc::new(|_: &std::path::Path| {
        Err(std::io::Error::other("no trash on this volume"))
    })));
    let note = create_note(&engine, "Launch brief");
    let original = workspace.path().join(&note.value.relative_path);
    let bytes = std::fs::read(&original).unwrap();

    engine
        .delete_object(&note.value.id, &note.revision)
        .unwrap();
    assert!(!original.exists());
    let batch = std::fs::read_dir(workspace.path().join(".noura/trash"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        std::fs::read(batch.join(&note.value.relative_path)).unwrap(),
        bytes
    );
    assert!(engine.get_object(&note.value.id).unwrap().is_none());
}

#[test]
fn deleting_reports_a_system_trash_failure_that_already_removed_the_file() {
    let (workspace, _app_data, engine) = engine();
    let elsewhere = tempdir().unwrap();
    let destination = elsewhere.path().join("moved.md");
    engine.set_system_trash(Some(std::sync::Arc::new(move |path: &std::path::Path| {
        std::fs::rename(path, &destination)?;
        Err(std::io::Error::other("trash metadata write failed"))
    })));
    let note = create_note(&engine, "Launch brief");

    assert!(
        engine
            .delete_object(&note.value.id, &note.revision)
            .is_err()
    );
    // Nothing lands in the workspace trash as if the move had failed cleanly.
    assert!(
        std::fs::read_dir(workspace.path().join(".noura/trash"))
            .unwrap()
            .next()
            .is_none()
    );
    assert!(elsewhere.path().join("moved.md").is_file());
}

#[test]
fn deleting_a_stale_revision_leaves_the_file_and_the_system_trash_alone() {
    let (workspace, _app_data, engine) = engine();
    let (_bin, received, trash) = fake_system_trash();
    engine.set_system_trash(Some(trash));
    let note = create_note(&engine, "Launch brief");
    let original = workspace.path().join(&note.value.relative_path);
    let edited = std::fs::read_to_string(&original)
        .unwrap()
        .replace("Body text.", "Edited outside noura.");
    std::fs::write(&original, &edited).unwrap();

    let error = engine
        .delete_object(&note.value.id, &note.revision)
        .unwrap_err();
    assert_eq!(error.code, "revision_conflict");
    assert_eq!(std::fs::read_to_string(&original).unwrap(), edited);
    assert!(received.lock().unwrap().is_empty());
}

#[test]
fn deleted_objects_stay_gone_after_an_index_rebuild() {
    let (workspace, app_data, engine) = engine();
    let (_bin, _received, trash) = fake_system_trash();
    engine.set_system_trash(Some(trash));
    let kept = create_note(&engine, "Kept");
    let deleted = create_note(&engine, "Deleted");
    engine
        .delete_object(&deleted.value.id, &deleted.revision)
        .unwrap();

    let index_path = engine.index_path().to_owned();
    drop(engine);
    std::fs::remove_file(index_path).unwrap();
    let rebuilt = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
    assert!(rebuilt.get_object(&deleted.value.id).unwrap().is_none());
    assert_eq!(
        rebuilt
            .get_object(&kept.value.id)
            .unwrap()
            .unwrap()
            .relative_path,
        kept.value.relative_path
    );
}

#[test]
fn expired_chats_go_to_the_system_trash_as_one_folder() {
    let (workspace, _app_data, engine) = engine();
    let (bin, received, trash) = fake_system_trash();
    engine.set_system_trash(Some(trash));
    let expiring = engine
        .create_chat(CreateChatInput {
            title: "Expire safely".into(),
            retention: Some(ChatRetention::Ephemeral),
            retention_days: Some(30),
        })
        .unwrap()
        .value;
    let directory = workspace
        .path()
        .join(&expiring.relative_path)
        .parent()
        .unwrap()
        .to_owned();

    let expired = engine.expire_chats("2031-01-01T00:00:00Z").unwrap();
    assert_eq!(expired, vec![expiring.id]);
    assert!(!directory.exists());
    assert_eq!(received.lock().unwrap().len(), 1);
    assert!(bin.path().join("0/chat.md").is_file());
}

#[test]
fn moving_a_file_renames_it_and_keeps_a_managed_id() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("plain.md"), "# Plain\n").unwrap();
    engine.reconcile().unwrap();
    engine.move_file("plain.md", "archive/renamed.md").unwrap();
    assert!(!workspace.path().join("plain.md").exists());
    assert_eq!(
        std::fs::read_to_string(workspace.path().join("archive/renamed.md")).unwrap(),
        "# Plain\n"
    );

    let note = create_note(&engine, "Launch brief");
    engine
        .move_file(&note.value.relative_path, "Launch brief.md")
        .unwrap();
    let moved = engine.get_object(&note.value.id).unwrap().unwrap();
    assert_eq!(moved.relative_path, "Launch brief.md");
}

#[test]
fn moving_a_file_never_overwrites_or_escapes() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("a.md"), "a").unwrap();
    std::fs::write(workspace.path().join("b.md"), "b").unwrap();
    engine.reconcile().unwrap();
    assert_eq!(
        engine.move_file("a.md", "b.md").unwrap_err().code,
        "path_exists"
    );
    assert!(engine.move_file("a.md", "../outside.md").is_err());
    assert!(engine.move_file("a.md", ".noura/a.md").is_err());
    assert!(engine.move_file("missing.md", "c.md").is_err());
    assert_eq!(
        std::fs::read_to_string(workspace.path().join("b.md")).unwrap(),
        "b"
    );
    assert_eq!(
        std::fs::read_to_string(workspace.path().join("a.md")).unwrap(),
        "a"
    );
}

#[test]
fn moving_a_file_allows_a_case_only_rename() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("note.md"), "x").unwrap();
    engine.reconcile().unwrap();
    engine.move_file("note.md", "Note.md").unwrap();
    let names: Vec<_> = std::fs::read_dir(workspace.path())
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".md"))
        .collect();
    assert_eq!(names, ["Note.md"]);
}

#[test]
fn trashing_a_path_sends_files_and_folders_to_the_system_trash() {
    let (workspace, _app_data, engine) = engine();
    let (bin, received, trash) = fake_system_trash();
    engine.set_system_trash(Some(trash));
    std::fs::create_dir_all(workspace.path().join("drafts")).unwrap();
    std::fs::write(workspace.path().join("drafts/one.md"), "one").unwrap();
    std::fs::write(workspace.path().join("loose.pdf"), "%PDF").unwrap();
    engine.reconcile().unwrap();

    assert_eq!(engine.trash_path("loose.pdf").unwrap(), None);
    assert_eq!(engine.trash_path("drafts").unwrap(), None);
    assert!(!workspace.path().join("loose.pdf").exists());
    assert!(!workspace.path().join("drafts").exists());
    assert_eq!(received.lock().unwrap().len(), 2);
    assert!(bin.path().join("1/one.md").is_file());
    assert!(engine.trash_path("").is_err());
    assert!(engine.trash_path("../elsewhere").is_err());
    assert!(engine.trash_path(".noura/workspace.yaml").is_err());
}

#[test]
fn chat_message_mutations_return_the_next_chat_revision() {
    let (_workspace, _app_data, engine) = engine();
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Chained".into(),
            retention: None,
            retention_days: None,
        })
        .unwrap();
    let mut revision = chat.revision;
    for content in ["one", "two", "three"] {
        let appended = engine
            .append_chat_user_message(AppendChatUserMessageInput {
                epoch: None,
                chat_id: chat.value.id.clone(),
                expected_chat_revision: revision.clone(),
                run_id: "run_chain".into(),
                content: content.into(),
            })
            .unwrap();
        // The next call can use the returned revision without a read.
        revision = appended.chat_revision.clone().unwrap();
        // The app reads this field as `chatRevision`.
        let json = serde_json::to_value(&appended).unwrap();
        assert_eq!(json["chatRevision"], serde_json::json!(revision));
    }
    // Starting and finishing a reply chain the same way.
    let begun = engine
        .begin_chat_assistant(BeginChatAssistantInput {
            epoch: None,
            chat_id: chat.value.id.clone(),
            run_id: "run_chain".into(),
            provider_id: "provider".into(),
            model_id: "model".into(),
            expected_chat_revision: revision.clone(),
        })
        .unwrap();
    revision = begun.chat_revision.clone().unwrap();
    let finished = engine
        .finish_chat_assistant(FinishChatAssistantInput {
            chat_id: chat.value.id.clone(),
            message_id: begun.value.id.clone(),
            content: "reply".into(),
            status: ChatMessageStatus::Completed,
            error_code: None,
            expected_chat_revision: revision,
            expected_message_revision: begun.revision.clone(),
        })
        .unwrap();
    revision = finished.chat_revision.unwrap();
    let read = engine.read_chat(&chat.value.id).unwrap();
    assert_eq!(read.chat.revision, revision);
    assert_eq!(
        read.messages
            .iter()
            .map(|message| message.content.as_str())
            .collect::<Vec<_>>(),
        vec!["one", "two", "three", "reply"]
    );
}

#[test]
fn file_operations_report_their_changes_as_the_apps_own() {
    let (_workspace, _app_data, engine) = engine();
    let note = create_note(&engine, "Launch brief");
    let mut events = engine.subscribe();
    engine
        .move_file(&note.value.relative_path, "Renamed.md")
        .unwrap();
    engine.trash_path("Renamed.md").unwrap();
    let changes: Vec<_> = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| event.event_type.starts_with("object:"))
        .collect();
    assert!(
        changes
            .iter()
            .any(|event| event.event_type == "object:moved")
    );
    assert!(
        changes
            .iter()
            .any(|event| event.event_type == "object:deleted")
    );
    for event in changes {
        assert_eq!(
            event.source,
            local_core::EventSource::Application,
            "{}",
            event.event_type
        );
    }
}

#[test]
fn moving_a_folder_allows_a_case_only_rename() {
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir_all(workspace.path().join("notes")).unwrap();
    std::fs::write(workspace.path().join("notes/a.md"), "a").unwrap();
    engine.reconcile().unwrap();
    engine.move_folder("notes", "Notes").unwrap();
    let names: Vec<_> = std::fs::read_dir(workspace.path())
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert_eq!(names, ["Notes"]);
    assert_eq!(
        std::fs::read_to_string(workspace.path().join("Notes/a.md")).unwrap(),
        "a"
    );
    std::fs::create_dir_all(workspace.path().join("other")).unwrap();
    assert_eq!(
        engine.move_folder("other", "Notes").unwrap_err().code,
        "path_exists"
    );
}

#[test]
fn raw_saves_report_a_merge_only_when_another_edit_changed_the_text() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("doc.md"), "one\n\ntwo\n").unwrap();
    engine.reconcile().unwrap();
    let base = engine.read_raw_markdown("doc.md").unwrap();

    // Another program edits the other end of the file before the save.
    std::fs::write(workspace.path().join("doc.md"), "one\n\ntwo edited\n").unwrap();
    let merged = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "doc.md".into(),
            base_revision: base.revision.clone(),
            base_body: base.body.clone(),
            local_body: "one local\n\ntwo\n".into(),
        })
        .unwrap();
    let RawSaveResult::Merged { current, .. } = merged else {
        panic!("a merge with another edit must say so: {merged:?}")
    };
    assert_eq!(current.body, "one local\n\ntwo edited\n");

    // A plain save of the current revision is not a merge.
    let saved = engine
        .save_raw_markdown(RawSaveInput {
            relative_path: "doc.md".into(),
            base_revision: current.revision.clone(),
            base_body: current.body.clone(),
            local_body: "one local \n\ntwo edited\n".into(),
        })
        .unwrap();
    assert!(matches!(saved, RawSaveResult::Saved { .. }), "{saved:?}");
}

#[test]
fn search_pages_skip_the_files_before_them_and_count_every_match() {
    let (workspace, _app_data, engine) = engine();
    for index in 0..7 {
        std::fs::write(
            workspace.path().join(format!("Plum {index}.md")),
            format!("# Plum {index}\n\nplums\n"),
        )
        .unwrap();
    }
    std::fs::write(workspace.path().join("Pear.md"), "# Pear\n\npears\n").unwrap();
    engine.reconcile().unwrap();
    let input = SearchInput {
        query: "plum".into(),
        limit: Some(3),
        ..Default::default()
    };
    let paths = |page: &[local_core::SearchResult]| -> Vec<String> {
        page.iter().map(|hit| hit.relative_path.clone()).collect()
    };

    assert_eq!(engine.search_count(&input).unwrap(), 7);
    let first = engine.search_page(&input, 0).unwrap();
    assert_eq!(paths(&first), paths(&engine.search(&input).unwrap()));
    let second = engine.search_page(&input, 3).unwrap();
    let third = engine.search_page(&input, 6).unwrap();
    assert_eq!((first.len(), second.len(), third.len()), (3, 3, 1));
    let mut every: Vec<String> = [first, second, third]
        .iter()
        .flat_map(|page| paths(page))
        .collect();
    let all = engine
        .search(&SearchInput {
            limit: Some(50),
            ..input.clone()
        })
        .unwrap();
    assert_eq!(every, paths(&all), "the pages follow the ranking");
    every.sort();
    every.dedup();
    assert_eq!(every.len(), 7);
    // The filters count too.
    let in_folder = SearchInput {
        folder: Some("Elsewhere".into()),
        ..input.clone()
    };
    assert_eq!(engine.search_count(&in_folder).unwrap(), 0);
    // Past the last match, a page is empty.
    assert!(engine.search_page(&input, 9).unwrap().is_empty());
}

/// macOS reports a file another app renames as two events, one for each
/// name. They come together, in either order in two batches, or one of them
/// never comes. Whichever comes first, one poll follows the rename: the
/// object keeps its ID, lists once, and never counts as deleted.
#[test]
fn one_report_of_either_name_follows_a_rename() {
    let orders: [&[&[&str]]; 5] = [
        &[&["Tasks/Weed.md", "Tasks/Rake.md"]],
        &[&["Tasks/Weed.md"], &["Tasks/Rake.md"]],
        &[&["Tasks/Rake.md"], &["Tasks/Weed.md"]],
        &[&["Tasks/Weed.md"]],
        &[&["Tasks/Rake.md"]],
    ];
    for order in orders {
        let (_workspace, _app_data, engine) = engine();
        engine.force_watch_fault(WatchFault::Silent);
        let task = task_at(&engine, "Tasks/Weed.md", "");
        engine.reconcile().unwrap();
        engine.current_entries().unwrap();
        let version = engine.settled_files_version();
        let mut events = engine.subscribe();
        std::fs::rename(
            engine.root().join("Tasks/Weed.md"),
            engine.root().join("Tasks/Rake.md"),
        )
        .unwrap();
        for (poll, paths) in order.iter().enumerate() {
            report(&engine, paths);
            let what = format!("{order:?}, poll {poll}");
            assert_eq!(
                tasks(&engine),
                [(task.id.clone(), "Tasks/Rake.md".to_owned())],
                "{what}"
            );
            let listing = engine.current_entries().unwrap();
            let files: Vec<_> = listing
                .entries
                .iter()
                .filter(|entry| entry.object_id.is_some())
                .map(|entry| entry.relative_path.as_str())
                .collect();
            assert_eq!(files, ["Tasks/Rake.md"], "{what}");
            assert_ne!(engine.settled_files_version(), version, "{what}");
        }
        while let Ok(event) = events.try_recv() {
            assert_ne!(event.event_type, "object:deleted", "{order:?}");
        }
    }
}

/// A file without an ID follows too: the poll that hears it left its old
/// path names the new one, and the index never misses it.
#[test]
fn a_plain_file_is_found_where_another_app_moved_it() {
    let (_workspace, _app_data, engine) = engine();
    engine.force_watch_fault(WatchFault::Silent);
    std::fs::write(engine.root().join("Photo.png"), "png").unwrap();
    engine.reconcile().unwrap();
    std::fs::create_dir(engine.root().join("Garden")).unwrap();
    std::fs::rename(
        engine.root().join("Photo.png"),
        engine.root().join("Garden/Rose.png"),
    )
    .unwrap();
    engine.inject_watch_event(vec![engine.root().join("Photo.png")]);
    let changed = engine
        .poll_external_changes(Duration::from_millis(50))
        .unwrap();
    assert_eq!(changed, ["Garden/Rose.png", "Photo.png"]);
}
