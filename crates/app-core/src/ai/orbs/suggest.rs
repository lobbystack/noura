//! `suggest_routine`: how an Orb offers to run on a schedule. An Orb can't
//! write its own file, so it names a schedule and what to do then, and
//! Noura asks you in words, each time and in every mode, Full access
//! included. Only your answer adds the routine: the kernel writes the
//! trigger it showed you and signs for that trigger alone, as the Orb's
//! panel does. Nothing the Orb sends reaches its file otherwise.

use local_core::{ObjectPatch, WorkspaceEngine};
use plugin_host::{AiToolCall, AiToolDefinition};
use serde_json::{Value, json};
use workspace_format::orb::{self, Trigger};

use super::{Ai, orb_error, panel::CapabilityChoice, read, written_trigger};
use crate::{
    ai::{copy, tools},
    approvals::Reason,
};

/// The tool's name.
pub(in crate::ai) const SUGGEST_ROUTINE: &str = "suggest_routine";

/// The most characters of what a routine does.
const MAX_TASK_CHARS: usize = 2_000;

pub(super) fn definition() -> AiToolDefinition {
    super::kernel_tool(
        SUGGEST_ROUTINE,
        "Suggest a routine, so you run by yourself at set times. Use it when the person asks for \
         something regular, such as every morning. They confirm it in words, and nothing changes \
         unless they allow it. You can't change your own file any other way.",
        json!({
            "type": "object",
            "properties": {
                "when": {
                    "type": "string",
                    "minLength": 1,
                    "description": "Such as `every day at 8:00`, `every weekday at 17:30` or \
                                    `every Monday at 9:00`, or `schedule ` and a 5-field cron \
                                    pattern. `event transcription.finished` is after each meeting."
                },
                "task": {
                    "type": "string",
                    "maxLength": MAX_TASK_CHARS,
                    "description": "What to do each time, in the person's language, written as \
                                    instructions to you. Leave it out when your instructions say \
                                    it already."
                }
            },
            "required": ["when"],
            "additionalProperties": false
        }),
    )
}

impl Ai {
    /// Run the `suggest_routine` call `call` of the run `run`: ask you, and
    /// add the routine once you allow it.
    pub(super) fn suggest_routine_call(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        orb_id: Option<&str>,
        call: &AiToolCall,
        arguments: &Value,
    ) -> tools::Settled {
        let failed = |message: String| tools::Settled::Failed {
            code: tools::TOOL_FAILED,
            message,
        };
        let Some(orb_id) = orb_id else {
            return failed("Only an Orb has routines.".to_owned());
        };
        let text = |name: &str| arguments[name].as_str().unwrap_or_default().trim();
        let trigger = written_trigger(text("when"));
        let offered = match Trigger::parse(&trigger) {
            Ok(Trigger::Schedule(_)) => true,
            Ok(_) => trigger == "event transcription.finished",
            Err(_) => false,
        };
        if !offered {
            return failed(
                "Noura can't read that time. Try `every day at 8:00`, or `schedule ` and a \
                 5-field cron pattern."
                    .to_owned(),
            );
        }
        let task = text("task");
        if task.chars().count() > MAX_TASK_CHARS {
            return failed(format!("Keep the task under {MAX_TASK_CHARS} characters."));
        }
        let current = match read(engine, orb_id) {
            Ok(current) => current,
            Err(_) => return failed("The Orb's file can't be read.".to_owned()),
        };
        let words = copy::trigger_words_in(&trigger, self.lang());
        let had = current
            .triggers
            .iter()
            .any(|known| known.canonical() == trigger);
        if had && task.is_empty() {
            return answered("unchanged", &words);
        }
        if task.is_empty() && self.needs_something_to_do(engine, &current).is_err() {
            return failed(
                "Your instructions are empty. Say in `task` what to do each time.".to_owned(),
            );
        }
        let reason = Reason::Routine {
            words: words.clone(),
            trigger: trigger.clone(),
        };
        if !self.ask_inside(engine, run, call, reason) {
            return tools::Settled::Denied;
        }
        match self.add_routine(engine, orb_id, &trigger, task) {
            Ok(()) => answered("added", &words),
            Err(message) => failed(message),
        }
    }

    /// Add `task` to what the Orb `orb_id` does and `trigger` to its
    /// routines, which you just allowed, both as the question showed them.
    fn add_routine(
        &self,
        engine: &WorkspaceEngine,
        orb_id: &str,
        trigger: &str,
        task: &str,
    ) -> Result<(), String> {
        let words = |error: plugin_host::ServiceError| match error {
            plugin_host::ServiceError::Failed(message) => message,
            _ => "Noura couldn't change the Orb's file.".to_owned(),
        };
        if !task.is_empty() {
            let object = engine
                .read_object(orb_id)
                .map_err(|error| words(orb_error(error, orb_id)))?;
            if !object.body.contains(task) {
                let before = object.body.trim_end();
                let gap = if before.is_empty() { "" } else { "\n\n" };
                engine
                    .update_object_checked(
                        orb_id,
                        ObjectPatch {
                            title: None,
                            body: Some(format!("{before}{gap}{task}\n")),
                            properties: Default::default(),
                            remove_properties: Vec::new(),
                            expected_revision: object.revision,
                        },
                        &orb::orb_registry(),
                    )
                    .map_err(|error| words(orb_error(error, orb_id)))?;
            }
        }
        self.choose_orb_capability(orb_id, &CapabilityChoice::AddRoutine(trigger.to_owned()))
            .map_err(words)
    }
}

/// What the model gets back.
fn answered(status: &str, routine: &str) -> tools::Settled {
    tools::Settled::Answered(json!({ "status": status, "routine": routine }).to_string())
}
