//! The file you're looking at, as plugins read it with `active-file`: the
//! file of the main pane's tab you activated last, in the window you used
//! last. Each window reports its own, and the plugins service picks the
//! one of the window you used last. A plugin that read it while it drew
//! its views draws them again when it changes.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

/// The file you're looking at, shared by every running plugin, with a
/// number that counts its changes.
#[derive(Clone, Default)]
pub(crate) struct ActiveFile(Arc<Mutex<(Option<String>, u64)>>);

impl ActiveFile {
    pub(crate) fn path(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .0
            .clone()
    }

    /// Counts the times the path changed.
    pub(crate) fn generation(&self) -> u64 {
        self.0.lock().unwrap_or_else(|error| error.into_inner()).1
    }

    /// Take `path`, and say whether it differs from the one before.
    pub(crate) fn set(&self, path: Option<String>) -> bool {
        let mut current = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if current.0 == path {
            return false;
        }
        current.0 = path;
        current.1 += 1;
        true
    }

    /// One running plugin's reads of it.
    pub(crate) fn reads(&self) -> ActiveFileReads {
        ActiveFileReads {
            file: self.clone(),
            read: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// One running plugin's reads of the file you're looking at, which note
/// that the plugin read it.
#[derive(Clone)]
pub(crate) struct ActiveFileReads {
    file: ActiveFile,
    read: Arc<AtomicBool>,
}

impl ActiveFileReads {
    /// The path, as the plugin reads it.
    pub(crate) fn read(&self) -> Option<String> {
        self.read.store(true, Ordering::Relaxed);
        self.file.path()
    }

    /// Start watching for reads, as before the plugin draws its views, and
    /// return the path's generation now.
    pub(crate) fn watch(&self) -> u64 {
        self.read.store(false, Ordering::Relaxed);
        self.file.generation()
    }

    /// Whether the plugin read the path since [`Self::watch`].
    pub(crate) fn was_read(&self) -> bool {
        self.read.load(Ordering::Relaxed)
    }
}

/// The path each window shows, as it last reported it.
#[derive(Default)]
pub(crate) struct WindowFiles(Vec<(crate::session::WindowKey, Option<String>)>);

impl WindowFiles {
    pub(crate) fn set(&mut self, window: crate::session::WindowKey, path: Option<String>) {
        match self.0.iter_mut().find(|(key, _)| *key == window) {
            Some((_, shown)) => *shown = path,
            None => self.0.push((window, path)),
        }
    }

    pub(crate) fn forget(&mut self, window: crate::session::WindowKey) {
        self.0.retain(|(key, _)| *key != window);
    }

    pub(crate) fn get(&self, window: crate::session::WindowKey) -> Option<String> {
        self.0
            .iter()
            .find(|(key, _)| *key == window)
            .and_then(|(_, path)| path.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_counts_and_reads_are_noted_from_a_watch_on() {
        let file = ActiveFile::default();
        let reads = file.reads();
        assert!(!file.set(None));
        assert!(file.set(Some("Garden.md".to_owned())));
        assert!(!file.set(Some("Garden.md".to_owned())));
        assert_eq!(file.generation(), 1);

        assert_eq!(reads.watch(), 1);
        assert!(!reads.was_read());
        assert_eq!(reads.read().as_deref(), Some("Garden.md"));
        assert!(reads.was_read());
        reads.watch();
        assert!(!reads.was_read());
    }
}
