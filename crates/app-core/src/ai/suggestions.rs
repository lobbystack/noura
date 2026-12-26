//! Suggestions for Orbs Home (ticket 18): the Default Orb writes a
//! checklist at `Orbs/Suggested.md` when Orbs first opens with a model and
//! then once a day, at most five, never one whose title is hidden. Start
//! runs the Default Orb on one and removes it; Hide moves its title to the
//! frontmatter's `hidden` list. A malformed file shows no suggestions and
//! a diagnostic, and Noura doesn't rewrite it.

use std::collections::HashMap;

use jiff::Timestamp;
use plugin_host::{AiScheduleRow, AiSuggestion, ServiceError};
use serde_json::{Value, json};
use workspace_format::suggestions::{SUGGESTED_PATH, Suggestion, SuggestionsFile};

use super::{Ai, copy, lock, orbs, plugin_tools, service_error, skills};

/// The kernel workspace settings key that turns suggestions on or off.
pub const SUGGESTIONS_KEY: &str = "suggestions";

/// The kernel workspace settings key for Keep Orbs running.
pub const KEEP_RUNNING_KEY: &str = "keep_running";

/// How many suggestions Home shows before Show all.
const HOME_SHOWN: usize = 3;

/// What the suggestion run asks the default provider.
const SUGGESTION_INSTRUCTIONS: &str = "Suggest up to five things the person could ask Noura to do next, \
from their workspace: tasks coming due, transcripts without a summary, notes that ask for \
something. Answer only a JSON array of objects with `title` and `reason`, each one line, at \
most five items, and never a title listed as hidden.";

fn setting_key_error(error: local_core::CoreError) -> ServiceError {
    match error.code.as_str() {
        "revision_conflict" => ServiceError::Failed(
            "Noura's settings changed on another device. Try again.".to_owned(),
        ),
        _ => ServiceError::Failed("Noura couldn't save its settings.".to_owned()),
    }
}

impl Ai {
    /// Whether Suggestions is on for the workspace, on unless turned off.
    pub(crate) fn suggestions_enabled(&self) -> bool {
        self.engine()
            .map(|engine| skills::workspace_switch(&engine, SUGGESTIONS_KEY, true))
            .unwrap_or(false)
    }

    /// Turn Suggestions on or off for the workspace.
    pub(crate) fn set_suggestions(&self, on: bool) -> Result<(), ServiceError> {
        let engine = self.engine()?;
        skills::set_workspace_setting(&engine, SUGGESTIONS_KEY, Value::Bool(on))
            .map_err(setting_key_error)?;
        self.changed();
        Ok(())
    }

    /// Whether Keep Orbs running is on for the workspace.
    pub(crate) fn keep_running_enabled(&self) -> bool {
        self.engine()
            .map(|engine| skills::workspace_switch(&engine, KEEP_RUNNING_KEY, false))
            .unwrap_or(false)
    }

    /// Turn Keep Orbs running on or off for the workspace.
    pub(crate) fn set_keep_running(&self, on: bool) -> Result<(), ServiceError> {
        let engine = self.engine()?;
        skills::set_workspace_setting(&engine, KEEP_RUNNING_KEY, Value::Bool(on))
            .map_err(setting_key_error)?;
        self.changed();
        Ok(())
    }

    /// The suggestions file in the workspace, or why it can't be read. A
    /// missing file is empty.
    fn read_suggestions(&self) -> Result<SuggestionsFile, String> {
        let engine = self.engine().map_err(|error| format!("{error:?}"))?;
        match engine.read_raw_markdown(SUGGESTED_PATH) {
            Ok(read) => {
                SuggestionsFile::parse(&read.body).map_err(|error| error.message.to_owned())
            }
            Err(error) if error.code == "raw_markdown_missing" => Ok(SuggestionsFile::default()),
            Err(_) => Err("Noura can't read Orbs/Suggested.md.".to_owned()),
        }
    }

