//! `suggest_routine`: how an Orb offers a named routine. An Orb can't
//! write its own file, so it names a title, schedule and task, and Noura
//! asks you in words, each time and in every mode, Full access included.
//! Only your answer adds the routine: the kernel writes the named routine
//! to `routines` in frontmatter and signs for its trigger alone, leaving
//! the Orb's body instructions untouched.

use local_core::WorkspaceEngine;
use plugin_host::{AiToolCall, AiToolDefinition};
use serde_json::{Value, json};
use workspace_format::orb::{self, Trigger};

use super::{Ai, panel::CapabilityChoice, read, written_trigger};
use crate::{
    ai::{copy, tools},
    approvals::Reason,
};

/// The tool's name.
pub(in crate::ai) const SUGGEST_ROUTINE: &str = "suggest_routine";

/// The most characters of what a routine does.
const MAX_TASK_CHARS: usize = orb::MAX_ROUTINE_TASK_CHARS;

pub(super) fn definition() -> AiToolDefinition {
    super::kernel_tool(
        SUGGEST_ROUTINE,
        "Suggest a named routine, so you run by yourself at set times. Use it when the person \
         asks for something regular, such as a daily briefing or weekly reminder. They confirm \
         it in words, and nothing changes unless they allow it. You can't change your own file \
         any other way.",
        json!({
            "type": "object",
            "properties": {
                "title": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": orb::MAX_ROUTINE_TITLE_CHARS,
                    "description": "Short name for this routine, such as `Weekly reminder to text Mom` \
                                    or `Weekday morning briefing`."
                },
                "when": {
                    "type": "string",
                    "minLength": 1,
                    "description": "Such as `every day at 8:00`, `every Sunday at 6:00 pm`, \
                                    `every weekday at 17:30`, or `schedule ` and a 5-field cron \
                                    pattern. `event transcription.finished` is after each meeting."
                },
                "task": {
                    "type": "string",
                    "maxLength": MAX_TASK_CHARS,
                    "description": "What to do each time, in the person's language, written as \
                                    instructions to you. Leave it out only when your instructions \
                                    already say what to do."
                }
            },
            "required": ["title", "when"],
            "additionalProperties": false
        }),
    )
}

impl Ai {
    /// Run the `suggest_routine` call `call` of the run `run`: ask you, and
    /// add the named routine once you allow it.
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
                "Noura can't read that time. Try `every day at 8:00`, `every Sunday at 6:00 pm`, \
                 or `schedule ` and a 5-field cron pattern."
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
        let raw_title = text("title");
        if raw_title.chars().any(char::is_control)
            || raw_title.chars().count() > orb::MAX_ROUTINE_TITLE_CHARS
        {
            return failed(format!(
                "Keep the title to one line under {} characters.",
                orb::MAX_ROUTINE_TITLE_CHARS
            ));
        }
        let title = if !raw_title.is_empty() {
            raw_title.to_owned()
        } else if !task.is_empty() {
            copy::short_title(task, 60)
        } else {
            words.clone()
        };
        let task_opt = (!task.is_empty()).then(|| task.to_owned());
        let had = current.routines.iter().any(|known| {
            known.enabled
                && known.trigger.canonical() == trigger
                && known.title == title
                && known.task == task_opt
        }) || (task_opt.is_none()
            && current
                .triggers
                .iter()
                .any(|known| known.canonical() == trigger));
        if had {
            return answered("unchanged", &title, &words);
        }
        if task_opt.is_none() && self.needs_something_to_do(engine, &current).is_err() {
            return failed(
                "Your instructions are empty. Say in `task` what to do each time.".to_owned(),
            );
        }
        let reason = Reason::Routine {
            title: if raw_title.is_empty() {
                String::new()
            } else {
                title.clone()
            },
            words: words.clone(),
            trigger: trigger.clone(),
        };
        if !self.ask_inside(engine, run, call, reason) {
            return tools::Settled::Denied;
        }
        match self.choose_orb_capability(
            orb_id,
            &CapabilityChoice::AddNamedRoutine {
                title: title.clone(),
                trigger,
                task: task_opt,
            },
        ) {
            Ok(()) => answered("added", &title, &words),
            Err(plugin_host::ServiceError::Failed(message)) => failed(message),
            Err(_) => failed("Noura couldn't change the Orb's file.".to_owned()),
        }
    }
}

/// What the model gets back.
fn answered(status: &str, title: &str, routine: &str) -> tools::Settled {
    tools::Settled::Answered(
        json!({ "status": status, "title": title, "routine": routine }).to_string(),
    )
}
