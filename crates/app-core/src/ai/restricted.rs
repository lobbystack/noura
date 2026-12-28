//! What a run read that not everyone in the workspace can read
//! (docs/workspace-format/sync-v2.md §9). It counts what a run read, never
//! whether its words match: the chat, the run's record and its questions
//! are marked before any of them holds the text, and `local_core` keeps
//! the marks.

use local_core::{ChatMessageKind, CoreError, Source, WorkspaceEngine, merge_sources};
use plugin_host::{AiToolCall, KERNEL_PLUGIN_ID};
use serde_json::Value;
use workspace_format::orb::{self, Orb};

use super::{Ai, Target, files, lock, orbs, prompt::Prompt, tools, yours};

/// Who can't be named yet, since sync hasn't said who reads what.
const OTHERS: &str = "other members";

/// What `sources` name that someone who can read `path` can't read: the
/// folders or files, and those people.
pub(super) fn shares(
    engine: &WorkspaceEngine,
    sources: &[Source],
    path: &str,
) -> Option<(String, Vec<String>)> {
    let mut from: Vec<&str> = Vec::new();
    let mut readers: Vec<String> = Vec::new();
    for source in sources {
        let gained: Vec<String> = match engine.readers_gained(source, path) {
            Some(gained) => gained.into_iter().map(|person| person.label).collect(),
            None => vec![OTHERS.to_owned()],
        };
        if gained.is_empty() {
            continue;
        }
        from.push(&source.path);
        for reader in gained {
            if !readers.contains(&reader) {
                readers.push(reader);
            }
        }
    }
    (!from.is_empty()).then(|| (from.join(" and "), readers))
}

impl Ai {
    /// The restricted folders whose text the run `run` may hold: what it
    /// read, and what its chat read before it.
    pub(super) fn run_sources(&self, engine: &WorkspaceEngine, run: &str) -> Vec<Source> {
        if !engine.may_restrict() {
            return Vec::new();
        }
        let Some((chat, mut sources)) = lock(&self.state)
            .runs
            .get(run)
            .map(|run| (run.chat.clone(), run.restricted.clone()))
        else {
            return Vec::new();
        };
        merge_sources(&mut sources, &engine.chat_took_in(&chat));
        sources
    }

    /// Note that the run `run` takes in text from `sources`, before any
    /// file of it holds that text. A run that can't be marked doesn't get
    /// the text.
    pub(super) fn take_restricted(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        sources: &[Source],
    ) -> Result<(), CoreError> {
        if sources.is_empty() {
            return Ok(());
        }
        let Some(chat) = lock(&self.state).runs.get(run).map(|run| run.chat.clone()) else {
            return Ok(());
        };
        let record = self.record_path(run).flatten();
        engine.keep_run_here(&chat, run, record.as_deref(), sources)?;
        if let Some(run) = lock(&self.state).runs.get_mut(run) {
            merge_sources(&mut run.restricted, sources);
        }
        Ok(())
    }

    /// What a run in `chat` holds before its first request: what the chat
    /// read, what `message` points at, the object that started it, its
    /// Orb's own files, and what the plugin or the run that starts it read.
    pub(super) fn start_sources(
        &self,
        engine: &WorkspaceEngine,
        chat: &str,
        orb: Option<&Orb>,
        plugin: &str,
        message: Option<&str>,
        object: Option<&str>,
    ) -> Result<Vec<Source>, CoreError> {
        let mut sources = Vec::new();
        if !engine.may_restrict() {
            return Ok(sources);
        }
        if !lock(&self.state).new_chats.contains(chat) {
            merge_sources(&mut sources, &engine.sources_of_chat(chat)?);
            merge_sources(&mut sources, &engine.chat_took_in(chat));
        }
        if let Some(message) = message {
            merge_sources(&mut sources, &engine.sources_in_text(None, message));
        }
        if let Some(object) = object.and_then(|id| engine.read_object(id).ok()) {
            merge_sources(&mut sources, &engine.sources_of(&object.relative_path));
        }
        if let Some(orb) = orb {
            let beside = |name: &str| orb::beside(&orb.relative_path, name);
            let own = [
                Some(orb.relative_path.clone()),
                orbs::memory_path(engine, orb),
                Some(beside(orb::MEMORY_FILE)),
                Some(beside(orb::HEARTBEAT_FILE)),
            ];
            for path in own.into_iter().flatten() {
                merge_sources(&mut sources, &engine.sources_of(&path));
            }
        }
        // What you type in Chat and Orbs is yours, whatever they show you.
        if !yours::types_for_you(plugin) {
            merge_sources(&mut sources, &engine.plugin_sources(plugin));
        }
        if let Some(cause) = orbs::current_cause() {
            merge_sources(&mut sources, &self.run_sources(engine, &cause));
        }
        Ok(sources)
    }

    /// Note what the prompt of the run `run` holds.
    pub(super) fn take_prompt(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        prompt: &Prompt,
    ) -> Result<(), CoreError> {
        let mut paths: Vec<&str> = Vec::new();
        paths.extend(prompt.project.files.iter().map(|file| file.path.as_str()));
        if let Some(part) = &prompt.orb_part {
            let own = [&part.instructions, &part.memory];
            paths.extend(own.into_iter().flatten().map(|(path, _)| path.as_str()));
        }
        // The prompt names the folder the run works in.
        paths.extend(prompt.environment.folder.as_deref());
        let mut sources = Vec::new();
        for path in paths {
            merge_sources(&mut sources, &engine.sources_of(path));
        }
        self.take_restricted(engine, run, &sources)
    }

