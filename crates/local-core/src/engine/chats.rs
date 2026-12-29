//! Chats and their messages, stored as Markdown files under the workspace.

use std::time::{Duration, Instant};

use workspace_format::chat_files::{CHAT_FILES_FOLDER, CHATS_FOLDER};

use super::*;

/// How long a chat waits to try recovery again after a failure, when no file
/// changed. Each try walks the workspace with every file change held off.
const CHAT_RECOVERY_RETRY: Duration = Duration::from_secs(5);

/// Whether the file at `path` is in the folder chats go in.
pub(super) fn in_chats_folder(path: &str) -> bool {
    path.split_once('/')
        .is_some_and(|(top, _)| top.eq_ignore_ascii_case(CHATS_FOLDER))
}

/// A chat recovery that failed, and how things stood just after.
#[derive(Debug, Clone, Copy)]
pub(super) struct FailedChatRecovery {
    at: Instant,
    changes: ChangeCounts,
}

impl WorkspaceEngine {
    pub fn create_chat(&self, input: CreateChatInput) -> Result<MutationResult<Chat>> {
        self.create_chat_with_id(&new_object_id("chat"), input)
    }

    /// Create the chat `input` describes under the stable ID `id`, which a
    /// caller handed out before the chat's first file: a chat ID such as
    /// [`new_object_id`] makes. Fails with `identity_conflict` when a
    /// chat already holds the ID.
    pub fn create_chat_with_id(
        &self,
        id: &str,
        input: CreateChatInput,
    ) -> Result<MutationResult<Chat>> {
        self.create_orb_chat_with_id(id, None, input)
    }

    /// Create the chat `input` describes under the stable ID `id`, as
    /// [`Self::create_chat_with_id`] does, as the thread of the Orb
    /// `orb_id`, or as a plain chat without one.
    pub fn create_orb_chat_with_id(
        &self,
        id: &str,
        orb_id: Option<&str>,
        input: CreateChatInput,
    ) -> Result<MutationResult<Chat>> {
        if orb_id.is_some_and(|orb_id| !valid_object_id(orb_id, "orb")) {
            return Err(CoreError::validation(
                "invalid_orb_id",
                "The Orb stable ID is invalid",
                "chat_create",
            ));
        }
        if !valid_object_id(id, "chat") {
            return Err(CoreError::validation(
                "invalid_chat_id",
                "The chat stable ID is invalid",
                "chat_create",
            ));
        }
        let title = validate_chat_title(&input.title, "chat_create")?;
        let retention = input.retention.unwrap_or(ChatRetention::Permanent);
        validate_retention(retention, input.retention_days, "chat_create")?;
        if self.get_object(id)?.is_some() {
            return Err(CoreError::new(
                "identity_conflict",
                ErrorCategory::Conflict,
                "A chat already holds this stable ID",
                "chat_create",
            ));
        }
        let now = now_rfc3339();
        let folder = self.new_chat_folder(id, title)?;
        let id = id.to_owned();
        let mut chat = Chat {
            id,
            title: title.into(),
            orb_id: orb_id.map(str::to_owned),
            relative_path: format!("{folder}/chat.md"),
            revision: String::new(),
            created: now.clone(),
            updated: now,
            retention,
            retention_days: input.retention_days,
            properties: BTreeMap::new(),
        };
        let _guard = self.write_lock("chat_create")?;
        let (index_status, warnings) = self.write_chat_unlocked(&mut chat, None, "chat_create")?;
        self.emit_chat_event(
            "chat:created",
            &chat,
            EventSource::Application,
            serde_json::json!({}),
        );
        Ok(MutationResult {
            value: chat.clone(),
            revision: chat.revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: None,
        })
    }

    /// The folder [`Self::create_chat_with_id`] gives a chat titled `title`
    /// under the stable ID `id`, for the files its first message attaches.
    pub fn new_chat_folder(&self, id: &str, title: &str) -> Result<String> {
        if !valid_object_id(id, "chat") {
            return Err(CoreError::validation(
                "invalid_chat_id",
                "The chat stable ID is invalid",
                "chat_create",
            ));
        }
        let slug = slug::slugify(validate_chat_title(title, "chat_create")?);
        let slug = if slug.is_empty() { "untitled" } else { &slug };
        let chat = crate::path::match_existing_folder_case(
            &self.root,
            &format!("{CHATS_FOLDER}/{slug}--{}/chat.md", &id[id.len() - 6..]),
        );
        Ok(chat.trim_end_matches("/chat.md").to_owned())
    }

    pub fn change_chat_retention(
        &self,
        input: ChangeChatRetentionInput,
    ) -> Result<MutationResult<Chat>> {
        validate_retention(
            input.retention,
            input.retention_days,
            "chat_change_retention",
        )?;
        let mut chat = self.read_canonical_chat(&input.chat_id, "chat_change_retention")?;
        let _guard = self.write_lock("chat_change_retention")?;
        self.check_chat_revision_unlocked(
            &chat,
            &input.expected_chat_revision,
            "chat_change_retention",
        )?;
        chat.retention = input.retention;
        chat.retention_days = input.retention_days;
        chat.updated = now_rfc3339();
        let (index_status, warnings) = self.write_chat_unlocked(
            &mut chat,
            Some(&input.expected_chat_revision),
            "chat_change_retention",
        )?;
        self.emit_chat_event(
            "chat:retention-changed",
            &chat,
            EventSource::Application,
            serde_json::json!({}),
        );
        Ok(MutationResult {
            value: chat.clone(),
            revision: chat.revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: None,
        })
    }

