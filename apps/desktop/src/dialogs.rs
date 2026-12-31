//! The system's folder and file dialogs, which never wait in the event
//! loop. winit ends the app when a click reaches it while it still handles
//! another event, as it does under a dialog that blocks one.

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use app_ui::{Answer, FolderPicker};

/// Whether a dialog is open, in whichever window.
static OPEN: AtomicBool = AtomicBool::new(false);

/// The one open dialog, until it drops.
struct Turn;

impl Turn {
    /// The turn to open a dialog, unless one is open.
    fn take() -> Option<Self> {
        (!OPEN.swap(true, Ordering::AcqRel)).then_some(Self)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::Release);
    }
}

/// What a dialog lets you choose.
#[derive(Clone, Copy)]
enum Kind {
    Folder,
    Files,
}

/// The system's dialogs.
pub struct SystemFolderPicker;

impl FolderPicker for SystemFolderPicker {
    fn pick_folder(&mut self, title: &str, answer: Answer) {
        open(title, Kind::Folder, None, answer);
    }

    fn pick_files(&mut self, title: &str, answer: Answer) {
        open(title, Kind::Files, None, answer);
    }

    fn pick_files_filtered(&mut self, title: &str, extensions: &[&str], answer: Answer) {
        let filter: Vec<String> = extensions.iter().map(|ext| (*ext).to_owned()).collect();
        open(title, Kind::Files, Some(filter), answer);
    }
}

fn open(title: &str, kind: Kind, extensions: Option<Vec<String>>, answer: Answer) {
    // Without a turn, `answer` drops, which cancels.
    if let Some(turn) = Turn::take() {
        native::open(title.to_owned(), kind, extensions, move |paths| {
            drop(turn);
            answer.send(paths);
        });
    }
}

/// AppKit shows the dialog as a sheet on the window and calls back.
#[cfg(target_os = "macos")]
mod native {
    use dispatch2::DispatchQueue;
    use rfd::{AsyncFileDialog, FileHandle};

    use super::{Kind, PathBuf};

    pub fn open(
        title: String,
        kind: Kind,
        extensions: Option<Vec<String>>,
        chosen: impl FnOnce(Vec<PathBuf>) + Send + 'static,
    ) {
        // The main queue runs this between events: the window says it lost
        // the keyboard as the sheet opens, which winit must be free to take.
        DispatchQueue::main().exec_async(move || {
            let mut dialog = AsyncFileDialog::new().set_title(title);
            if let Some(exts) = &extensions {
                let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                if !refs.is_empty() {
                    dialog = dialog.add_filter("Calendar", &refs);
                }
            }
            let wait: Box<dyn FnOnce() -> Vec<FileHandle> + Send> = match kind {
                Kind::Folder => {
                    let folder = dialog.pick_folder();
                    Box::new(|| futures::executor::block_on(folder).into_iter().collect())
                }
                Kind::Files => {
                    let files = dialog.pick_files();
                    Box::new(|| futures::executor::block_on(files).unwrap_or_default())
                }
            };
            std::thread::spawn(move || chosen(wait().into_iter().map(Into::into).collect()));
        });
    }
}

/// The dialog runs on a thread of its own. On Windows it belongs to the
/// window that asked, which takes no clicks meanwhile.
#[cfg(not(target_os = "macos"))]
mod native {
    use rfd::FileDialog;

    use super::{Kind, PathBuf};

    pub fn open(
        title: String,
        kind: Kind,
        extensions: Option<Vec<String>>,
        chosen: impl FnOnce(Vec<PathBuf>) + Send + 'static,
    ) {
        let mut dialog = FileDialog::new().set_title(title);
        if let Some(exts) = &extensions {
            let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
            if !refs.is_empty() {
                dialog = dialog.add_filter("Calendar", &refs);
            }
        }
        #[cfg(target_os = "windows")]
        let dialog = match owner::Owner::find() {
            Some(owner) => dialog.set_parent(&owner),
            None => dialog,
        };
        std::thread::spawn(move || {
            chosen(match kind {
                Kind::Folder => dialog.pick_folder().into_iter().collect(),
                Kind::Files => dialog.pick_files().unwrap_or_default(),
            });
        });
    }

    #[cfg(target_os = "windows")]
    mod owner {
        use std::num::NonZeroIsize;

        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
        use winit::raw_window_handle::{
            DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
            Win32WindowHandle, WindowHandle,
        };

        /// The active window of the UI thread.
        pub struct Owner(NonZeroIsize);

        impl Owner {
            pub fn find() -> Option<Self> {
                // SAFETY: the call takes no arguments and touches no memory.
                let window = unsafe { GetActiveWindow() };
                NonZeroIsize::new(window as isize).map(Self)
            }
        }

        impl HasWindowHandle for Owner {
            fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
                let handle = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
                // SAFETY: Windows checks the handle when the dialog opens,
                // so one whose window closed only opens no dialog.
                Ok(unsafe { WindowHandle::borrow_raw(handle) })
            }
        }

        impl HasDisplayHandle for Owner {
            fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
                Ok(DisplayHandle::windows())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_dialog_opens_at_a_time() {
        let first = Turn::take().expect("no dialog is open");
        assert!(Turn::take().is_none());
        drop(first);
        assert!(Turn::take().is_some());
    }
}
