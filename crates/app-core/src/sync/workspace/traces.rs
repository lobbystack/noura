//! Finds the objects that could be where a file came from, by what they
//! left behind: their bytes, their frontmatter ID, their paths and names.
//! [`super::copies`] asks about each file it uploads, so it looks these up
//! instead of reading every object each time.
//!
//! The index only narrows the search: whoever asks checks each object it
//! returns. It exists while the workspace has a restricted object, and
//! [`super::state::Objects`] tells it about every object that may have
//! changed, which it reads again before the next answer.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use sync_protocol::matching::fold;
use sync_protocol::types::{Digest, Id};

use super::state::{Object, Touched};

/// One thing two objects or files can have in common.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Trace {
    /// A revision one of its states named.
    Bytes(Digest),
    /// Its frontmatter ID.
    Id(String),
    /// A path it had, folded.
    Path(String),
    /// The last part of a path it had, folded.
    Name(String),
}

impl Trace {
    pub(super) fn bytes(revision: &Digest) -> Self {
        Self::Bytes(*revision)
    }

    pub(super) fn id(object_id: &str) -> Self {
        Self::Id(object_id.to_owned())
    }

    pub(super) fn path(path: &str) -> Self {
        Self::Path(fold(path))
    }

    /// `name` is folded already.
    pub(super) fn name(name: &str) -> Self {
        Self::Name(name.to_owned())
    }

    fn of(object: &Object) -> BTreeSet<TraceKey> {
        let mut traces = Vec::new();
        if !object.object_id.is_empty() {
            traces.push(Self::id(&object.object_id));
        }
        for content in object.states.values().filter_map(|s| s.content.as_ref()) {
            traces.push(Self::bytes(&content.revision));
            if !content.delete {
                let name = content.path.rsplit('/').next().unwrap_or(&content.path);
                traces.push(Self::name(&fold(name)));
                traces.push(Self::path(&content.path));
            }
        }
        traces.iter().map(Self::key).collect()
    }

    /// Two traces that share a key only cost a look at one more object.
    fn key(&self) -> TraceKey {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

type TraceKey = u64;

/// The index over one map of objects.
#[derive(Debug, Default)]
pub(super) struct Traces(Mutex<Inner>);

/// A copy reads the objects again.
impl Clone for Traces {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[derive(Debug)]
struct Inner {
    /// What may have changed since the index last read it.
    stale: Touched,
    restricted: BTreeSet<Id>,
    /// Absent while no object is restricted.
    index: Option<Index>,
    /// Answers with every object, for a test to compare with.
    #[cfg(feature = "test-hooks")]
    scans: bool,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            stale: Touched {
                all: true,
                rids: BTreeSet::new(),
            },
            restricted: BTreeSet::new(),
            index: None,
            #[cfg(feature = "test-hooks")]
            scans: false,
        }
    }
}

#[derive(Debug, Default)]
struct Index {
    by_trace: HashMap<TraceKey, BTreeSet<Id>>,
    of: BTreeMap<Id, BTreeSet<TraceKey>>,
}

impl Index {
    fn read(&mut self, rid: Id, object: Option<&Object>) {
        let new = object.map(Trace::of).unwrap_or_default();
        let old = self.of.remove(&rid).unwrap_or_default();
        for key in old.difference(&new) {
            if let Some(rids) = self.by_trace.get_mut(key) {
                rids.remove(&rid);
                if rids.is_empty() {
                    self.by_trace.remove(key);
                }
            }
        }
        for key in new.difference(&old) {
            self.by_trace.entry(*key).or_default().insert(rid);
        }
        if !new.is_empty() {
            self.of.insert(rid, new);
        }
    }
}

impl Inner {
    fn refresh(&mut self, objects: &BTreeMap<Id, Object>) {
        let stale = std::mem::take(&mut self.stale);
        if stale.all {
            let restricted = objects.iter().filter(|(_, o)| o.domain.is_some());
            self.restricted = restricted.map(|(rid, _)| *rid).collect();
            self.index = None;
        }
        for rid in &stale.rids {
            if objects.get(rid).is_some_and(|o| o.domain.is_some()) {
                self.restricted.insert(*rid);
            } else {
                self.restricted.remove(rid);
            }
        }
        if self.restricted.is_empty() {
            self.index = None;
        } else if let Some(index) = &mut self.index {
            for rid in stale.rids {
                index.read(rid, objects.get(&rid));
            }
        }
    }
}

impl Traces {
    pub(super) fn touch(&mut self, rid: Id) {
        let inner = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        if !inner.stale.all {
            inner.stale.rids.insert(rid);
        }
    }

    pub(super) fn touch_all(&mut self) {
        let inner = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        inner.stale.all = true;
        inner.stale.rids.clear();
    }

    fn fresh(&self, objects: &BTreeMap<Id, Object>) -> std::sync::MutexGuard<'_, Inner> {
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        inner.refresh(objects);
        inner
    }

    /// The objects of restricted domains.
    pub(super) fn restricted(&self, objects: &BTreeMap<Id, Object>) -> BTreeSet<Id> {
        self.fresh(objects).restricted.clone()
    }

    pub(super) fn any_restricted(&self, objects: &BTreeMap<Id, Object>) -> bool {
        !self.fresh(objects).restricted.is_empty()
    }

    /// Every object that has one of `traces`, and perhaps a few others, or
    /// none in a workspace without restricted objects.
    pub(super) fn with_any(&self, objects: &BTreeMap<Id, Object>, traces: &[Trace]) -> Vec<Id> {
        let mut inner = self.fresh(objects);
        #[cfg(feature = "test-hooks")]
        if inner.scans {
            return objects.keys().copied().collect();
        }
        if inner.restricted.is_empty() {
            return Vec::new();
        }
        let index = inner.index.get_or_insert_with(|| {
            let mut index = Index::default();
            for (rid, object) in objects {
                index.read(*rid, Some(object));
            }
            index
        });
        let mut found = Vec::new();
        for trace in traces {
            if let Some(rids) = index.by_trace.get(&trace.key()) {
                found.extend(rids.iter().copied());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn scan(&mut self, scans: bool) {
        let inner = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        inner.scans = scans;
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn scans(&self) -> bool {
        let inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        inner.scans
    }
}
