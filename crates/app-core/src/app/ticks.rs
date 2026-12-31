//! Undoing what you did in the window: a box you checked in a plugin's
//! page or Inbox section, such as a task you marked done, a date of a
//! repeating task you completed or skipped, an entry you moved in a calendar
//! grid, dates of a repeating event you changed there, or a file you moved
//! to the trash. The window says so
//! in a notice with Undo, and ⌘Z undoes it too while you're on the page
//! where you did it, then what you did before it. The notice's Undo only
//! undoes what the notice speaks of.
//! ⌘Z never reaches past something that can't be undone, such as a folder
//! you moved to the trash or a rename.

use std::sync::mpsc::{self, TryRecvError};

use jiff::{Timestamp, civil::Date};
use local_core::KeptFile;
use plugin_host::{Check, Event, ViewKind, ViewNode};
use workspace_format::{
    repeat_dates::{DatesWritten, dates_between},
    repeat_log::handled_between,
};

use super::{App, PluginPlace, plugins::object_named};
use crate::{
    AppError, EntryMove,
    files::{EntryKind, TreeEdit},
    i18n::Lang,
    plugins::{self, NotUndone, Written},
};

/// How many actions a window keeps to undo. Each trashed file stays open.
const MOST_KEPT: usize = 20;

/// What a window can undo.
#[derive(Debug, Default)]
pub(crate) struct UndoList {
    /// What you did, oldest first.
    done: Vec<Done>,
    /// The number the next action gets.
    next: u64,
    /// The actions before this one can't be undone anymore.
    from: u64,
    /// The action the notice that shows offers to undo.
    in_notice: Option<u64>,
}

/// Something you did, in the order of its number.
#[derive(Debug)]
struct Done {
    number: u64,
    what: Undoable,
    /// It couldn't be undone yet, so it goes with its notice.
    failed: bool,
}

/// Something you did that a window can undo.
#[derive(Debug)]
pub(crate) enum Undoable {
    Checked(Ticked),
    Repeated(Repeated),
    Moved(Moved),
    Trashed(Trashed),
}

/// A box you checked, and what the plugin wrote for it.
#[derive(Debug)]
pub(crate) struct Ticked {
    place: PluginPlace,
    item: String,
    title: String,
    written: Vec<Written>,
}

/// A date of a repeating task you completed or skipped, and what the plugins
/// wrote for it.
#[derive(Debug)]
pub(crate) struct Repeated {
    /// The rail page you did it on, or none for a file's properties panel.
    page: Option<String>,
    written: Vec<Written>,
}

impl Repeated {
    /// Whether clearing the box of `object` on `page` takes this back: it
    /// was the task's last date, so its box is checked now.
    fn cleared_by(&self, page: Option<&str>, object: Option<&str>) -> bool {
        self.page.as_deref() == page
            && self.written.iter().any(|written| {
                Some(written.after.id.as_str()) == object
                    && (written.before.as_ref())
                        .and_then(|before| handled_between(before, &written.after))
                        .is_some_and(|handled| handled.next.is_none())
            })
    }
}

/// An entry you moved in a calendar grid, or dates of a repeating event you
/// changed there, and what the plugin wrote for it.
#[derive(Debug)]
pub(crate) struct Moved {
    /// The rail page the grid is on.
    page: String,
    written: Vec<Written>,
    /// Its plugin still asks which other dates it's for.
    waits: bool,
}

/// A file you moved to the trash.
#[derive(Debug)]
pub(crate) struct Trashed {
    file: KeptFile,
    /// The page that showed once it left.
    page: String,
    /// You did it in the file tree, so its row becomes current again.
    in_tree: bool,
    /// Its number among what you did, once you undid it.
    number: u64,
}

/// A file coming back from the trash on its own thread.
pub(crate) struct Restoring {
    answers: mpsc::Receiver<(Trashed, local_core::Result<()>)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Restoring {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take()
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}

/// The label of the item `id` in the tree of `node`.
fn label<'a>(node: &'a ViewNode, id: &str) -> Option<&'a str> {
    match &node.kind {
        ViewKind::Item { label, .. } if node.id == id => Some(label),
        _ => node.children.iter().find_map(|child| label(child, id)),
    }
}

