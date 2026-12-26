//! A run's budgets on this device: the words for the budget a run reached,
//! the runs that wait for you, Continue, and the waiting run that a new
//! message to its chat cancels.
//!
//! A run that reached a budget ends `waiting` with every call settled. Its
//! record says which budget it reached and what it spent, so Continue
//! works after a quit too: it adds one budget to the record, marks it
//! running and takes the run up from its files, as Noura takes up a run a
//! quit stopped.

use std::sync::Arc;

use local_core::WorkspaceEngine;
use plugin_host::{AiRun, AiRunStatus, ServiceError};
use serde_json::Value;
use workspace_format::orb::{self, RunStatus, StartedBy};

use super::machine::{Limit, Limits};
use crate::ai::{Ai, Record, lock, orbs, service_error};
use crate::{format_in, i18n::Lang};

/// A run that reached one of its budgets and waits for you to let it
/// continue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiWaitingRun {
    /// The run's ID.
    pub run: String,
    /// The Orb it runs for: the default Orb's ID for a plain chat.
    pub orb: String,
    /// The chat or thread its messages are in.
    pub chat: String,
    /// Its title, when its record has one.
    pub title: Option<String>,
    /// The budget it reached.
    pub limit: Limit,
    /// Where it stopped and what Continue gives it, in your language.
    pub line: String,
    /// When it stopped, as RFC 3339.
    pub since: Option<String>,
}

/// The failure code a waiting run shows through the `ai` interface, which
/// has no waiting run of its own.
pub(crate) fn failure_code(limit: Limit) -> String {
    match limit {
        // A question isn't a limit: Continue doesn't answer it.
        Limit::Question => "orb_question".to_owned(),
        limit => format!("run_limit_{}", limit.as_str()),
    }
}

/// Where a run with `budgets` budgets of `limits` stopped, and what
/// Continue gives it.
pub(crate) fn limit_line(limit: Limit, limits: &Limits, budgets: u32, lang: Lang) -> String {
    let budgets = u64::from(budgets.max(1));
    match limit {
        Limit::Rounds => {
            let more = u64::from(limits.rounds);
            let taken = budgets * more;
            format_in!(
                lang,
                "Stopped after {taken} steps. Continue for up to {more} more.",
                "Arrêté après {taken} étapes. Continuez pour en faire jusqu'à {more} de plus.",
                "Se detuvo tras {taken} pasos. Continúa para dar hasta {more} más."
            )
        }
        Limit::Time => {
            let minutes = limits.millis / 60_000;
            let (ran, more) = (span(budgets * minutes, lang), span(minutes, lang));
            format_in!(
                lang,
                "Stopped after {ran}. Continue for up to {more} more.",
                "Arrêté après {ran}. Continuez pour aller jusqu'à {more} de plus.",
                "Se detuvo tras {ran}. Continúa hasta {more} más."
            )
        }
        Limit::Tokens => lang
            .pick(
                "Stopped after using all its tokens. Continue to give it as many again.",
                "Arrêté après avoir utilisé tous ses jetons. Continuez pour lui en redonner autant.",
                "Se detuvo tras usar todos sus tokens. Continúa para darle otros tantos.",
            )
            .to_owned(),
        Limit::Money => {
            let more = limits.money.unwrap_or(0);
            let (spent, more) = (dollars(budgets.saturating_mul(more)), dollars(more));
            format_in!(
                lang,
                "Stopped after spending {spent}. Continue to spend up to {more} more.",
                "Arrêté après avoir dépensé {spent}. Continuez pour dépenser jusqu'à {more} de plus.",
                "Se detuvo tras gastar {spent}. Continúa para gastar hasta {more} más."
            )
        }
        Limit::Denials => {
            let times = limits.denials;
            format_in!(
                lang,
                "Stopped after you said no {times} times in a row. Continue to let it try again.",
                "Arrêté après {times} refus de suite. Continuez pour le laisser réessayer.",
                "Se detuvo tras {times} rechazos seguidos. Continúa para que vuelva a intentarlo."
            )
        }
        Limit::Question => lang.message("Waiting for your answer").into_owned(),
    }
}

/// `minutes` as `30 minutes` or `2 hours`.
fn span(minutes: u64, lang: Lang) -> String {
    match minutes / 60 {
        1 if minutes == 60 => lang.pick("1 hour", "1 heure", "1 hora").to_owned(),
        hours if minutes.is_multiple_of(60) => {
            format_in!(lang, "{hours} hours", "{hours} heures", "{hours} horas")
        }
        _ => format_in!(
            lang,
            "{minutes} minutes",
            "{minutes} minutes",
            "{minutes} minutos"
        ),
    }
}