    pub fn rename_chat(&self, input: RenameChatInput) -> Result<MutationResult<Chat>> {
        let title = validate_chat_title(&input.title, "chat_rename")?;
        let mut chat = self.read_canonical_chat(&input.chat_id, "chat_rename")?;
        let _guard = self.write_lock("chat_rename")?;
        self.check_chat_revision_unlocked(&chat, &input.expected_chat_revision, "chat_rename")?;
        chat.title = title.into();
        chat.updated = now_rfc3339();
        let (index_status, warnings) = self.write_chat_unlocked(
            &mut chat,
            Some(&input.expected_chat_revision),
            "chat_rename",
        )?;
        self.emit_chat_event(
            "chat:renamed",
            &chat,
            EventSource::Application,
            serde_json::json!({}),
        );
        Ok(MutationResult {
            value: chat.clone(),
            revision: chat.revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: None,
        })
    }

    pub fn list_chats(&self) -> Result<Vec<Chat>> {
        self.reconcile_if_needed()?;
        let objects = self.query_objects(Some("chat"))?;
        let mut chats = Vec::with_capacity(objects.len());
        for object in objects {
            let path = resolve_for_write(&self.root, &object.relative_path, "chat_list")?;
            let bytes = read_downloaded(&path, &object.relative_path, "chat_list")?;
            // A chat file that breaks the chat rules stays as it is and out
            // of the list, so one file edited by hand hides no other chat.
            let chat = match parse_chat(&object.relative_path, &bytes) {
                Ok(chat) => chat,
                Err(error) if error.code == "invalid_chat_markdown" => {
                    tracing::warn!(message = %error.message, "a chat file breaks the chat rules");
                    continue;
                }
                Err(error) => return Err(error),
            };
            let Ok(updated) = parse_chat_timestamp(&chat.updated, "chat_list") else {
                continue;
            };
            chats.push((updated, chat));
        }
        chats.sort_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then_with(|| left.1.id.cmp(&right.1.id))
        });
        Ok(chats.into_iter().map(|(_, chat)| chat).collect())
    }

    pub fn read_chat(&self, id: &str) -> Result<ChatRead> {
        let chat = self.read_canonical_chat(id, "chat_read")?;
        let messages = match self.read_chat_messages(id) {
            Ok(messages) => messages,
            // The index pointed at a message file that moved or vanished
            // before the watcher reported it: walk once and read again.
            Err(error) if error.code == "filesystem_error" => {
                self.reconcile()?;
                self.read_chat_messages(id)?
            }
            Err(error) => return Err(error),
        };
        Ok(ChatRead { chat, messages })
    }

    /// Where the plan of the chat `id` lives: `Plan.md` in the chat's
    /// folder.
    pub fn chat_plan_path(&self, id: &str) -> Result<String> {
        let chat = self.read_canonical_chat(id, "chat_plan")?;
        Ok(match chat.relative_path.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{}", workspace_format::plan::PLAN_FILE),
            None => workspace_format::plan::PLAN_FILE.to_owned(),
        })
    }

    /// The plan of the chat `id`, as its file holds it now, or none before
    /// a run wrote one.
    pub fn read_chat_plan(&self, id: &str) -> Result<Option<RawMarkdownRead>> {
        let relative = self.chat_plan_path(id)?;
        match self.read_raw_markdown(&relative) {
            Ok(read) => Ok(Some(read)),
            Err(error) if error.code == "raw_markdown_missing" => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Replace the plan of the chat `id` with `text` and return its path
    /// once the bytes are on disk. The plan belongs to the chat, so a run's
    /// activity log doesn't list it and Undo run leaves it.
    pub fn write_chat_plan(&self, id: &str, text: &str) -> Result<String> {
        const OPERATION: &str = "chat_plan";
        let relative = self.chat_plan_path(id)?;
        let path = resolve_for_write(&self.root, &relative, OPERATION)?;
        let guard = self.write_lock(OPERATION)?;
        let created = std::fs::symlink_metadata(&path).is_err();
        let bytes = text.as_bytes();
        self.expect_own_write(&relative, Some(&markdown::revision(bytes)));
        atomic_write_checked(&self.root, Path::new(&relative), bytes, None, OPERATION)
            .inspect_err(|_| self.forget_own_write(&relative))?;
        if created {
            drop(guard);
            self.reconcile_after_change(OPERATION, Some(std::slice::from_ref(&relative)));
            self.announce_own_change(&[&relative]);
        } else {
            self.reindex_raw_markdown(&relative, bytes, OPERATION)?;
            drop(guard);
            self.emit(
                "file:changed",
                EventSource::Application,
                serde_json::json!({ "paths": [relative] }),
            );
        }
        Ok(relative)
    }

    /// Messages of one chat, found through the index's `chat_id` relation and
    /// read from their files, oldest first.
    fn read_chat_messages(&self, id: &str) -> Result<Vec<ChatMessage>> {
        let paths = self
            .index
            .lock()
            .map_err(|_| lock_error("chat_read"))?
            .chat_message_paths(id)?;
        self.read_chat_message_files(id, paths, "chat_read")
    }

    /// The messages of chat `id` among the files at `paths`, in the order of
    /// their places: oldest first, then the ones that wait.
    fn read_chat_message_files(
        &self,
        id: &str,
        paths: Vec<String>,
        operation: &str,
    ) -> Result<Vec<ChatMessage>> {
        let mut messages = Vec::with_capacity(paths.len());
        for relative in paths {
            let path = resolve_for_write(&self.root, &relative, operation)?;
            let bytes = read_downloaded(&path, &relative, operation)?;
            // A message file that breaks the chat rules stays as it is and
            // out of the chat, which still reads.
            let message = match parse_chat_message(&relative, &bytes) {
                Ok(message) => message,
                Err(error) if error.code == "invalid_chat_markdown" => {
                    tracing::warn!(message = %error.message, "a chat message file breaks the chat rules");
                    continue;
                }
                Err(error) => return Err(error),
            };
            if message.chat_id != id {
                continue;
            }
            messages.push(message);
        }
        messages.sort_by(|left, right| left.place().cmp(&right.place()));
        Ok(messages)
    }

    pub fn append_chat_user_message(
        &self,
        input: AppendChatUserMessageInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::User,
            ChatMessageStatus::Completed,
            input.content,
            input.run_id,
            None,
            None,
            None,
            None,
            None,
            input.epoch,
            false,
            "chat:message-appended",
            "chat_append_user_message",
        )
    }

    /// Append a message of yours that waits until a run gives it to the
    /// model, with [`Self::give_chat_message`].
    pub fn append_pending_chat_message(
        &self,
        input: AppendChatUserMessageInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::User,
            ChatMessageStatus::Completed,
            input.content,
            input.run_id,
            None,
            None,
            None,
            None,
            None,
            input.epoch,
            true,
            "chat:message-appended",
            "chat_append_pending_message",
        )
    }

    /// The chat and the run of each message that waits in the workspace, as
    /// the index lists them, for a look at what a quit left.
    pub fn pending_chat_messages(&self) -> Result<Vec<(String, String)>> {
        let waiting = self.query_objects_filtered(&crate::ObjectFilter {
            object_type: Some("chat-message".into()),
            property: Some(crate::PropertyValue {
                name: "pending".into(),
                value: true.into(),
            }),
            ..crate::ObjectFilter::default()
        })?;
        let text = |object: &WorkspaceObject, name: &str| {
            object.properties.get(name)?.as_str().map(str::to_owned)
        };
        Ok(waiting
            .iter()
            .filter_map(|object| Some((text(object, "chat_id")?, text(object, "run_id")?)))
            .collect())
    }

    /// Make a message of yours that waits one of the run `input` names,
    /// placed now in the chat.
    pub fn give_chat_message(
        &self,
        input: GiveChatMessageInput,
    ) -> Result<MutationResult<ChatMessage>> {
        let operation = "chat_give_message";
        let chat = self.read_canonical_chat(&input.chat_id, operation)?;
        let mut message = self.read_canonical_chat_message(&input.message_id, operation)?;
        if message.chat_id != chat.id || !message.pending() {
            return Err(CoreError::validation(
                "chat_message_not_pending",
                "Only a chat's pending messages can be given",
                operation,
            ));
        }
        message.give(now_rfc3339());
        message.run_id = input.run_id;
        message.epoch = input.epoch;
        let revision = message.revision.clone();
        self.rewrite_chat_message(
            chat,
            message,
            &input.expected_chat_revision,
            &revision,
            "chat:message-given",
            operation,
        )
    }

    pub fn begin_chat_assistant(
        &self,
        input: BeginChatAssistantInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::Assistant,
            ChatMessageStatus::InProgress,
            String::new(),
            input.run_id,
            Some(input.provider_id),
            Some(input.model_id),
            None,
            None,
            None,
            input.epoch,
            false,
            "chat:assistant-began",
            "chat_begin_assistant",
        )
    }

    pub fn finish_chat_assistant(
        &self,
        input: FinishChatAssistantInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.finish_chat_message(
            &input.chat_id,
            &input.message_id,
            &input.expected_chat_revision,
            &input.expected_message_revision,
            ChatMessageKind::Assistant,
            input.content,
            input.status,
            input.error_code,
            "chat:assistant-finished",
            "chat_finish_assistant",
        )
    }

    pub fn begin_chat_tool_call(
        &self,
        input: BeginChatToolCallInput,
    ) -> Result<MutationResult<ChatMessage>> {
        validate_tool_fields(
            &input.tool_call_id,
            &input.tool_name,
            "chat_begin_tool_call",
        )?;
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::ToolCall,
            ChatMessageStatus::InProgress,
            input.content,
            input.run_id,
            None,
            None,
            Some(input.tool_call_id),
            Some(input.tool_name),
            None,
            input.epoch,
            false,
            "chat:tool-call-began",
            "chat_begin_tool_call",
        )
    }

    pub fn finish_chat_tool_call(
        &self,
        input: FinishChatToolCallInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.finish_chat_message(
            &input.chat_id,
            &input.message_id,
            &input.expected_chat_revision,
            &input.expected_message_revision,
            ChatMessageKind::ToolCall,
            input.content,
            input.status,
            input.error_code,
            "chat:tool-call-finished",
            "chat_finish_tool_call",
        )
    }

    pub fn append_chat_tool_result(
        &self,
        input: AppendChatToolResultInput,
    ) -> Result<MutationResult<ChatMessage>> {
        validate_tool_fields(
            &input.tool_call_id,
            &input.tool_name,
            "chat_append_tool_result",
        )?;
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::ToolResult,
            ChatMessageStatus::Completed,
            input.content,
            input.run_id,
            None,
            None,
            Some(input.tool_call_id),
            Some(input.tool_name),
            None,
            input.epoch,
            false,
            "chat:tool-result-appended",
            "chat_append_tool_result",
        )
    }

    pub fn append_chat_context_summary(
        &self,
        input: AppendChatContextSummaryInput,
    ) -> Result<MutationResult<ChatMessage>> {
        self.append_chat_message(
            &input.chat_id,
            &input.expected_chat_revision,
            ChatMessageKind::ContextSummary,
            ChatMessageStatus::Completed,
            input.content,
            input.run_id,
            None,
            None,
            None,
            None,
            Some(input.summarizes_through_message_id),
            input.epoch,
            false,
            "chat:context-summary-appended",
            "chat_append_context_summary",
        )
    }

    /// Settle the messages of `id` that a dead run left in progress. Between
    /// a failed try and the next, which waits for a file change or
    /// [`CHAT_RECOVERY_RETRY`], the messages read as they stand.
    pub fn recover_interrupted_chat(&self, id: &str) -> Result<ChatRead> {
        let read = self.read_chat(id)?;
        if !read
            .messages
            .iter()
            .any(|message| message.status == ChatMessageStatus::InProgress)
        {
            self.failed_chat_recoveries_guard().remove(id);
            return Ok(read);
        }
        if self.chat_recovery_waits(id) {
            return Ok(read);
        }
        // What this writes lasts, and an index behind the files would call
        // a tool call interrupted beside its result. Another thread's walk
        // can leave the index behind with nothing marked stale, so walk
        // here. The walk takes the write lock, so it comes before it.
        let recovered = self.reconcile().and_then(|()| {
            #[cfg(any(test, feature = "test-hooks"))]
            self.chat_recovery_checkpoint(ChatRecoveryPoint::BeforeWriteLock);
            self.settle_interrupted_chat(id)
        });
        let changes = self.change_counts();
        let mut failed = self.failed_chat_recoveries_guard();
        if recovered.is_ok() {
            failed.remove(id);
        } else {
            let at = Instant::now();
            failed.insert(id.to_owned(), FailedChatRecovery { at, changes });
        }
        recovered
    }

    /// Whether `id` failed recovery so lately, with no file changed since,
    /// that another try would only walk the workspace to fail again.
    fn chat_recovery_waits(&self, id: &str) -> bool {
        let mut failed = self.failed_chat_recoveries_guard();
        let Some(last) = failed.get(id) else {
            return false;
        };
        if last.at.elapsed() < CHAT_RECOVERY_RETRY && last.changes == self.change_counts() {
            return true;
        }
        failed.remove(id);
        false
    }

    fn failed_chat_recoveries_guard(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<String, FailedChatRecovery>> {
        self.failed_chat_recoveries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// Test hook: make the failed recovery of `id` as old as `age`.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn age_failed_chat_recovery_for_testing(&self, id: &str, age: Duration) {
        if let Some(last) = self.failed_chat_recoveries_guard().get_mut(id) {
            last.at = Instant::now()
                .checked_sub(age)
                .expect("the clock reaches back that far");
        }
    }

    /// Decide and write under one hold of the write lock, so nothing the
    /// decision read can change before the write.
    fn settle_interrupted_chat(&self, id: &str) -> Result<ChatRead> {
        let operation = "chat_recover_interrupted";
        let _guard = self.write_lock(operation)?;
        self.replay_chat_mutations_unlocked()?;
        let mut read = self.read_chat_unlocked(id, operation)?;
        #[cfg(any(test, feature = "test-hooks"))]
        self.chat_recovery_checkpoint(ChatRecoveryPoint::AfterDecidingRead);
        let completed_tool_results = read
            .messages
            .iter()
            .filter(|message| {
                message.kind == ChatMessageKind::ToolResult
                    && message.status == ChatMessageStatus::Completed
            })
            .cloned()
            .collect::<Vec<_>>();
        let interrupted = read
            .messages
            .iter_mut()
            .filter(|message| message.status == ChatMessageStatus::InProgress)
            .collect::<Vec<_>>();
        if interrupted.is_empty() {
            return Ok(read);
        }
        for message in interrupted {
            let mut recovered = message.clone();
            recovered.status = if completed_tool_results
                .iter()
                .any(|result| tool_result_completes_call(result, &recovered))
            {
                ChatMessageStatus::Completed
            } else {
                ChatMessageStatus::Interrupted
            };
            recovered.updated = now_rfc3339();
            let expected_chat_revision = read.chat.revision.clone();
            self.check_chat_revision_unlocked(&read.chat, &expected_chat_revision, operation)?;
            self.check_chat_message_revision_unlocked(message, &message.revision, operation)?;
            read.chat.updated = now_rfc3339();
            self.commit_chat_mutation_unlocked(
                &mut read.chat,
                Some(&expected_chat_revision),
                &mut recovered,
                Some(&message.revision),
                operation,
            )?;
            *message = recovered;
        }
        self.emit_chat_event(
            "chat:recovered",
            &read.chat,
            EventSource::Application,
            serde_json::json!({ "interruptedMessages": read.messages.iter().filter(|message| message.status == ChatMessageStatus::Interrupted).count() }),
        );
        Ok(read)
    }

    /// [`Self::read_chat`] for a caller that holds the write lock, which a
    /// walk or a replay would take again. The index finds the chat, and the
    /// messages come from what the index lists and what the chat's folder
    /// holds, so a message the index hasn't seen counts.
    fn read_chat_unlocked(&self, id: &str, operation: &str) -> Result<ChatRead> {
        let (location, mut paths) = {
            let index = self.index.lock().map_err(|_| lock_error(operation))?;
            (index.object_location(id)?, index.chat_message_paths(id)?)
        };
        let not_found =
            || CoreError::validation("chat_not_found", "The chat does not exist", operation);
        let (relative, _) = location.ok_or_else(not_found)?;
        let path = resolve_for_write(&self.root, &relative, operation)?;
        let bytes = read_downloaded(&path, &relative, operation)?;
        let chat = parse_chat(&relative, &bytes)?;
        if chat.id != id {
            return Err(not_found());
        }
        paths.retain(|relative| {
            let path = self.root.join(relative);
            path.exists() || icloud_placeholder(&path).exists()
        });
        if let Some((directory, _)) = relative.rsplit_once('/') {
            let messages = format!("{directory}/messages");
            self.collect_chat_message_paths(&messages, &mut paths, operation)?;
        }
        paths.sort();
        paths.dedup();
        let messages = self.read_chat_message_files(id, paths, operation)?;
        Ok(ChatRead { chat, messages })
    }

    /// Add the chat message files under the workspace-relative `directory`.
    fn collect_chat_message_paths(
        &self,
        directory: &str,
        paths: &mut Vec<String>,
        operation: &str,
    ) -> Result<()> {
        let path = self.root.join(directory);
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(CoreError::io(error, operation, path.to_str())),
        };
        for entry in entries {
            let entry = entry.map_err(|error| CoreError::io(error, operation, path.to_str()))?;
            let file_type = entry
                .file_type()
                .map_err(|error| CoreError::io(error, operation, entry.path().to_str()))?;
            let name = entry.file_name();
            // A name that isn't UTF-8 can't be a message this app wrote.
            let Some(name) = name.to_str() else {
                continue;
            };
            let child = format!("{directory}/{name}");
            if file_type.is_dir() {
                self.collect_chat_message_paths(&child, paths, operation)?;
            } else if file_type.is_file()
                && name.starts_with("chat-message_")
                && name.ends_with(".md")
            {
                paths.push(child);
            }
        }
        Ok(())
    }

    pub fn expire_chats(&self, now: &str) -> Result<Vec<String>> {
        let now = now.parse::<jiff::Timestamp>().map_err(|_| {
            CoreError::validation(
                "invalid_timestamp",
                "Expiry time must be an RFC 3339 timestamp",
                "chat_expire",
            )
        })?;
        let chats = self.list_chats()?;
        let _guard = self.write_lock("chat_expire")?;
        self.replay_chat_mutations_unlocked()?;
        let mut expired = Vec::new();
        for chat in chats {
            let Some(days) = chat.retention_days else {
                continue;
            };
            // Its intent still needs these files.
            if self.stuck_chat_mutation_error(&chat, true).is_some() {
                continue;
            }
            let created = chat.created.parse::<jiff::Timestamp>().map_err(|_| {
                CoreError::validation(
                    "invalid_timestamp",
                    "Chat creation time must be an RFC 3339 timestamp",
                    "chat_expire",
                )
            })?;
            let expires_at = created
                .checked_add(jiff::SignedDuration::from_hours(i64::from(days) * 24))
                .map_err(|_| {
                    CoreError::validation(
                        "invalid_timestamp",
                        "Chat retention period is invalid",
                        "chat_expire",
                    )
                })?;
            if expires_at > now || !self.expire_chat_directory(&chat, expires_at)? {
                continue;
            }
            expired.push(chat.id.clone());
            self.emit_chat_event(
                "chat:expired",
                &chat,
                EventSource::Application,
                serde_json::json!({}),
            );
        }
        drop(_guard);
        if !expired.is_empty() {
            self.reconcile()?;
        }
        Ok(expired)
    }

    fn read_canonical_chat(&self, id: &str, operation: &str) -> Result<Chat> {
        if !valid_object_id(id, "chat") {
            return Err(CoreError::validation(
                "invalid_chat_id",
                "The chat ID is invalid",
                operation,
            ));
        }
        let Some((object, bytes)) = self
            .read_canonical_file(id, operation)?
            .filter(|(object, _)| object.object_type == "chat")
        else {
            return Err(CoreError::validation(
                "chat_not_found",
                "The chat does not exist",
                operation,
            ));
        };
        let chat = parse_chat(&object.relative_path, &bytes)?;
        match self.stuck_chat_mutation_error(&chat, false) {
            Some(error) => Err(error),
            None => Ok(chat),
        }
    }

    fn read_canonical_chat_message(&self, id: &str, operation: &str) -> Result<ChatMessage> {
        if !valid_object_id(id, "chat-message") {
            return Err(CoreError::validation(
                "invalid_chat_message_id",
                "The chat message ID is invalid",
                operation,
            ));
        }
        let Some((object, bytes)) = self
            .read_canonical_file(id, operation)?
            .filter(|(object, _)| object.object_type == "chat-message")
        else {
            return Err(CoreError::validation(
                "chat_message_not_found",
                "The chat message does not exist",
                operation,
            ));
        };
        parse_chat_message(&object.relative_path, &bytes)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The durable message append contract carries all canonical message fields without a second transient input type"
    )]
    fn append_chat_message(
        &self,
        chat_id: &str,
        expected_chat_revision: &str,
        kind: ChatMessageKind,
        status: ChatMessageStatus,
        mut content: String,
        run_id: String,
        provider_id: Option<String>,
        model_id: Option<String>,
        tool_call_id: Option<String>,
        tool_name: Option<String>,
        summarizes_through_message_id: Option<String>,
        epoch: Option<u64>,
        pending: bool,
        event: &str,
        operation: &str,
    ) -> Result<MutationResult<ChatMessage>> {
        if matches!(
            &kind,
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
        ) {
            content = crate::chat::canonical_json(&content, operation)?;
        }
        let mut chat = self.read_canonical_chat(chat_id, operation)?;
        if let Some(summary_id) = &summarizes_through_message_id {
            let summarized = self.read_canonical_chat_message(summary_id, operation)?;
            if summarized.chat_id != chat.id {
                return Err(CoreError::validation(
                    "chat_message_mismatch",
                    "The summarized message belongs to another chat",
                    operation,
                ));
            }
        }
        let now = now_rfc3339();
        // The run's write lease epoch travels in `epoch`, set by each caller.
        let id = new_object_id("chat-message");
        let date = now.get(..10).ok_or_else(|| {
            CoreError::validation(
                "invalid_timestamp",
                "The current timestamp is invalid",
                operation,
            )
        })?;
        let parent = Path::new(&chat.relative_path).parent().ok_or_else(|| {
            CoreError::validation("invalid_chat_path", "The chat path is invalid", operation)
        })?;
        let relative_path = parent
            .join("messages")
            .join(date)
            .join(format!("{id}.md"))
            .to_str()
            .map(|value| value.replace(std::path::MAIN_SEPARATOR, "/"))
            .ok_or_else(|| {
                CoreError::validation(
                    "non_utf8_path",
                    "The chat message path is not UTF-8",
                    operation,
                )
            })?;
        // The chat's mark reaches the disk before the text does.
        let sources =
            self.sources_of_message(&chat.relative_path, &kind, tool_name.as_deref(), &content);
        if let Some(folder) = parent.to_str() {
            self.keep_here(folder, here::WHOLE_FOLDER, None, &sources)?;
        }
        let content_type = if matches!(
            &kind,
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
        ) {
            "application/json".into()
        } else {
            "text/markdown".into()
        };
        let mut message = ChatMessage {
            id,
            chat_id: chat_id.into(),
            run_id,
            kind,
            status,
            content_type,
            content,
            relative_path,
            revision: String::new(),
            created: now.clone(),
            updated: now.clone(),
            provider_id,
            model_id,
            tool_call_id,
            tool_name,
            error_code: None,
            summarizes_through_message_id,
            epoch,
            properties: BTreeMap::new(),
        };
        if pending {
            message.wait();
        }
        crate::chat::validate_message_shape(&message, operation)?;
        let _guard = self.write_lock(operation)?;
        self.check_chat_revision_unlocked(&chat, expected_chat_revision, operation)?;
        chat.updated = now;
        let (chat_index_status, message_index_status, warnings) = self
            .commit_chat_mutation_unlocked(
                &mut chat,
                Some(expected_chat_revision),
                &mut message,
                None,
                operation,
            )?;
        let index_status = if matches!(message_index_status, IndexStatus::RepairPending)
            || matches!(chat_index_status, IndexStatus::RepairPending)
        {
            IndexStatus::RepairPending
        } else {
            IndexStatus::Updated
        };
        self.emit_chat_event(
            event,
            &chat,
            EventSource::Application,
            serde_json::json!({
                "messageId": message.id,
                "messagePath": message.relative_path,
                "messageRevision": message.revision,
            }),
        );
        Ok(MutationResult {
            value: message.clone(),
            revision: message.revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: Some(chat.revision),
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The durable message finish contract checks both canonical revisions and preserves explicit lifecycle context"
    )]
    fn finish_chat_message(
        &self,
        chat_id: &str,
        message_id: &str,
        expected_chat_revision: &str,
        expected_message_revision: &str,
        expected_kind: ChatMessageKind,
        content: String,
        status: ChatMessageStatus,
        error_code: Option<String>,
        event: &str,
        operation: &str,
    ) -> Result<MutationResult<ChatMessage>> {
        let chat = self.read_canonical_chat(chat_id, operation)?;
        let mut message = self.read_canonical_chat_message(message_id, operation)?;
        if message.chat_id != chat.id || message.kind != expected_kind {
            return Err(CoreError::validation(
                "chat_message_mismatch",
                "The chat message does not match this operation",
                operation,
            ));
        }
        if message.status != ChatMessageStatus::InProgress {
            return Err(CoreError::validation(
                "chat_message_not_in_progress",
                "Only in-progress chat messages can be finished",
                operation,
            ));
        }
        if !matches!(
            &status,
            ChatMessageStatus::Completed
                | ChatMessageStatus::Cancelled
                | ChatMessageStatus::Failed
                | ChatMessageStatus::Interrupted
        ) {
            return Err(CoreError::validation(
                "chat_message_not_terminal",
                "Finished chat messages require a terminal status",
                operation,
            ));
        }
        message.content = if matches!(
            &message.kind,
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
        ) {
            crate::chat::canonical_json(&content, operation)?
        } else {
            content
        };
        message.status = status;
        message.error_code = error_code;
        self.rewrite_chat_message(
            chat,
            message,
            expected_chat_revision,
            expected_message_revision,
            event,
            operation,
        )
    }

    /// Write `message` over its file, and `chat` as changed now, while both
    /// still hold the revisions given.
    fn rewrite_chat_message(
        &self,
        mut chat: Chat,
        mut message: ChatMessage,
        expected_chat_revision: &str,
        expected_message_revision: &str,
        event: &str,
        operation: &str,
    ) -> Result<MutationResult<ChatMessage>> {
        crate::chat::validate_message_shape(&message, operation)?;
        let _guard = self.write_lock(operation)?;
        self.check_chat_revision_unlocked(&chat, expected_chat_revision, operation)?;
        self.check_chat_message_revision_unlocked(&message, expected_message_revision, operation)?;
        chat.updated = now_rfc3339();
        message.updated = now_rfc3339();
        let (chat_index_status, message_index_status, warnings) = self
            .commit_chat_mutation_unlocked(
                &mut chat,
                Some(expected_chat_revision),
                &mut message,
                Some(expected_message_revision),
                operation,
            )?;
        let index_status = if matches!(message_index_status, IndexStatus::RepairPending)
            || matches!(chat_index_status, IndexStatus::RepairPending)
        {
            IndexStatus::RepairPending
        } else {
            IndexStatus::Updated
        };
        self.emit_chat_event(
            event,
            &chat,
            EventSource::Application,
            serde_json::json!({
                "messageId": message.id,
                "messagePath": message.relative_path,
                "messageRevision": message.revision,
            }),
        );
        Ok(MutationResult {
            value: message.clone(),
            revision: message.revision,
            durability: "committed".into(),
            index_status,
            warnings,
            chat_revision: Some(chat.revision),
        })
    }

    fn write_chat_unlocked(
        &self,
        chat: &mut Chat,
        expected_revision: Option<&str>,
        operation: &str,
    ) -> Result<(IndexStatus, Vec<CoreWarning>)> {
        let relative = crate::path::validate_relative(&chat.relative_path, operation)?;
        let destination = resolve_for_write(&self.root, &chat.relative_path, operation)?;
        if let Some(expected) = expected_revision {
            let current = read_downloaded(&destination, &chat.relative_path, operation)?;
            check_revision(&current, expected, operation)?;
        } else if destination.exists() {
            return Err(CoreError::new(
                "path_exists",
                ErrorCategory::Conflict,
                "A file already exists at the requested path",
                operation,
            ));
        }
        let bytes = serialize_chat(chat)?;
        let revision = markdown::revision(&bytes);
        atomic_write_checked(&self.root, &relative, &bytes, expected_revision, operation)?;
        self.expect_own_write(&chat.relative_path, Some(&revision));
        chat.revision = revision;
        let parsed = ParsedMarkdown::Managed(chat.workspace_object());
        let result = self
            .index
            .lock()
            .map_err(|_| lock_error(operation))
            .and_then(|mut index| {
                index.upsert_markdown(&chat.relative_path, &bytes, stamp_at(&destination), &parsed)
            });
        let outcome = self.index_outcome(result);
        self.note_silent_write(&[&chat.relative_path]);
        Ok(outcome)
    }

    fn check_chat_revision_unlocked(
        &self,
        chat: &Chat,
        expected_revision: &str,
        operation: &str,
    ) -> Result<()> {
        // A change that failed just before this one got the lock counts:
        // writing past its intent would turn its replay into a conflict.
        self.replay_chat_mutations_unlocked()?;
        if let Some(error) = self.stuck_chat_mutation_error(chat, true) {
            return Err(error);
        }
        let path = resolve_for_write(&self.root, &chat.relative_path, operation)?;
        let bytes = read_downloaded(&path, &chat.relative_path, operation)?;
        check_revision(&bytes, expected_revision, operation)
    }

    fn check_chat_message_revision_unlocked(
        &self,
        message: &ChatMessage,
        expected_revision: &str,
        operation: &str,
    ) -> Result<()> {
        let path = resolve_for_write(&self.root, &message.relative_path, operation)?;
        let bytes = read_downloaded(&path, &message.relative_path, operation)?;
        check_revision(&bytes, expected_revision, operation)
    }

    fn expire_chat_directory(&self, chat: &Chat, expires_at: jiff::Timestamp) -> Result<bool> {
        let relative = Path::new(&chat.relative_path);
        let Some(directory) = relative.parent() else {
            return Ok(false);
        };
        if relative.file_name().and_then(|value| value.to_str()) != Some("chat.md")
            || directory
                .parent()
                .and_then(|value| value.file_name())
                .and_then(|value| value.to_str())
                .is_none_or(|name| !name.eq_ignore_ascii_case(CHATS_FOLDER))
        {
            return Ok(false);
        }
        let source = resolve_for_write(&self.root, &directory.to_string_lossy(), "chat_expire")?;
        let mut files = Vec::new();
        if collect_expiring_chat_files(&source, &mut files, "chat_expire").is_err() {
            return Ok(false);
        }
        if files.is_empty() || !files.iter().any(|path| path == &source.join("chat.md")) {
            return Ok(false);
        }
        let attached = source.join(CHAT_FILES_FOLDER);
        for path in &files {
            let relative = match path.strip_prefix(&self.root).ok().and_then(Path::to_str) {
                Some(relative) => relative.replace('\\', "/"),
                None => return Ok(false),
            };
            if path.starts_with(&attached) {
                // What you attached, which only has to be here and as old.
                if !path
                    .symlink_metadata()
                    .is_ok_and(|metadata| metadata.is_file() && !is_dataless(&metadata))
                {
                    return Ok(false);
                }
                if changed_after(path, expires_at)? {
                    return Ok(false);
                }
                continue;
            }
            // The mark that the chat stays here goes with it.
            if path.file_name().and_then(|value| value.to_str()) == Some(here::HERE_FILE) {
                continue;
            }
            // A file that isn't downloaded keeps the whole chat for now.
            let bytes = match read_downloaded(path, &relative, "chat_expire") {
                Ok(bytes) => bytes,
                Err(_) => return Ok(false),
            };
            if path.file_name().and_then(|value| value.to_str())
                == Some(workspace_format::plan::PLAN_FILE)
            {
                // The chat's plan, beside its `chat.md` and nowhere else.
                if path.parent() != Some(source.as_path()) {
                    return Ok(false);
                }
            } else if path.file_name().and_then(|value| value.to_str()) == Some("chat.md") {
                if parse_chat(&relative, &bytes)
                    .ok()
                    .as_ref()
                    .map(|value| &value.id)
                    != Some(&chat.id)
                {
                    return Ok(false);
                }
            } else if let Some(run) = chat_run_record(&relative, &bytes) {
                // A run record of the chat's own, in its `Runs` folder.
                if run.0 != chat.id
                    || path.file_name().and_then(|value| value.to_str())
                        != Some(format!("{}.md", run.1).as_str())
                {
                    return Ok(false);
                }
            } else {
                let Some(message) = parse_chat_message(&relative, &bytes).ok() else {
                    return Ok(false);
                };
                if message.chat_id != chat.id
                    || path.file_name().and_then(|value| value.to_str())
                        != Some(format!("{}.md", message.id).as_str())
                {
                    return Ok(false);
                }
            }
            if changed_after(path, expires_at)? {
                return Ok(false);
            }
        }
        match self.discard(&source, &directory.to_string_lossy(), "chat_expire") {
            Ok(_) => {}
            Err(error) if error.code == "trash_destination_exists" => return Ok(false),
            Err(error) => return Err(error),
        }
        for file in files {
            if let Some(relative) = file.strip_prefix(&self.root).ok().and_then(Path::to_str) {
                self.expect_own_write(&relative.replace('\\', "/"), None);
            }
        }
        Ok(true)
    }

    fn emit_chat_event(
        &self,
        event_type: &str,
        chat: &Chat,
        source: EventSource,
        payload: serde_json::Value,
    ) {
        self.emit(
            event_type,
            source,
            serde_json::json!({
                "id": chat.id,
                "path": chat.relative_path,
                "revision": chat.revision,
                "payload": payload,
            }),
        );
    }
}

