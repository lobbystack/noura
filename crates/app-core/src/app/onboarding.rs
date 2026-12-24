//! The dialog that creates a workspace or sets up a plain folder, step by
//! step. See [`crate::onboarding`].

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{TryRecvError, channel},
};

use super::{App, Change, Job, Screen, notes::Departure};
use crate::{
    AppError, Platform,
    onboarding::{
        Check, FolderKind, NewPlace, Onboarding, OnboardingStep, check_name, check_place,
    },
};

impl App {
    /// The dialog, while it shows: with no workspace open, or over the
    /// open one once you started a new one from it.
    pub fn onboarding(&self) -> Option<&Onboarding> {
        let shows = match self.screen {
            Screen::Chooser { .. } => true,
            Screen::Workspace => self.onboarding.step != OnboardingStep::Start,
            Screen::Loading => false,
        };
        shows.then_some(&self.onboarding)
    }

    /// Whether a workspace is opening or being made, which nothing in the
    /// dialog can stop. [`App::is_busy`] also counts a look at the disk.
    pub fn is_opening(&self) -> bool {
        self.pending.is_some()
    }

    /// The name of the workspace the launch couldn't open, while it's in
    /// the recent list.
    pub fn failed_workspace_name(&self) -> Option<&str> {
        let failed = self.failed_restore.as_deref()?;
        self.recents
            .iter()
            .find(|recent| recent.workspace_id == failed)
            .map(|recent| recent.name.as_str())
    }

    /// Start a new workspace named `name`, or `name` and a number when
    /// that's taken, in Documents until you choose another place.
    pub fn start_new_workspace(&mut self, name: &str) {
        self.dismiss_notice();
        let parent = self.system.documents_folder();
        let taken = |name: &str| {
            let folder = parent.as_ref().map(|parent| parent.join(name));
            folder.is_some_and(|folder| std::fs::symlink_metadata(folder).is_ok())
        };
        let name = std::iter::once(name.to_owned())
            .chain((2..100).map(|number| format!("{name} {number}")))
            .find(|name| !taken(name))
            .unwrap_or_else(|| name.to_owned());
        self.onboarding = Onboarding {
            step: OnboardingStep::Create,
            name,
            parent,
            plugins: default_plugins(),
            ..Onboarding::default()
        };
        self.check_new_place(false);
    }

    /// Name the new workspace.
    pub fn name_new_workspace(&mut self, name: &str) {
        if self.onboarding.name != name {
            name.clone_into(&mut self.onboarding.name);
            self.check_new_place(false);
        }
    }

    /// Put the new workspace's folder in `parent`.
    pub fn place_new_workspace(&mut self, parent: PathBuf) {
        self.onboarding.parent = Some(parent);
        self.check_new_place(false);
    }

    /// Where the new workspace goes, as people read it.
    pub fn new_workspace_path(&self) -> String {
        self.onboarding
            .target()
            .and_then(|path| Some(self.shown_path(path.to_str()?)))
            .unwrap_or_default()
    }

    /// `path` as people read it: from `~` when it's in their home folder,
    /// except on Windows, which has no such name for it.
    pub fn shown_path(&self, path: &str) -> String {
        if self.platform() == Platform::Windows {
            return path.to_owned();
        }
        let inside = self.system.home_folder().and_then(|home| {
            let rest = Path::new(path).strip_prefix(&home).ok()?;
            Some(Path::new("~").join(rest).to_str()?.to_owned())
        });
        inside.unwrap_or_else(|| path.to_owned())
    }

    /// Go on from the new workspace's name and place to its plugins, once
    /// the disk says it can go there.
    pub fn continue_onboarding(&mut self) {
        if self.onboarding.step == OnboardingStep::Create {
            self.check_new_place(true);
        }
    }

    /// Turn the plugin `id` on or off in the workspace the dialog makes.
    pub fn set_onboarding_plugin(&mut self, id: &str, on: bool) {
        if on {
            self.onboarding.plugins.insert(id.to_owned());
        } else {
            self.onboarding.plugins.remove(id);
        }
        self.listeners.emit(Change::Screen);
    }

    /// Go one step back, or close the dialog from its first step over a
    /// workspace. What you typed and chose stays for the way forward.
    pub fn back_in_onboarding(&mut self) {
        if self.is_opening() {
            return;
        }
        let onboarding = &mut self.onboarding;
        onboarding.problem = None;
        onboarding.check = None;
        if onboarding.step == OnboardingStep::Plugins && onboarding.folder.is_none() {
            onboarding.step = OnboardingStep::Create;
        } else {
            *onboarding = Onboarding::default();
        }
        self.listeners.emit(Change::Screen);
    }

    /// Open the folder someone chose. A workspace opens at once, and a
    /// plain folder goes to the plugins first, with nothing written yet.
    pub fn choose_folder(&mut self, folder: PathBuf) {
        if self.is_opening() {
            return;
        }
        self.dismiss_notice();
        let (sender, answer) = channel();
        let service = self.service.clone();
        let listeners = self.listeners.clone();
        let chosen = folder.clone();
        self.look(move || {
            let _ = sender.send(service.look_at(&chosen));
            listeners.emit(Change::WorkFinished);
        });
        self.onboarding.check = Some(Check::Folder { folder, answer });
        self.listeners.emit(Change::Screen);
    }