    /// Write the suggestions file canonically, creating it if needed.
    fn write_suggestions(&self, file: &SuggestionsFile) -> Result<(), ServiceError> {
        let engine = self.engine()?;
        let expected = engine
            .read_raw_markdown(SUGGESTED_PATH)
            .ok()
            .map(|read| read.revision);
        engine
            .write_text_checked(SUGGESTED_PATH, &file.serialize(), expected.as_deref())
            .map_err(service_error)?;
        self.changed();
        Ok(())
    }

    /// All visible suggestions, and the diagnostic of a malformed file.
    pub(crate) fn suggestion_list(&self) -> (Vec<AiSuggestion>, Option<String>) {
        match self.read_suggestions() {
            Ok(file) => (
                file.visible().into_iter().map(public_suggestion).collect(),
                None,
            ),
            Err(problem) => (Vec::new(), Some(problem)),
        }
    }

    /// What Home shows: up to three suggestions, whether there are more,
    /// and the diagnostic of a malformed file.
    pub(crate) fn home_suggestions(&self) -> (Vec<AiSuggestion>, bool, Option<String>) {
        if !self.suggestions_enabled() {
            return (Vec::new(), false, None);
        }
        let (all, problem) = self.suggestion_list();
        let more = all.len() > HOME_SHOWN;
        let shown = all.into_iter().take(HOME_SHOWN).collect();
        (shown, more, problem)
    }

    /// Start the default Orb on the suggestion `id`, and remove it from
    /// the file once the run starts.
    pub(crate) fn start_suggestion(
        self: &std::sync::Arc<Self>,
        id: &str,
    ) -> Result<plugin_host::AiRun, ServiceError> {
        let file = self.read_suggestions().map_err(ServiceError::Failed)?;
        let Some(item) = file
            .items
            .iter()
            .find(|item| {
                item.title == id && !file.hidden.iter().any(|hidden| hidden == &item.title)
            })
            .cloned()
        else {
            return Err(ServiceError::NotFound(id.to_owned()));
        };
        let provider = self
            .default_provider()
            .map_err(|_| ServiceError::Failed("Set up a model first.".to_owned()))?;
        let chat = self.create_chat()?;
        let message = format!("{}\n\n{}", item.title, item.reason);
        // The AI wrote the suggestion, so its words aren't yours.
        let run = self.begin_run(
            super::orbs::ORBS_PLUGIN,
            &chat.id,
            &provider,
            super::Ask::Message(message),
        )?;
        let mut next = file;
        next.remove(&item.title);
        if let Err(error) = self.write_suggestions(&next) {
            tracing::warn!(?error, "a started suggestion stayed in Suggested.md");
        }
        Ok(run)
    }

    /// Hide the suggestion `id`: move its title to `hidden` and remove the
    /// item.
    pub(crate) fn hide_suggestion(&self, id: &str) -> Result<(), ServiceError> {
        let mut file = self.read_suggestions().map_err(ServiceError::Failed)?;
        if !file.items.iter().any(|item| item.title == id) {
            return Err(ServiceError::NotFound(id.to_owned()));
        }
        file.hide(id);
        self.write_suggestions(&file)
    }

    /// The self-hosted runners paired with this account.
    pub(crate) fn runners(&self) -> Vec<String> {
        lock(&self.runners).clone()
    }