/// What a notice says of the dates of a repeating event that `written`
/// changed, or `deleted`, with the name its file has now.
fn said_of_dates(written: &[Written], deleted: bool) -> Option<String> {
    let (did, title) = written.iter().find_map(|written| {
        let before = written.before.as_ref()?;
        let title = local_core::title_from_path(&written.after.relative_path);
        let named = before.relative_path != written.after.relative_path;
        let did =
            dates_between(before, &written.after).or(named.then_some(DatesWritten::Changed))?;
        Some((did, title))
    })?;
    Some(if deleted || did == DatesWritten::Deleted {
        format!("Deleted \u{201c}{title}\u{201d}")
    } else {
        format!("Changed \u{201c}{title}\u{201d}")
    })
}

impl App {
    /// Remember the box `event` checks at `place`, by the name it shows
    /// now, until its plugin answers.
    pub(super) fn note_tick(&mut self, place: &PluginPlace, event: &Event) {
        let Event::Checked(Check { item, checked, .. }) = event else {
            return;
        };
        // Clearing the box takes back the check itself.
        if !checked {
            self.forget_tick(place, item);
            return;
        }
        let frame = self.plugin_frame();
        let view = match place {
            PluginPlace::Page(page) => frame.page(page),
            PluginPlace::Inbox { plugin, section } => frame.inbox_section(plugin, section),
            _ => return,
        };
        let Some(title) = view
            .and_then(|view| view.as_ref().ok())
            .and_then(|view| label(view.root(), item))
        else {
            return;
        };
        self.checking.push(Ticked {
            place: place.clone(),
            item: item.clone(),
            title: title.to_owned(),
            written: Vec::new(),
        });
    }

    /// The plugin answered the check of `item` and wrote `written`: say so,
    /// and offer to undo it.
    pub(super) fn show_tick(&mut self, item: &str, written: Vec<Written>) {
        let Some(at) = self.checking.iter().position(|tick| tick.item == item) else {
            return;
        };
        let tick = Ticked {
            written,
            ..self.checking.remove(at)
        };
        // One that only made files changed nothing you see in the box.
        if tick.written.iter().all(|written| written.before.is_none()) {
            return;
        }
        let title = &tick.title;
        self.show_done(
            &format!("Checked off \u{201c}{title}\u{201d}"),
            String::new(),
            false,
        );
        self.offer_undo(Undoable::Checked(tick));
    }

    /// What you did on the rail page `page`, or in a properties panel,
    /// completed or skipped a date of a repeating task, as `written` says:
    /// say so, and offer to undo it.
    pub(super) fn show_repeated(&mut self, page: Option<String>, written: Vec<Written>) {
        let Some((handled, title)) = written.iter().find_map(|written| {
            let handled = handled_between(written.before.as_ref()?, &written.after)?;
            let title = local_core::title_from_path(&written.after.relative_path);
            Some((handled, title))
        }) else {
            return;
        };
        let next = handled.next.and_then(|due| self.short_day(&due));
        let said = match (next, handled.skipped) {
            (Some(date), false) => format!("Done. Next: {date}"),
            (Some(date), true) => format!("Skipped. Next: {date}"),
            (None, false) => format!("Checked off \u{201c}{title}\u{201d}"),
            (None, true) => format!("Skipped \u{201c}{title}\u{201d}"),
        };
        self.show_done(&said, String::new(), false);
        self.offer_undo(Undoable::Repeated(Repeated { page, written }));
    }

    /// The day of the due date `due` here, such as "Mon, Dec 28", with its
    /// year when that isn't this one.
    fn short_day(&self, due: &str) -> Option<String> {
        let day: Date = match due.len() {
            10 => due.parse().ok()?,
            _ => {
                let due: Timestamp = due.parse().ok()?;
                due.to_zoned(self.time_zone()).date()
            }
        };
        let lang = self.lang();
        let date = if day.year() == self.today().year() {
            lang.format_short_date(day.month(), day.day())
        } else {
            lang.format_short_date_year(day.year(), day.month(), day.day())
        };
        let weekday = usize::try_from(day.weekday().to_monday_zero_offset()).unwrap_or(0);
        let weekday = lang.short_weekday_name(weekday);
        Some(match lang {
            Lang::En => format!("{weekday}, {date}"),
            Lang::Fr | Lang::Es => format!("{weekday} {date}"),
        })
    }