/// `micros` millionths of a dollar, as `$5` or `$5.25`.
fn dollars(micros: u64) -> String {
    let cents = micros / 10_000;
    if cents.is_multiple_of(100) {
        format!("${}", cents / 100)
    } else {
        format!("${}.{:02}", cents / 100, cents % 100)
    }
}

/// One budget of the run `record`.
pub(crate) fn limits_of(record: &orb::OrbRun) -> Limits {
    Limits::run(record.started_by != StartedBy::You)
}

impl Ai {
    /// The runs of the open workspace that wait for you, newest first.
    pub(crate) fn waiting_runs(&self) -> Vec<AiWaitingRun> {
        let Ok(engine) = self.engine() else {
            return Vec::new();
        };
        orbs::runs(&engine, None)
            .unwrap_or_default()
            .into_iter()
            .filter(|record| {
                record.status == RunStatus::Waiting && record.limit != Some(Limit::Question)
            })
            .map(|record| {
                let limit = record.limit.unwrap_or(Limit::Rounds);
                AiWaitingRun {
                    line: limit_line(limit, &limits_of(&record), record.budgets, self.lang()),
                    run: record.id,
                    orb: record.orb_id,
                    chat: record.chat_id,
                    title: record.title.filter(|title| !title.trim().is_empty()),
                    limit,
                    since: record.finished,
                }
            })
            .collect()
    }

    /// The run that waits in `chat`, if one does.
    pub(crate) fn waiting_in(&self, engine: &WorkspaceEngine, chat: &str) -> Option<String> {
        let known = lock(&self.state)
            .runs
            .values()
            .find(|run| {
                run.chat == chat && run.waiting.is_some_and(|limit| limit != Limit::Question)
            })
            .map(|run| run.id.clone());
        known.or_else(|| {
            orbs::runs(engine, None)
                .unwrap_or_default()
                .into_iter()
                .find(|record| {
                    record.chat_id == chat
                        && record.status == RunStatus::Waiting
                        && record.limit != Some(Limit::Question)
                })
                .map(|record| record.id)
        })
    }