    /// Set the runners listed on the Orbs page, for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_test_runners(&self, runners: Vec<String>) {
        *lock(&self.runners) = runners;
    }

    /// Turn the automatic daily suggestions run on or off, for tests.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_suggestions_auto(&self, auto: bool) {
        self.suggestions_auto
            .store(auto, std::sync::atomic::Ordering::SeqCst);
    }

    /// Note that Orbs Home drew: check whether the daily suggestions run
    /// is due for the open workspace, and start it off the calling thread
    /// when it is.
    pub(crate) fn suggestions_due(self: &std::sync::Arc<Self>) {
        let Ok(engine) = self.engine() else {
            return;
        };
        if !self.suggestions_enabled() {
            return;
        }
        let Ok(providers) = self.providers() else {
            return;
        };
        if providers.is_empty() {
            return;
        }
        let workspace = engine.manifest().id.clone();
        let now = self.system.now();
        let today = now.to_zoned(self.system.time_zone()).date().to_string();
        let last = self.suggestions_last();
        if last.get(&workspace).is_some_and(|date| date == &today) {
            return;
        }
        if !lock(&self.suggestions_running).insert(workspace.clone()) {
            return;
        }
        let ai = self.clone();
        let engine = engine.clone();
        let running_workspace = workspace.clone();
        let spawned = std::thread::Builder::new()
            .name("orb-suggestions".to_owned())
            .spawn(move || {
                let result = ai.run_daily_suggestions(&engine);
                if let Err(error) = result {
                    tracing::warn!(?error, "the daily suggestions run didn't finish");
                }
                let mut last = lock(&ai.suggestions_last);
                last.insert(running_workspace.clone(), today);
                ai.save_suggestions_last(&last);
                drop(last);
                lock(&ai.suggestions_running).remove(&running_workspace);
                ai.changed();
            });
        if let Err(error) = spawned {
            lock(&self.suggestions_running).remove(&workspace);
            tracing::warn!(%error, "the daily suggestions thread didn't start");
        }
    }

    fn suggestions_last(&self) -> HashMap<String, String> {
        let path = self.app_data.join("ai/suggestions.json");
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save_suggestions_last(&self, last: &HashMap<String, String>) {
        let path = self.app_data.join("ai/suggestions.json");
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(last) {
            let _ = std::fs::write(path, bytes);
        }
    }

    /// Ask the default provider for suggestions from the workspace, and
    /// write them through the write tool's path.
    fn run_daily_suggestions(
        &self,
        engine: &local_core::WorkspaceEngine,
    ) -> Result<(), ServiceError> {
        let provider = self
            .default_provider()
            .map_err(|error| ServiceError::Failed(format!("{error:?}")))?;
        let existing = self.read_suggestions().map_err(ServiceError::Failed)?;
        let hidden = existing.hidden.clone();
        let mut context = String::new();
        if !hidden.is_empty() {
            context.push_str("Hidden titles:\n");
            for title in &hidden {
                context.push_str(&format!("- {title}\n"));
            }
        }
        if let Ok(entries) = engine.list_workspace_entries() {
            let files: Vec<String> = entries
                .into_iter()
                .filter_map(|entry| {
                    let path = entry.relative_path.clone();
                    (path.ends_with(".md")
                        && !path.starts_with('.')
                        && !path.starts_with("Orbs/")
                        && !path.starts_with("Chats/")
                        // Everyone who has this workspace reads the
                        // suggestions.
                        && engine.sources_of(&path).is_empty())
                    .then_some(path)
                })
                .take(80)
                .collect();
            if !files.is_empty() {
                context.push_str("\nFiles in the workspace:\n");
                for path in files {
                    context.push_str(&format!("- {path}\n"));
                }
            }
        }
        let request = plugin_host::AiCompletionRequest {
            provider: Some(provider),
            instructions: Some(SUGGESTION_INSTRUCTIONS.to_owned()),
            prompt: context,
            json: true,
        };
        let answer = self
            .complete(request)
            .map_err(|failure| ServiceError::Failed(failure.message))?;
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&answer.text) else {
            return Err(ServiceError::Failed(
                "The model's suggestions weren't a list.".to_owned(),
            ));
        };
        let mut next = SuggestionsFile {
            hidden,
            items: Vec::new(),
        };
        for item in items {
            if next.items.len() >= workspace_format::suggestions::MAX_SUGGESTIONS {
                break;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let reason = item
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(suggestion) = Suggestion::new(title, reason) else {
                continue;
            };
            if next.hidden.iter().any(|hidden| hidden == &suggestion.title) {
                continue;
            }
            if next
                .items
                .iter()
                .any(|known| known.title == suggestion.title)
            {
                continue;
            }
            next.items.push(suggestion);
        }
        let content = next.serialize();
        let arguments = json!({ "path": SUGGESTED_PATH, "content": content });
        let settled = super::files::call(
            engine,
            &super::files::Writer::Anywhere,
            &[],
            super::files::WRITE,
            &arguments,
        );
        match settled {
            super::tools::Settled::Answered(_) => {
                self.changed();
                Ok(())
            }
            _ => Err(ServiceError::Failed(
                "Noura couldn't write Orbs/Suggested.md.".to_owned(),
            )),
        }
    }

    /// The next schedule trigger of every Orb, by the time it next fires in
    /// its grant's time zone.
    pub(crate) fn schedule_rows(&self) -> Vec<AiScheduleRow> {
        let Ok(engine) = self.engine() else {
            return Vec::new();
        };
        let now = self.system.now();
        let device_zone = self.system.time_zone();
        let mut rows: Vec<(Timestamp, AiScheduleRow)> = Vec::new();
        let Ok(listed) = orbs::list(&engine) else {
            return Vec::new();
        };
        for listed in listed {
            let orbs::Listed::Orb(orb, _) = listed else {
                continue;
            };
            let zone = self
                .grants
                .newest_time_zone(&engine, &orb)
                .and_then(|name| jiff::tz::TimeZone::get(&name).ok())
                .unwrap_or_else(|| device_zone.clone());
            for trigger in &orb.triggers {
                let workspace_format::orb::Trigger::Schedule(schedule) = trigger else {
                    continue;
                };
                let Some(next) = schedule.next_after(now, &zone) else {
                    continue;
                };
                rows.push((
                    next,
                    AiScheduleRow {
                        orb: orb.id.clone(),
                        words: copy::trigger_words_in(&trigger.canonical(), self.lang()),
                        next: next.to_string(),
                        next_day: copy::day_label_in(next, now, &zone, self.lang()),
                        paused: orb.paused,
                        trigger: trigger.canonical(),
                    },
                ));
            }
        }
        rows.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.orb.cmp(&right.1.orb))
                .then_with(|| left.1.trigger.cmp(&right.1.trigger))
        });
        rows.into_iter().map(|(_, row)| row).collect()
    }

    /// Make an Orb from a request and a schedule, as Repeat does, signing
    /// its grant and starting no run.
    pub(crate) fn create_orb_from_request(
        &self,
        request: &str,
        schedule: &str,
    ) -> Result<plugin_host::AiOrb, ServiceError> {
        let request = request.trim();
        if request.is_empty() {
            return Err(ServiceError::Failed(
                "Write what the Orb should do.".to_owned(),
            ));
        }
        let schedule = workspace_format::orb::parse_schedule_words(schedule)
            .map_err(|_| ServiceError::Failed("Noura can't read that schedule.".to_owned()))?;
        let title = super::chat_title(request);
        let engine = self.orb_engine()?;
        let folder = workspace_format::orb::orb_folder(&title);
        let name = folder.rsplit('/').next().unwrap_or(&title).to_owned();
        let path = format!("{folder}/{name}.md");
        if engine.root().join(&folder).exists() {
            return Err(ServiceError::AlreadyExists(folder));
        }
        let registry = workspace_format::orb::orb_registry();
        engine
            .create_object_checked(
                local_core::CreateObjectInput {
                    object_type: "note".to_owned(),
                    title: String::new(),
                    body: String::new(),
                    relative_path: Some(workspace_format::orb::beside(
                        &path,
                        workspace_format::orb::MEMORY_FILE,
                    )),
                    properties: std::collections::BTreeMap::new(),
                },
                &registry,
            )
            .map_err(service_error)?;
        let created = engine
            .create_object_checked(
                local_core::CreateObjectInput {
                    object_type: workspace_format::orb::ORB_TYPE.to_owned(),
                    title: String::new(),
                    body: format!("{request}\n"),
                    relative_path: Some(path),
                    properties: orbs::record_properties(&[
                        ("avatar", Value::Null),
                        ("color", Value::Null),
                        ("provider", Value::Null),
                        ("model", Value::Null),
                        ("effort", Value::Null),
                        ("tools", json!([workspace_format::orb::EVERYTHING])),
                        ("reads", json!([])),
                        ("writes", json!(["*"])),
                        ("memory", Value::String("[[Memory]]".to_owned())),
                        (
                            "triggers",
                            json!([format!("schedule {}", schedule.pattern())]),
                        ),
                        ("code", Value::Bool(true)),
                        ("browser", Value::Bool(false)),
                        ("full_access", Value::Bool(false)),
                    ]),
                },
                &registry,
            )
            .map_err(service_error)?;
        let orb = orbs::read(&engine, &created.value.id)?;
        if let Err(error) = self.grant_orb(&engine, &orb) {
            tracing::warn!(?error, "a repeated Orb's grant wasn't signed");
        }
        self.changed();
        self.orbs()?
            .into_iter()
            .find(|known| known.id == orb.id)
            .ok_or_else(|| ServiceError::NotFound(orb.id.clone()))
    }

    /// What a call asks to do before it runs or once denied, used by the
    /// AI plugin's conversation rows.
    pub(crate) fn tool_ask(&self, name: &str, arguments: &str) -> Result<String, ServiceError> {
        let through = plugin_tools::called_with(name, arguments, None);
        let (name, arguments) = through
            .as_ref()
            .map_or((name, arguments), |(name, arguments)| {
                (name.as_str(), arguments.as_str())
            });
        let owned = self.plugin_words(name);
        let plugin = owned
            .as_ref()
            .map(|(plugin_name, tool, words)| copy::PluginWords {
                plugin_name,
                tool,
                words: words.as_ref(),
            });
        Ok(copy::ask_in(name, arguments, plugin.as_ref(), self.lang()))
    }

    /// The words a run step shows for the tool `name`, used by the AI
    /// plugin's conversation rows.
    pub(crate) fn tool_step(
        &self,
        name: &str,
        arguments: &str,
        result: Option<&str>,
        done: bool,
    ) -> Result<String, ServiceError> {
        let through = plugin_tools::called_with(name, arguments, result);
        let (name, arguments) = through
            .as_ref()
            .map_or((name, arguments), |(name, arguments)| {
                (name.as_str(), arguments.as_str())
            });
        let owned = self.plugin_words(name);
        let plugin = owned
            .as_ref()
            .map(|(plugin_name, tool, words)| copy::PluginWords {
                plugin_name,
                tool,
                words: words.as_ref(),
            });
        let lang = self.lang();
        let words = match (done, result) {
            (true, result) => copy::done_in(name, arguments, result, plugin.as_ref(), lang),
            (false, _) => copy::doing_in(name, arguments, plugin.as_ref(), lang),
        };
        Ok(words.unwrap_or_else(|| {
            copy::doing_in(name, arguments, plugin.as_ref(), lang).unwrap_or_default()
        }))
    }

    /// The plugin display name, tool name and manifest words for the tool
    /// `name`, when it belongs to a plugin.
    pub(crate) fn plugin_words(
        &self,
        name: &str,
    ) -> Option<(String, String, Option<plugin_host::ToolWord>)> {
        let (plugin, tool) = name.split_once("__")?;
        if plugin == plugin_host::KERNEL_PLUGIN_ID {
            return None;
        }
        let toolbox = self.toolbox()?;
        let plugin_name = toolbox
            .plugin_name(plugin)
            .unwrap_or_else(|| plugin.to_owned());
        let words = toolbox.tools().into_iter().find_map(|known| {
            (known.plugin_id == plugin && known.name == tool).then_some(known.words)
        });
        Some((plugin_name, tool.to_owned(), words.flatten()))
    }
}

fn public_suggestion(item: &Suggestion) -> AiSuggestion {
    AiSuggestion {
        id: item.title.clone(),
        title: item.title.clone(),
        reason: item.reason.clone(),
    }
}

/// The suggestions file's content with items hidden or past five removed
/// and canonical serialization, as the write tool writes it. A malformed
/// text is refused.
pub(crate) fn canonical_content(content: &str) -> Result<String, String> {
    let mut file = SuggestionsFile::parse(content).map_err(|error| error.message.to_owned())?;
    file.items
        .retain(|item| !file.hidden.iter().any(|hidden| hidden == &item.title));
    file.items
        .truncate(workspace_format::suggestions::MAX_SUGGESTIONS);
    Ok(file.serialize())
}

/// The date `now` falls on in `zone`, as the suggestion run records it.
#[expect(dead_code, reason = "kept for the suggestion run's date checks")]
fn day_of(now: Timestamp, zone: &jiff::tz::TimeZone) -> String {
    now.to_zoned(zone.clone()).date().to_string()
}
