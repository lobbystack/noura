//! The system's folder and file dialogs. A window opens one and keeps
//! drawing: a dialog that waited inside a frame would let the next click
//! enter the event loop a second time, which ends the app. What you chose
//! arrives in a later frame.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
};

use app_core::account::Id as WorkspaceId;
use egui::{Context, ViewportId};

use crate::plugin_view::Attach;

/// Asks the person for a folder or files. The desktop app shows the system
/// dialog; tests answer with their own. Neither call waits for the person.
pub trait FolderPicker: Send {
    /// Open the folder dialog, which gives `answer` the chosen folder.
    fn pick_folder(&mut self, title: &str, answer: Answer);

    /// Open the file dialog, which gives `answer` the chosen files.
    fn pick_files(&mut self, title: &str, answer: Answer);

    /// Open the file dialog filtered to `extensions` (without leading dots),
    /// giving `answer` the chosen files.
    fn pick_files_filtered(&mut self, title: &str, extensions: &[&str], answer: Answer) {
        let _ = extensions;
        self.pick_files(title, answer);
    }
}

/// Where a dialog leaves what the person chose, from any thread. Dropping
/// it is the same as Cancel.
pub struct Answer {
    chosen: Sender<Vec<PathBuf>>,
    ctx: Context,
    window: ViewportId,
}

impl Answer {
    /// The person chose `paths`, none when they canceled.
    pub fn send(self, paths: Vec<PathBuf>) {
        // A window that closed meanwhile needs no answer.
        let _ = self.chosen.send(paths);
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        // The window takes only the first answer, so this counts as Cancel
        // when none came before it.
        let _ = self.chosen.send(Vec::new());
        self.ctx.request_repaint_of(self.window);
    }
}

/// What the open dialog's answer is for.
pub(crate) enum Purpose {
    OpenFolder,
    PlaceWorkspace,
    InstallPlugin,
    DownloadInvited,
    DownloadWorkspace(WorkspaceId),
    ExportKit,
    /// The kit's file to recover an account with.
    RecoveryKit,
    /// An `.ics` calendar file to import into the workspace.
    ImportCalendar,
    Attach(Attach),
}

/// A window's dialogs, one at a time.
pub(crate) struct Dialogs {
    picker: Box<dyn FolderPicker>,
    open: Option<(Purpose, Receiver<Vec<PathBuf>>)>,
}

impl Dialogs {
    pub(crate) fn new(picker: Box<dyn FolderPicker>) -> Self {
        Self { picker, open: None }
    }

    /// Open the dialog for `purpose`, unless one is open already.
    pub(crate) fn ask(&mut self, ctx: &Context, purpose: Purpose, title: &str) {
        if self.open.is_some() {
            return;
        }
        let (chosen, answers) = channel();
        let answer = Answer {
            chosen,
            ctx: ctx.clone(),
            window: ctx.viewport_id(),
        };
        if matches!(purpose, Purpose::ImportCalendar) {
            self.picker.pick_files_filtered(title, &["ics"], answer);
        } else if matches!(purpose, Purpose::Attach(_) | Purpose::RecoveryKit) {
            self.picker.pick_files(title, answer);
        } else {
            self.picker.pick_folder(title, answer);
        }
        self.open = Some((purpose, answers));
    }

    /// What the person chose, once the dialog has closed: no paths when
    /// they canceled.
    pub(crate) fn answered(&mut self) -> Option<(Purpose, Vec<PathBuf>)> {
        let (_, answers) = self.open.as_ref()?;
        let paths = match answers.try_recv() {
            Ok(paths) => paths,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.open.take().map(|(purpose, _)| (purpose, paths))
    }
}
