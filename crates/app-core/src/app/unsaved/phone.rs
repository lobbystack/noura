//! Text that wasn't saved, on a phone: the system may end Noura whenever it
//! isn't in front, or let it go on. The text waits in the app data folder
//! from the moment it's offered until you copy or dismiss it, or until it's
//! saved after all.

use super::App;

impl App {
    /// Save every open note and what you typed, as Noura leaves the front,
    /// and keep what couldn't be saved. Noura may go on after this. Returns
    /// whether every note is on disk.
    pub fn save_before_suspension(&mut self) -> bool {
        let saved = self.save_notes_before_exit();
        self.load_kept_texts();
        saved
    }

    /// Keep the text the notice offers, since whoever shows it may end
    /// before you answer.
    pub fn keep_notice_text(&mut self) {
        self.gather_unsaved();
        self.keep_unsaved();
        self.load_kept_texts();
    }

    /// You copied or dismissed `text`, or it was saved after all, so it
    /// isn't offered again. The next text that waits shows.
    pub fn forget_unsaved(&mut self, text: &str) {
        if let Some(ending) = &mut self.unsaved.ending {
            ending.retain(|other| other.text != text);
        }
        let shown = self.notice_text() == Some(text);
        let waited = self.unsaved.kept.iter().any(|other| other.text == text);
        if waited {
            self.unsaved.kept.retain(|other| other.text != text);
            self.change_kept_texts(|kept| {
                kept.retain(|other| other.text != text);
                true
            });
        }
        if shown {
            self.dismiss_notice();
        }
        if waited && self.notice().is_none() {
            self.offer_kept_text();
        }
    }
}