fn validate_tool_fields(tool_call_id: &str, tool_name: &str, operation: &str) -> Result<()> {
    if tool_call_id.trim().is_empty()
        || tool_name.trim().is_empty()
        || tool_call_id.chars().any(char::is_control)
        || tool_name.chars().any(char::is_control)
    {
        return Err(CoreError::validation(
            "invalid_tool_message",
            "Tool messages require a tool call ID and tool name",
            operation,
        ));
    }
    Ok(())
}

fn parse_chat_timestamp(value: &str, operation: &str) -> Result<jiff::Timestamp> {
    value.parse::<jiff::Timestamp>().map_err(|_| {
        CoreError::validation(
            "invalid_timestamp",
            "Chat timestamps must be RFC 3339 timestamps",
            operation,
        )
    })
}

fn tool_result_completes_call(result: &ChatMessage, call: &ChatMessage) -> bool {
    call.kind == ChatMessageKind::ToolCall
        && result.run_id == call.run_id
        && result.tool_call_id == call.tool_call_id
        && result.tool_name == call.tool_name
}

/// Whether the file at `path` changed after `time`.
fn changed_after(path: &Path, time: jiff::Timestamp) -> Result<bool> {
    let modified = path
        .metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| {
            jiff::Timestamp::new(duration.as_secs() as i64, duration.subsec_nanos() as i32)
        })
        .transpose()
        .map_err(|_| {
            CoreError::validation(
                "invalid_timestamp",
                "A chat file timestamp is invalid",
                "chat_expire",
            )
        })?;
    Ok(modified.is_some_and(|modified| modified > time))
}