    /// Open the folder that already has the new workspace's name.
    pub fn open_taken_folder(&mut self) {
        if let Some(folder) = self.onboarding.target() {
            self.choose_folder(folder);
        }
    }

    /// The last button: create the workspace, or set the folder up, with
    /// the plugins chosen, and open it.
    pub fn finish_onboarding(&mut self) {
        if self.is_opening() || self.onboarding.step != OnboardingStep::Plugins {
            return;
        }
        let (folder, new) = match &self.onboarding.folder {
            Some(folder) => (Some(folder.clone()), false),
            None => (self.onboarding.target(), true),
        };
        let Some(folder) = folder else {
            return;
        };
        self.onboarding.problem = None;
        self.depart(Departure::Open(Job::SetUp {
            folder,
            plugins: self.onboarding.plugins.iter().cloned().collect(),
            new,
        }));
    }

    /// The last button's work failed: the dialog says why, and stays.
    pub(super) fn onboarding_failed(&mut self, error: AppError) {
        if error.code == "folder_exists" {
            self.onboarding.step = OnboardingStep::Create;
            self.onboarding.place = NewPlace::Taken;
        } else {
            self.onboarding.problem = Some(error.message);
        }
        self.listeners.emit(Change::Screen);
    }

    /// The workspace the dialog made is open. A new one starts with an
    /// empty note to type in, and so does a folder with nothing in it.
    pub(super) fn onboarded(&mut self, plugins: &[String]) {
        self.session.plugins().chose(plugins);
        if self
            .tree
            .as_ref()
            .is_some_and(|tree| tree.rows().is_empty())
        {
            self.new_note(Some(""));
        }
    }

    /// See whether the new workspace can go where the dialog says. The
    /// last answer stands until the next one arrives.
    fn check_new_place(&mut self, going_on: bool) {
        self.listeners.emit(Change::Screen);
        let onboarding = &mut self.onboarding;
        onboarding.check = None;
        if let Some(place) = check_name(&onboarding.name) {
            onboarding.place = place;
            return;
        }
        let Some(target) = onboarding.target() else {
            onboarding.place = NewPlace::Refused("Choose a location.".to_owned());
            return;
        };
        if matches!(onboarding.place, NewPlace::Unnamed | NewPlace::Refused(_)) {
            onboarding.place = NewPlace::Free;
        }
        let (sender, answer) = channel();
        onboarding.check = Some(Check::Place { answer, going_on });
        let listeners = self.listeners.clone();
        self.look(move || {
            let _ = sender.send(check_place(&target));
            listeners.emit(Change::WorkFinished);
        });
    }

    /// Run `look` on a thread of its own. When none can start, the answer
    /// it would send never comes, which reads as a failure.
    fn look(&self, look: impl FnOnce() + Send + 'static) {
        let started = std::thread::Builder::new()
            .name("folder-check".into())
            .spawn(look);
        if let Err(error) = started {
            tracing::error!(%error, "could not start the folder check");
        }
    }

    /// Take what the disk said, and go on when a press waited for it.
    pub(super) fn poll_onboarding(&mut self) -> bool {
        match self.onboarding.check.take() {
            None => false,
            Some(Check::Place { answer, going_on }) => {
                let place = match answer.try_recv() {
                    Ok(place) => place,
                    Err(TryRecvError::Empty) => {
                        self.onboarding.check = Some(Check::Place { answer, going_on });
                        return false;
                    }
                    Err(TryRecvError::Disconnected) => {
                        NewPlace::Refused("Noura couldn't check that folder.".to_owned())
                    }
                };
                if going_on && place == NewPlace::Free {
                    self.onboarding.step = OnboardingStep::Plugins;
                }
                self.onboarding.place = place;
                self.listeners.emit(Change::Screen);
                true
            }
            Some(Check::Folder { folder, answer }) => {
                let kind = match answer.try_recv() {
                    Ok(kind) => kind,
                    Err(TryRecvError::Empty) => {
                        self.onboarding.check = Some(Check::Folder { folder, answer });
                        return false;
                    }
                    Err(TryRecvError::Disconnected) => Err(AppError::new(
                        "worker_failed",
                        "Noura couldn't check that folder.",
                    )),
                };
                match kind {
                    Ok(FolderKind::Workspace) => self.open_folder(folder),
                    Ok(FolderKind::Plain) => {
                        self.onboarding = Onboarding {
                            step: OnboardingStep::Plugins,
                            folder: Some(folder),
                            plugins: default_plugins(),
                            ..Onboarding::default()
                        };
                    }
                    Err(error) => self.show_notice("Couldn't open the folder", error, None),
                }
                self.listeners.emit(Change::Screen);
                true
            }
        }
    }
}

fn default_plugins() -> std::collections::BTreeSet<String> {
    local_core::DEFAULT_PLUGINS
        .into_iter()
        .map(str::to_owned)
        .collect()
}