    /// The plugin moved the calendar entry `moved` on the rail page `page`
    /// and wrote `written`: say so, and offer to undo it. One that wrote
    /// nothing may still ask what to do, so nothing says it's done.
    pub(super) fn show_moved(&mut self, page: String, moved: &EntryMove, written: Vec<Written>) {
        if written.is_empty() {
            return;
        }
        let title = &moved.title;
        let said = if moved.only_end() {
            format!("Changed \u{201c}{title}\u{201d}")
        } else {
            format!("Moved \u{201c}{title}\u{201d}")
        };
        self.show_done(&said, String::new(), false);
        self.offer_undo(Undoable::Moved(Moved {
            page,
            written,
            waits: false,
        }));
    }

    /// What you did on the rail page `page` changed or deleted dates of a
    /// repeating event, as `written` says, or `deleted` them with Delete: say
    /// so, and offer to undo it.
    pub(super) fn show_dates_changed(
        &mut self,
        page: String,
        written: Vec<Written>,
        deleted: bool,
    ) {
        let written = plugins::joined(&written);
        let Some(said) = said_of_dates(&written, deleted) else {
            return;
        };
        if !plugins::can_undo(&written) {
            // A new name for all of them renames the file, and ⌘Z must not
            // reach past that.
            self.end_undo();
            self.show_done(&said, String::new(), false);
            return;
        }
        self.show_done(&said, String::new(), false);
        self.offer_undo(Undoable::Moved(Moved {
            page,
            written,
            waits: false,
        }));
    }

    /// The same, while the plugin asks which other dates it's for: ⌘Z undoes
    /// it, and nothing says so yet.
    pub(super) fn hold_dates(&mut self, page: String, written: Vec<Written>) {
        self.keep_undo(Undoable::Moved(Moved {
            page,
            written,
            waits: true,
        }));
    }

    /// The question about the dates [`Self::hold_dates`] kept closed, and its
    /// answer wrote `written`: say what came of it all, unless `quiet`.
    pub(super) fn settle_dates(&mut self, page: String, written: Vec<Written>, quiet: bool) {
        let waits = |done: &Done| match &done.what {
            Undoable::Moved(moved) => moved.waits && moved.page == page,
            _ => false,
        };
        let Some(at) = self.undoable.done.iter().rposition(waits) else {
            // You undid it meanwhile.
            if !written.is_empty() {
                self.show_dates_changed(page, written, false);
            }
            return;
        };
        if !quiet {
            let done = self.undoable.done.remove(at);
            if let Undoable::Moved(moved) = done.what {
                let all = moved.written.into_iter().chain(written).collect();
                self.show_dates_changed(page, all, false);
            }
        } else if let Undoable::Moved(moved) = &mut self.undoable.done[at].what {
            moved.waits = false;
        }
    }

    /// `file` went to the trash, and the notice says so: offer to undo it.
    pub(super) fn offer_restore(&mut self, file: KeptFile, in_tree: bool) {
        let page = self.current_page().to_owned();
        self.offer_undo(Undoable::Trashed(Trashed {
            file,
            page,
            in_tree,
            number: 0,
        }));
    }

    /// Offer to undo `what` in the notice that shows.
    fn offer_undo(&mut self, what: Undoable) {
        let number = self.keep_undo(what);
        self.undoable.in_notice = Some(number);
    }

    /// Have ⌘Z undo `what`, and give its number.
    fn keep_undo(&mut self, what: Undoable) -> u64 {
        let list = &mut self.undoable;
        if list.done.len() == MOST_KEPT {
            list.done.remove(0);
        }
        let number = list.next;
        list.next += 1;
        list.done.push(Done {
            number,
            what,
            failed: false,
        });
        number
    }