    /// Let the waiting run `id` continue with one more budget, for the
    /// plugin `plugin`. A plain chat's run that Noura no longer holds asks
    /// `provider`, or the provider of its last answer.
    pub(crate) fn continue_run(
        self: &Arc<Self>,
        plugin: &str,
        id: &str,
        provider: Option<&str>,
    ) -> Result<AiRun, ServiceError> {
        let engine = self.engine()?;
        let mut record = engine
            .read_object(id)
            .ok()
            .and_then(|object| orb::read_orb_run(&object).ok())
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))?;
        if record.status != RunStatus::Waiting {
            return Err(ServiceError::Failed("This run isn't waiting.".to_owned()));
        }
        if record.limit == Some(Limit::Question) {
            return Err(ServiceError::Failed(
                "This run waits for your answer to its question.".to_owned(),
            ));
        }
        let (known, busy) = {
            let state = lock(&self.state);
            (
                state.runs.contains_key(id),
                state
                    .runs
                    .values()
                    .any(|run| run.chat == record.chat_id && run.live()),
            )
        };
        if busy {
            return Err(ServiceError::Failed(
                "This chat is still answering your last message.".to_owned(),
            ));
        }
        if self.executor_role() == crate::ExecutorRole::ClientOnly
            && record.orb_id != orb::DEFAULT_ORB_ID
        {
            if !self.can_queue_remotely(&engine) {
                return Err(ServiceError::Failed(orbs::CLIENT_ONLY_ORB_ERROR.to_owned()));
            }
            record.budgets = record.budgets.max(1) + 1;
            orbs::update_record(
                &engine,
                id,
                Some(&record.relative_path),
                &[
                    (
                        "status",
                        Value::String(RunStatus::Queued.as_str().to_owned()),
                    ),
                    ("limit", Value::Null),
                    ("budgets", Value::from(record.budgets)),
                    ("denials", Value::from(0)),
                    ("finished", Value::Null),
                    ("executor", Value::Null),
                    ("stop_requested", Value::Bool(false)),
                ],
            )
            .map_err(service_error)?;
            self.changed();
            return Ok(self.queued_ai_run(id, &record.chat_id, "remote"));
        }
        if !known {
            self.restore_run(plugin, &engine, &record, provider)?;
        }
        record.budgets = record.budgets.max(1) + 1;
        record.denials = 0;
        record.limit = None;
        record.status = RunStatus::Running;
        orbs::update_record(
            &engine,
            id,
            Some(&record.relative_path),
            &[
                (
                    "status",
                    Value::String(RunStatus::Running.as_str().to_owned()),
                ),
                ("limit", Value::Null),
                ("budgets", Value::from(record.budgets)),
                ("denials", Value::from(0)),
                ("finished", Value::Null),
            ],
        )
        .map_err(service_error)?;
        {
            let mut state = lock(&self.state);
            if let Some(run) = state.runs.get_mut(id) {
                run.status = AiRunStatus::Streaming;
                run.failure = None;
                run.waiting = None;
                run.interrupted = false;
                run.stop_requested = false;
                run.resumed = true;
                run.text.clear();
                run.message = None;
                run.tool_calls.clear();
                run.asking = None;
                run.usage = super::machine::Usage::default();
                run.limits = limits_of(&record);
                run.record = Some(Record::of(&record));
            }
        }
        let messages = engine
            .read_chat(&record.chat_id)
            .map(|read| read.messages)
            .map_err(service_error)?;
        if let Err(error) = self.take_up(&engine, &record, &messages, true) {
            tracing::warn!(code = %error.code, "a waiting run didn't continue");
            self.fail(id, &error);
        }
        self.changed();
        self.redraw_run(id);
        self.read_run(id)
    }

    /// A new message went to `chat`: a run that waited there won't
    /// continue, so it ends cancelled.
    pub(crate) fn cancel_waiting(&self, engine: &WorkspaceEngine, chat: &str) {
        {
            let mut state = lock(&self.state);
            for run in state.runs.values_mut() {
                if run.chat == chat
                    && run
                        .waiting
                        .take_if(|limit| *limit != Limit::Question)
                        .is_some()
                {
                    run.status = AiRunStatus::Cancelled;
                    run.failure = None;
                }
            }
        }
        let waiting = orbs::runs(engine, None)
            .unwrap_or_default()
            .into_iter()
            .filter(|record| {
                record.chat_id == chat
                    && record.status == RunStatus::Waiting
                    && record.limit != Some(Limit::Question)
            });
        for record in waiting {
            if let Err(error) = orbs::update_record(
                engine,
                &record.id,
                Some(&record.relative_path),
                &[(
                    "status",
                    Value::String(RunStatus::Cancelled.as_str().to_owned()),
                )],
            ) {
                tracing::warn!(code = %error.code, "a waiting run kept its status");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_says_where_it_stopped_and_what_continue_gives() {
        let you = Limits::run(false);
        let triggered = Limits::run(true);
        let capped = Limits {
            money: Some(5_250_000),
            ..you
        };
        for (limit, limits, budgets, line) in [
            (
                Limit::Rounds,
                &you,
                1,
                "Stopped after 50 steps. Continue for up to 50 more.",
            ),
            (
                Limit::Rounds,
                &you,
                2,
                "Stopped after 100 steps. Continue for up to 50 more.",
            ),
            (
                Limit::Time,
                &you,
                1,
                "Stopped after 30 minutes. Continue for up to 30 minutes more.",
            ),
            (
                Limit::Time,
                &you,
                2,
                "Stopped after 1 hour. Continue for up to 30 minutes more.",
            ),
            (
                Limit::Time,
                &triggered,
                1,
                "Stopped after 2 hours. Continue for up to 2 hours more.",
            ),
            (
                Limit::Tokens,
                &you,
                1,
                "Stopped after using all its tokens. Continue to give it as many again.",
            ),
            (
                Limit::Denials,
                &you,
                3,
                "Stopped after you said no 3 times in a row. Continue to let it try again.",
            ),
            (
                Limit::Money,
                &capped,
                2,
                "Stopped after spending $10.50. Continue to spend up to $5.25 more.",
            ),
        ] {
            assert_eq!(limit_line(limit, limits, budgets, Lang::En), line);
        }
        assert_eq!(
            limit_line(Limit::Rounds, &you, 1, Lang::Fr),
            "Arrêté après 50 étapes. Continuez pour en faire jusqu'à 50 de plus."
        );
        assert_eq!(
            limit_line(Limit::Time, &triggered, 1, Lang::Es),
            "Se detuvo tras 2 horas. Continúa hasta 2 horas más."
        );
    }
}