/// Retention only moves a directory when it contains the exact canonical chat
/// layout. Unknown files, symlinks, malformed messages, and hand-created
/// folders make the chat ineligible rather than risking unrelated data.
fn collect_expiring_chat_files(
    path: &Path,
    files: &mut Vec<PathBuf>,
    operation: &str,
) -> Result<()> {
    let entries =
        std::fs::read_dir(path).map_err(|error| CoreError::io(error, operation, path.to_str()))?;
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::io(error, operation, path.to_str()))?;
        let file_type = entry
            .file_type()
            .map_err(|error| CoreError::io(error, operation, entry.path().to_str()))?;
        let child = entry.path();
        if file_type.is_symlink() {
            return Err(CoreError::validation(
                "symlink_escape",
                "Chat retention cannot traverse symlinks",
                operation,
            ));
        }
        if file_type.is_file() {
            if matches!(
                child.file_name().and_then(|value| value.to_str()),
                Some("chat.md" | workspace_format::plan::PLAN_FILE | here::HERE_FILE)
            ) || child
                .file_name()
                .and_then(|value| value.to_str())
                .is_some_and(|name| {
                    (name.starts_with("chat-message_") || name.starts_with("orb-run_"))
                        && name.ends_with(".md")
                })
            {
                files.push(child);
                continue;
            }
            return Err(CoreError::validation(
                "unsafe_chat_expiry",
                "Chat retention found an unexpected file",
                operation,
            ));
        }
        if file_type.is_dir() {
            let name = child
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or_default();
            if name == CHAT_FILES_FOLDER && path.join("chat.md").is_file() {
                collect_attached_files(&child, files, operation)?;
                continue;
            }
            if name == "messages"
                || name == "Runs"
                || (name.len() == 10
                    && name.as_bytes().get(4) == Some(&b'-')
                    && name.as_bytes().get(7) == Some(&b'-'))
            {
                collect_expiring_chat_files(&child, files, operation)?;
                continue;
            }
        }
        return Err(CoreError::validation(
            "unsafe_chat_expiry",
            "Chat retention found an unexpected path",
            operation,
        ));
    }
    Ok(())
}

