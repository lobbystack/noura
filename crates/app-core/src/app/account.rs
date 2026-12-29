//! The sync account screens every window shares.

use std::path::PathBuf;
use std::sync::Arc;

use super::App;
use crate::NoteSession;
use crate::account::{AccountAction, AccountBackend, AccountScreen, Id};
use crate::folder_sync::{FolderSyncAction, FolderSyncBackend, FolderSyncScreen};
use crate::members::{MembersAction, MembersBackend, MembersScreen};
use crate::shares::{ShareAction, ShareBackend, ShareScreen};
use crate::sync::workspace::is_empty_folder;

impl App {
    /// What the account screens show.
    pub fn account(&self) -> AccountScreen {
        self.session.account().screen()
    }

    /// Whether another of your devices removed this computer.
    pub(super) fn device_removed(&self) -> bool {
        matches!(
            self.account().phase,
            crate::account::AccountPhase::Removed { .. }
        )
    }

    /// Carries out what you did on the account screens.
    pub fn account_action(&self, action: AccountAction) {
        self.session.account().act(action);
    }

    /// Deletes the signed-in sync account on the server, clears local
    /// credentials, and detaches synced workspace bindings while leaving
    /// workspace files untouched on disk.
    pub fn delete_account(&self) {
        self.account_action(AccountAction::DeleteAccount);
    }

    /// Downloads the workspace you joined into `folder` once the windows
    /// show it (§11).
    pub fn download_invited(&mut self, folder: PathBuf) {
        let action = AccountAction::DownloadInvited(folder.clone());
        self.download_into(action, folder);
    }

    /// Downloads `workspace` of your account into `folder` once the windows
    /// show it (§15, §18).
    pub fn download_workspace(&mut self, workspace: Id, folder: PathBuf) {
        let action = AccountAction::Download {
            workspace,
            folder: folder.clone(),
        };
        self.download_into(action, folder);
    }

    /// Starts `action` and shows `folder`: an empty folder becomes a new
    /// workspace named after it, and a folder that holds a workspace opens,
    /// as the folder you synced before an owner set this workspace up again
    /// does (§14). A plain folder with files stays as it is.
    fn download_into(&mut self, action: AccountAction, folder: PathBuf) {
        if folder.join(local_core::WORKSPACE_MANIFEST_PATH).exists() {
            self.account_action(action);
            self.open_folder(folder);
        } else if is_empty_folder(&folder).unwrap_or(false) {
            self.account_action(action);
            self.create_workspace(folder);
        } else {
            self.account_action(AccountAction::FolderNotEmpty);
        }
    }

    /// Ends a download whose folder didn't open, which would wait forever.
    pub(super) fn folder_failed_to_open(&self) {
        if self.account().download_pending() {
            self.account_action(AccountAction::CancelDownload);
        }
    }

    /// Runs the account screens with `backend`, such as the desktop's
    /// [`LiveAccount`](crate::account::live::LiveAccount). Every window
    /// hears when the screens change.
    pub fn set_account_backend(&self, backend: Arc<dyn AccountBackend>) {
        self.session.set_account(backend);
    }

    /// What the Workspace sync section shows.
    pub fn folder_sync(&self) -> FolderSyncScreen {
        self.session.folder_sync().screen()
    }

    /// When the workspace last synced, in a line, while sync stands still.
    pub fn last_synced(&self, screen: &FolderSyncScreen) -> Option<String> {
        let zone = self.system.time_zone();
        screen.last_synced(self.system.now(), &zone, &self.effective_locale())
    }

    /// Where the windows reach text-mode notes.
    pub(crate) fn text_bridge(&self) -> Option<Arc<crate::text_bridge::TextBridge>> {
        self.session.folder_sync().text_bridge()
    }

    /// Carries out what you did in the Workspace sync section.
    pub fn folder_sync_action(&self, action: FolderSyncAction) {
        self.session.folder_sync().act(action);
    }

    /// Runs the open workspace's sync with `backend`, such as the desktop's
    /// [`LiveAccount`](crate::account::live::LiveAccount), which hears of
    /// each workspace the windows open.
    pub fn set_folder_sync_backend(&self, backend: Arc<dyn FolderSyncBackend>) {
        self.session.set_folder_sync(backend);
    }

    /// What the Members section shows.
    pub fn members(&self) -> MembersScreen {
        self.session.members().screen()
    }

    /// Carries out what you did in the Members section.
    pub fn members_action(&self, action: MembersAction) {
        self.session.members().act(action);
    }

    /// Runs the Members section with `backend`, such as the desktop's
    /// [`LiveAccount`](crate::account::live::LiveAccount).
    pub fn set_members_backend(&self, backend: Arc<dyn MembersBackend>) {
        self.session.set_members(backend);
    }

    /// What the share dialog shows.
    pub fn share_screen(&self) -> ShareScreen {
        self.session.shares().screen()
    }

    /// Carries out what you did in the share dialog.
    pub fn share_action(&self, action: ShareAction) {
        self.session.shares().act(action);
    }

    /// Runs the share dialog with `backend`, such as the desktop's
    /// [`LiveAccount`](crate::account::live::LiveAccount).
    pub fn set_share_backend(&self, backend: Arc<dyn ShareBackend>) {
        self.session.set_shares(backend);
    }

    /// Share link on the open note: opens the share dialog for it.
    pub fn share_open_note(&mut self) {
        let Some(note) = self.active_note_for_sharing() else {
            return;
        };
        self.session.shares().act(note);
    }

    /// Whether Share Link has a note to share: a Markdown note Noura
    /// could read, in the active tab.
    pub(super) fn can_share_open_note(&self) -> bool {
        self.active_markdown_note().is_some()
    }

    /// The note in the active tab, when it's a Markdown note Noura could
    /// read.
    fn active_markdown_note(&self) -> Option<&NoteSession> {
        let note = self.note(self.active_tab()?.id())?;
        note.relative_path()
            .to_ascii_lowercase()
            .ends_with(".md")
            .then_some(note)
    }

    /// The Open action of the note in the active tab, when it's a Markdown
    /// note Noura could read.
    fn active_note_for_sharing(&self) -> Option<ShareAction> {
        let note = self.active_markdown_note()?;
        Some(ShareAction::Open {
            path: note.relative_path().to_owned(),
            name: note.name(),
            text: note.text().to_owned(),
        })
    }
}