    /// Note the restricted files that `calls` name, before the chat of the
    /// run `run` holds them.
    pub(super) fn take_calls(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        calls: &[AiToolCall],
    ) -> Result<(), CoreError> {
        if calls.is_empty() || !engine.may_restrict() {
            return Ok(());
        }
        let mut sources = Vec::new();
        for call in calls {
            let arguments = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
            merge_sources(&mut sources, &engine.sources_in(&arguments));
        }
        self.take_restricted(engine, run, &sources)
    }

    /// Whether `settled`, the answer of `target`, holds text of no file but
    /// the ones whose paths it names: Noura's own Tasks and Projects answer
    /// with whole objects, each with its path. Any other plugin may quote
    /// all it read since it started.
    fn names_its_files(&self, target: &Target, settled: &tools::Settled) -> bool {
        let tools::Settled::Answered(answer) = settled else {
            return false;
        };
        let list = match target.plugin.as_str() {
            "tasks" => "tasks",
            "projects" => "projects",
            _ => return false,
        };
        let Ok(Value::Object(answer)) = serde_json::from_str(answer) else {
            return false;
        };
        let has_path = |object: &Value| object["path"].is_string();
        let named = match answer.get(list) {
            Some(Value::Array(objects)) => answer.len() == 1 && objects.iter().all(has_path),
            Some(_) => false,
            None => has_path(&Value::Object(answer)),
        };
        named
            && lock(&self.plugins)
                .as_ref()
                .and_then(crate::plugins::WeakPluginService::upgrade)
                .is_some_and(|service| service.is_noura_made(&target.plugin))
    }

    /// Note what the call `call` to `target` read, before the run `run`
    /// gets its answer `settled`.
    pub(super) fn take_answer(
        &self,
        run: &str,
        target: &Target,
        call: &AiToolCall,
        settled: tools::Settled,
    ) -> tools::Settled {
        let Ok(engine) = self.engine() else {
            return settled;
        };
        if !engine.may_restrict()
            || matches!(
                settled,
                tools::Settled::Denied
                    | tools::Settled::Held
                    | tools::Settled::Disabled
                    | tools::Settled::Interrupted
                    | tools::Settled::Finished
            )
        {
            return settled;
        }
        let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
        let mut sources = engine.sources_in(&arguments);
        let own = target.plugin == KERNEL_PLUGIN_ID;
        merge_sources(
            &mut sources,
            &engine.sources_of_message(
                "",
                &ChatMessageKind::ToolResult,
                own.then_some(target.tool.as_str()),
                &settled.content(),
            ),
        );
        if !own && !self.names_its_files(target, &settled) {
            merge_sources(&mut sources, &engine.plugin_sources(&target.plugin));
        }
        match self.take_restricted(&engine, run, &sources) {
            Ok(()) => settled,
            Err(error) => {
                tracing::warn!(code = %error.code, "a run didn't get an answer it couldn't mark");
                tools::Settled::Failed {
                    code: tools::TOOL_FAILED,
                    message: "Noura couldn't save this answer.".to_owned(),
                }
            }
        }
    }

    /// Have the files that a call of the run `run` writes on this thread
    /// stay here when more people read them than read what the run read.
    /// That is for calls that never ask you: with Full access, an Orb's
    /// own memory, and a plugin's tool that you approved as one that only
    /// reads. The question about a routine doesn't say who reads the Orb's
    /// file. Any other write asked you first.
    pub(super) fn hold_writes(
        &self,
        engine: &WorkspaceEngine,
        run: &str,
        target: Option<&Target>,
        arguments: &str,
    ) {
        if !engine.may_restrict() {
            return;
        }
        let Some((chat, orb)) = lock(&self.state).runs.get(run).map(|known| {
            let orb = known.orb.as_ref().map(|job| job.orb_id.clone());
            (known.chat.clone(), orb)
        }) else {
            return;
        };
        let orb = orb.and_then(|id| orbs::read(engine, &id).ok());
        let own_memory = || {
            let arguments: Value = serde_json::from_str(arguments).unwrap_or(Value::Null);
            let writes = target.is_some_and(|target| {
                target.plugin == KERNEL_PLUGIN_ID
                    && matches!(target.tool.as_str(), files::WRITE | files::EDIT)
            });
            writes
                && orb
                    .as_ref()
                    .zip(files::path_of(&arguments))
                    .is_some_and(|(orb, path)| files::is_own_memory(engine, orb, &path))
        };
        let reads =
            target.is_some_and(|target| target.plugin != KERNEL_PLUGIN_ID && target.read_only);
        let routine = target.is_some_and(|target| {
            target.plugin == KERNEL_PLUGIN_ID && target.tool == orbs::SUGGEST_ROUTINE
        });
        let unasked = self.mode_of(orb.as_ref()).full_access || reads || routine || own_memory();
        let sources = if unasked {
            self.run_sources(engine, run)
        } else {
            Vec::new()
        };
        engine.scope_reads(&chat, sources);
    }

    /// Whether the run `run` read what not everyone here reads, so nothing
    /// of it leaves with an archive.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(super) fn holds_restricted(&self, run: &str) -> bool {
        self.engine()
            .is_ok_and(|engine| !self.run_sources(&engine, run).is_empty())
    }
}