    /// Offer to undo `trashed` again, in the notice that says it failed.
    fn offer_restore_again(&mut self, trashed: Trashed) {
        let (list, number) = (&mut self.undoable, trashed.number);
        // Something since can't be undone.
        if number < list.from {
            return;
        }
        let at = list.done.partition_point(|done| done.number < number);
        let what = Undoable::Trashed(trashed);
        list.done.insert(
            at,
            Done {
                number,
                what,
                failed: true,
            },
        );
        list.in_notice = Some(number);
    }

    /// The notice that shows goes. An action it says couldn't be undone goes
    /// with it.
    pub(super) fn leave_undo_notice(&mut self) {
        if let Some(number) = self.undoable.in_notice.take() {
            let list = &mut self.undoable.done;
            list.retain(|done| done.number != number || !done.failed);
        }
    }

    /// Forget the check of `item` at `place`, and the notice that offers
    /// to undo it.
    fn forget_tick(&mut self, place: &PluginPlace, item: &str) {
        let object = object_named(item);
        let page = match place {
            PluginPlace::Page(page) => Some(page.as_str()),
            PluginPlace::Inbox { .. } => Some(crate::FILES_PAGE),
            _ => None,
        };
        let of_item = |done: &Done| match &done.what {
            Undoable::Checked(tick) => tick.place == *place && tick.item == item,
            Undoable::Repeated(repeated) => repeated.cleared_by(page, object),
            Undoable::Moved(_) | Undoable::Trashed(_) => false,
        };
        let list = &mut self.undoable;
        let shown = list.in_notice;
        let shows = list
            .done
            .iter()
            .any(|done| Some(done.number) == shown && of_item(done));
        list.done.retain(|done| !of_item(done));
        if shows {
            self.dismiss_notice();
        }
    }

    /// Forget everything you did, as when another workspace opens.
    pub(super) fn forget_undoable(&mut self) {
        self.restoring.clear();
        self.checking.clear();
        self.end_undo();
    }

    /// You did something that can't be undone, so nothing before it can be
    /// either. The notice that offers to undo something goes.
    pub(super) fn end_undo(&mut self) {
        self.undoable.from = self.undoable.next;
        self.undoable.done.clear();
        if self.undoable.in_notice.is_some() {
            self.dismiss_notice();
        }
    }

    /// Whether the notice that shows offers Undo, which
    /// [`Self::undo_notice`] does.
    pub fn notice_undoes(&self) -> bool {
        self.undoable.in_notice.is_some()
    }

    /// Whether ⌘Z, or Ctrl+Z, undoes the last thing you did: the page
    /// where you did it shows, with nothing over it.
    pub fn can_undo(&self) -> bool {
        let shows = self.active_tab().and_then(|tab| tab.page_id());
        self.layers().is_empty()
            && self
                .undoable
                .done
                .last()
                .is_some_and(|done| match &done.what {
                    Undoable::Checked(tick) => match &tick.place {
                        PluginPlace::Page(page) => shows == Some(page),
                        PluginPlace::Inbox { .. } => shows == Some(crate::FILES_PAGE),
                        _ => false,
                    },
                    Undoable::Repeated(Repeated { page, written }) => match page {
                        Some(page) => shows == Some(page),
                        None => self
                            .active_tab()
                            .and_then(|tab| tab.file())
                            .is_some_and(|file| {
                                written.iter().any(|written| {
                                    written.after.relative_path == file.relative_path
                                })
                            }),
                    },
                    Undoable::Moved(moved) => shows == Some(moved.page.as_str()),
                    Undoable::Trashed(trashed) => self.current_page() == trashed.page,
                })
    }

    /// Undo the last thing you did: the last box you checked, calendar entry
    /// you moved or file you moved to the trash. Its notice goes. What
    /// changed since, here or in another app, stays, and a notice says so.
    pub fn undo(&mut self) {
        if let Some(last) = self.undoable.done.last() {
            self.undo_number(last.number);
        }
    }

    /// Undo what the notice that shows speaks of, as [`Self::undo`] does.
    pub fn undo_notice(&mut self) {
        if let Some(number) = self.undoable.in_notice {
            self.undo_number(number);
        }
    }