/// Add the files in a chat's `files` folder, of any name and kind. A
/// folder or a link there isn't Noura's.
fn collect_attached_files(folder: &Path, files: &mut Vec<PathBuf>, operation: &str) -> Result<()> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| CoreError::io(error, operation, folder.to_str()))?;
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::io(error, operation, folder.to_str()))?;
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            return Err(CoreError::validation(
                "unsafe_chat_expiry",
                "Chat retention found an unexpected path",
                operation,
            ));
        }
        files.push(entry.path());
    }
    Ok(())
}

/// The chat and the stable ID of the run record `bytes` holds, when it is
/// one: an `orb-run` object in the chat's `Runs` folder.
fn chat_run_record(relative: &str, bytes: &[u8]) -> Option<(String, String)> {
    let file = relative.rsplit('/').next()?;
    if !file.starts_with("orb-run_") {
        return None;
    }
    match workspace_format::parse_markdown(relative, bytes) {
        workspace_format::ParsedMarkdown::Managed(object)
            if object.object_type == workspace_format::orb::ORB_RUN_TYPE =>
        {
            let chat = object.properties.get("chat_id")?.as_str()?.to_owned();
            Some((chat, object.id))
        }
        _ => None,
    }
}

fn validate_chat_title<'a>(title: &'a str, operation: &str) -> Result<&'a str> {
    let trimmed = title.trim();
    if trimmed.is_empty() || title.chars().any(char::is_control) {
        return Err(CoreError::validation(
            "chat_title_required",
            "A chat title without control characters is required",
            operation,
        ));
    }
    Ok(trimmed)
}
