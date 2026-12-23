//! What the footer under a finished answer says: the model that wrote it,
//! how long its run worked and when it finished, worded by
//! [`copy::answer_details`]. A chat draws again each time text arrives, so
//! what each run's record says stays in memory, and the record is read
//! again only once its file changed.

use std::collections::HashMap;
use std::time::SystemTime;

use jiff::Timestamp;
use local_core::{ChatMessage, WorkspaceEngine};
use workspace_format::orb;

use super::super::{Ai, copy, lock, models};
use crate::i18n::Lang;

/// What the footers know, by run and by model.
#[derive(Default)]
pub(crate) struct Known {
    runs: HashMap<String, Run>,
    /// The version of the providers the names come from, and the name of
    /// each model by its provider and its ID.
    names: (u64, HashMap<(Option<String>, String), String>),
    /// How many times a record was read, which tests count.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    reads: usize,
}

/// What a run's record said when Noura last read it.
struct Run {
    /// Where the record was, and its file's size and modification time
    /// then. None when Noura found no record, or the file changed while
    /// Noura read it.
    file: Option<(String, (u64, Option<SystemTime>))>,
    /// For a run with no record: the revision of the answer that looked,
    /// so Noura looks again once the answer changes.
    looked: String,
    worked: Option<String>,
    finished: Option<Timestamp>,
}

impl Known {
    /// What the record of the run that wrote `answer` says: how long the
    /// run worked, and when it finished.
    fn run(
        &mut self,
        engine: &WorkspaceEngine,
        answer: &ChatMessage,
    ) -> (Option<String>, Option<Timestamp>) {
        let id = answer.run_id.as_str();
        let path = match self.runs.get(id) {
            Some(known) => match &known.file {
                Some((path, version)) => {
                    if engine.file_version(path).ok().as_ref() == Some(version) {
                        return (known.worked.clone(), known.finished);
                    }
                    Some(path.clone())
                }
                None if known.looked == answer.revision => {
                    return (known.worked.clone(), known.finished);
                }
                None => None,
            },
            None => None,
        };
        self.reads += 1;
        // The version comes before the read, so a write in between shows
        // as a change next time.
        let path = path.or_else(|| Some(engine.read_object(id).ok()?.relative_path));
        let before = path
            .as_deref()
            .and_then(|path| engine.file_version(path).ok());
        let object = engine.read_object(id).ok();
        let record = object
            .as_ref()
            .and_then(|object| orb::read_orb_run(object).ok());
        let file = object.and_then(|object| {
            let after = engine.file_version(&object.relative_path).ok()?;
            (path.as_deref() == Some(object.relative_path.as_str()) && before == Some(after))
                .then_some((object.relative_path, after))
        });
        // How long it worked counts once it ended.
        let finished = record
            .as_ref()
            .and_then(|record| record.finished.as_deref()?.parse::<Timestamp>().ok());
        let worked = record
            .filter(|_| finished.is_some())
            .map(|record| copy::duration(record.seconds));
        self.runs.insert(
            id.to_owned(),
            Run {
                file,
                looked: answer.revision.clone(),
                worked: worked.clone(),
                finished,
            },
        );
        (worked, finished)
    }

    /// Forget what the record of the run `id` said, as after Noura wrote
    /// it.
    pub(crate) fn forget(&mut self, id: &str) {
        self.runs.remove(id);
    }
}

impl Ai {
    /// The details of the finished answer `answer`, worded for `lang`.
    pub(super) fn answer_details(
        &self,
        engine: &WorkspaceEngine,
        answer: &ChatMessage,
        lang: Lang,
    ) -> String {
        let model = answer
            .model_id
            .as_deref()
            .filter(|model| !model.trim().is_empty())
            .map(|model| self.model_name(answer.provider_id.as_deref(), model));
        let (worked, finished) = lock(&self.answers).run(engine, answer);
        let finished = finished.or_else(|| answer.updated.parse::<Timestamp>().ok());
        let now = self.system.now();
        copy::answer_details(
            model.as_deref(),
            worked.as_deref(),
            finished,
            (now, &self.system.time_zone()),
            lang,
        )
    }

    /// The name of the model `model` of the provider `provider`: the one
    /// the provider offers it by, else Noura's own, else its ID.
    fn model_name(&self, provider: Option<&str>, model: &str) -> String {
        let version = self.version();
        let key = (provider.map(str::to_owned), model.to_owned());
        {
            let mut known = lock(&self.answers);
            if known.names.0 != version {
                known.names = (version, HashMap::new());
            }
            if let Some(name) = known.names.1.get(&key) {
                return name.clone();
            }
        }
        let providers = self
            .store()
            .ok()
            .and_then(|store| store.list_providers().ok())
            .unwrap_or_default();
        let name = match providers
            .iter()
            .find(|known| Some(known.id.as_str()) == provider)
        {
            Some(provider) => models::offered(&self.model_list(), provider, self.system.now())
                .into_iter()
                .find(|offered| offered.id == model)
                .map_or_else(
                    || models::name(&provider.kind, model),
                    |offered| offered.name,
                ),
            // A provider you removed leaves the ID, which names a Claude
            // model well enough.
            None => models::name("anthropic", model),
        };
        lock(&self.answers).names.1.insert(key, name.clone());
        name
    }

    /// How many times the footers read a run's record.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn answer_record_reads(&self) -> usize {
        lock(&self.answers).reads
    }
}