    fn undo_number(&mut self, number: u64) {
        let list = &mut self.undoable;
        let Some(at) = list.done.iter().position(|done| done.number == number) else {
            return;
        };
        let done = list.done.remove(at);
        if list.in_notice == Some(number) {
            self.dismiss_notice();
        }
        match done.what {
            Undoable::Checked(tick) => self.put_back(&tick.written),
            Undoable::Repeated(repeated) => self.put_back(&repeated.written),
            Undoable::Moved(moved) => self.put_back(&moved.written),
            Undoable::Trashed(trashed) => self.restore(Trashed { number, ..trashed }),
        }
    }

    /// Put `trashed` back where it was, unless something took its place. The
    /// file may be large, so another thread does it.
    fn restore(&mut self, trashed: Trashed) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        let engine = workspace.shared_engine();
        let work = self.writes.begin_work(trashed.file.relative_path());
        let session = self.session.clone();
        let (answer, answers) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("restore-file".into())
            .spawn(move || {
                // Drop `engine` before `work` and `session` so the index
                // handle closes before anything waiting on them wakes.
                let session = session;
                let engine = engine;
                let restored = engine.restore_file(&trashed.file);
                drop(engine);
                drop(work);
                let _ = answer.send((trashed, restored));
                session.wake_all();
            });
        match spawned {
            Ok(thread) => self.restoring.push(Restoring {
                answers,
                thread: Some(thread),
            }),
            Err(error) => {
                tracing::warn!(%error, "a file couldn't start back from the trash");
                let error = AppError::new("not_undone", "");
                self.show_notice("Couldn't undo it", error, None);
            }
        }
    }

    /// Show the file that came back from the trash, or why it didn't, once
    /// the other thread is done. You can try again then, unless the file is
    /// back already.
    pub(super) fn poll_restoring(&mut self) -> bool {
        let mut answered = Vec::new();
        self.restoring
            .retain(|restoring| match restoring.answers.try_recv() {
                Ok(answer) => {
                    answered.push(answer);
                    false
                }
                Err(error) => error == TryRecvError::Empty,
            });
        let any = !answered.is_empty();
        for (trashed, restored) in answered {
            self.show_restored(trashed, restored);
        }
        any
    }

    fn show_restored(&mut self, trashed: Trashed, restored: local_core::Result<()>) {
        let path = trashed.file.relative_path().to_owned();
        let Err(error) = restored else {
            self.show_change(&[TreeEdit::Added(&path, EntryKind::File)]);
            if trashed.in_tree {
                self.select(&path);
            }
            return;
        };
        tracing::warn!(code = %error.code, "a file didn't come back from the trash");
        let message = match error.code.as_str() {
            "path_exists" => "Another file has its name now.",
            "object_exists" => "It's already back in the workspace.",
            _ if trashed.file.is_on_disk() => "The file is still in the trash.",
            _ => "",
        };
        let again = error.code != "object_exists";
        let error = AppError::new("not_undone", message);
        self.show_notice("Couldn't undo it", error, None);
        if again {
            self.offer_restore_again(trashed);
        }
    }

    /// Put back what a plugin wrote for something you did.
    fn put_back(&mut self, written: &[Written]) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        // What you still type in a file that would leave counts as a change
        // to it.
        for written in written.iter().filter(|written| written.before.is_none()) {
            let path = &written.after.relative_path;
            if !self.save_before(path, "moving it to the trash") {
                return;
            }
        }
        let schemas = self.session.plugins().type_owners().0.schemas();
        let undone = plugins::undo(written, workspace.engine(), &schemas);
        for path in undone.iter().flatten() {
            self.writes.forget(path);
            self.close_inside(path);
        }
        self.check_notes_on_disk();
        self.show_own_change(&[]);
        let error = match undone {
            Ok(_) => return,
            Err(NotUndone::Changed) => AppError::new(
                "revision_conflict",
                "It changed since, so Noura left it as it is.",
            ),
            Err(NotUndone::Failed(code)) => {
                tracing::warn!(%code, "what a plugin wrote wasn't undone");
                AppError::new("not_undone", "Noura couldn't save the change. Try again.")
            }
        };
        self.show_notice("Couldn't undo it", error, None);
    }
}
