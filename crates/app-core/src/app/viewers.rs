//! The file viewers' view state: what each PDF and image tab shows, and
//! what you do in a PDF tab. The work runs on the viewers' own threads;
//! [`App::poll`] takes in what they found.

use std::sync::Arc;

use super::{App, Change};
use crate::{
    AppError, ImageView, OpenAs, PdfView, Platform, TabId, files::shown_name, pdf::PdfSession,
    viewers::could_run_code,
};

impl App {
    /// What the PDF tab `tab` shows, when it shows a PDF.
    pub fn pdf(&self, tab: TabId) -> Option<&PdfView> {
        self.viewers.pdfs.get(&tab).map(PdfSession::view)
    }

    /// What the image tab `tab` shows, when it shows an image.
    pub fn image(&self, tab: TabId) -> Option<&ImageView> {
        self.viewers.images.get(&tab).map(|session| session.view())
    }

    /// Change the image view of `tab` with `change`, and announce it when
    /// `change` says it changed what the tab shows.
    fn change_image(&mut self, tab: TabId, change: impl FnOnce(&mut ImageView) -> bool) {
        if let Some(session) = self.viewers.images.get_mut(&tab)
            && change(session.view_mut())
        {
            self.listeners.emit(Change::Viewer);
        }
    }

    /// The image in `tab` measures `size` of the screen's points at its
    /// own size, and the tab shows it in a view `area` of the client's
    /// points large, at the interface zoom `interface_zoom`, which leaves
    /// the image's size on the screen alone. Its client says so each
    /// frame, before it draws.
    pub fn size_image(&mut self, tab: TabId, size: [f32; 2], area: [f32; 2], interface_zoom: f32) {
        if let Some(session) = self.viewers.images.get_mut(&tab) {
            session.view_mut().measure(size, area, interface_zoom);
        }
    }

    /// The image tab `tab` shows the point `offset` of its content at the
    /// top left of its view, having made the scroll `seq`, or 0 before any.
    /// Its client says so each frame, once it scrolled.
    pub fn image_scrolled(&mut self, tab: TabId, offset: [f32; 2], seq: u64) {
        if let Some(session) = self.viewers.images.get_mut(&tab) {
            session.view_mut().scrolled(offset, seq);
        }
    }

    /// Draw the image in `tab` one zoom step larger.
    pub fn image_zoom_in(&mut self, tab: TabId) {
        self.change_image(tab, |view| view.zoom_step(true));
    }

    /// Draw the image in `tab` one zoom step smaller.
    pub fn image_zoom_out(&mut self, tab: TabId) {
        self.change_image(tab, |view| view.zoom_step(false));
    }

    /// Draw the image in `tab` at its own size.
    pub fn image_actual_size(&mut self, tab: TabId) {
        self.change_image(tab, ImageView::actual_size);
    }

    /// Magnify the image in `tab` by `factor`, as a pinch does, keeping
    /// the point at `anchor` in the view, from its top left, where it is.
    pub fn image_zoom_by(&mut self, tab: TabId, factor: f32, anchor: [f32; 2]) {
        self.change_image(tab, |view| view.zoom_by(factor, anchor));
    }

    /// Change the PDF session of `tab` with `change`, and announce it when
    /// `change` says it changed what the tab shows.
    fn change_pdf(&mut self, tab: TabId, change: impl FnOnce(&mut PdfSession) -> bool) {
        if let Some(session) = self.viewers.pdfs.get_mut(&tab)
            && change(session)
        {
            self.listeners.emit(Change::Viewer);
        }
    }

    /// Scroll the PDF in `tab` to the top of the page `page`, from 1, or
    /// of the nearest page it has, as a thumbnail does.
    pub fn pdf_go_to(&mut self, tab: TabId, page: usize) {
        self.change_pdf(tab, |session| session.go_to(page));
    }

    /// Draw the PDF in `tab` one zoom step larger.
    pub fn pdf_zoom_in(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| session.zoom(true));
    }

    /// Draw the PDF in `tab` one zoom step smaller.
    pub fn pdf_zoom_out(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| session.zoom(false));
    }

    /// Draw the PDF in `tab` as wide as the tab.
    pub fn pdf_fit_width(&mut self, tab: TabId) {
        self.change_pdf(tab, PdfSession::fit_width);
    }

    /// Draw the PDF in `tab` at its own size.
    pub fn pdf_actual_size(&mut self, tab: TabId) {
        self.change_pdf(tab, PdfSession::actual_size);
    }

    /// A pinch over the PDF in `tab`: draw it `factor` times as large,
    /// keeping the place `at` points right of and below the view's
    /// top-left corner under the pointer.
    pub fn pdf_zoom_by(&mut self, tab: TabId, factor: f32, at: [f32; 2]) {
        self.change_pdf(tab, |session| session.zoom_by(factor, at));
    }

    /// The PDF tab `tab` draws its pages at most `width` points wide, on a
    /// screen with `pixels_per_point`, at the interface zoom
    /// `interface_zoom`, which leaves the pages' size on the screen alone.
    /// Its client says so each frame, before it lays the pages out.
    pub fn size_pdf(&mut self, tab: TabId, width: f32, pixels_per_point: f32, interface_zoom: f32) {
        if let Some(session) = self.viewers.pdfs.get_mut(&tab) {
            session.size(width, pixels_per_point, interface_zoom);
        }
    }

    /// The PDF tab `tab` shows `area` of its pages. Its client says so
    /// each frame, once it scrolled. The page that shows follows the
    /// scroll, the tiles that show and those near them draw on the PDF's
    /// thread, and the tiles far from them go.
    /// When the page at the top or the zoom changed, the window's view
    /// state saves where the tab is, so it opens there at the next
    /// launch; a scroll within a page saves with the next change, or when
    /// Noura quits.
    pub fn show_pdf_area(&mut self, tab: TabId, area: crate::PdfArea) {
        let Some(session) = self.viewers.pdfs.get_mut(&tab) else {
            return;
        };
        session.show_area(area);
        match session.take_place_change() {
            Some(true) => self.save_view(),
            Some(false) => self.keep_view(false),
            None => {}
        }
    }

    /// Show or hide the thumbnails of the PDF in `tab`.
    pub fn pdf_toggle_thumbnails(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| {
            session.toggle_thumbnails();
            true
        });
    }

    /// Show or hide the outline of the PDF in `tab`, in place of its
    /// thumbnails.
    pub fn pdf_toggle_outline(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| {
            session.toggle_outline();
            true
        });
    }

    /// Show or hide the entries under the entry `index` of the outline of
    /// the PDF in `tab`.
    pub fn pdf_toggle_outline_item(&mut self, tab: TabId, index: usize) {
        self.change_pdf(tab, |session| session.toggle_outline_item(index));
    }

    /// Go where the entry `index` of the outline of the PDF in `tab` leads,
    /// as a click on it does.
    pub fn pdf_follow_outline(&mut self, tab: TabId, index: usize) {
        let Some((changed, address)) = self
            .viewers
            .pdfs
            .get_mut(&tab)
            .map(|session| session.follow_outline(index))
        else {
            return;
        };
        self.after_link(changed, address);
    }

    /// Draw the thumbnail of the page `page` of the PDF in `tab`, for a
    /// screen with `pixels_per_point`, as the thumbnails panel shows it.
    pub fn want_pdf_thumbnail(&mut self, tab: TabId, page: usize, pixels_per_point: f32) {
        if let Some(session) = self.viewers.pdfs.get_mut(&tab) {
            session.want_thumbnail(page, pixels_per_point);
        }
    }

    /// Try `password` on the locked PDF in `tab`. Noura writes it nowhere
    /// and wipes its copy once the PDF opens with it or refuses it.
    pub fn pdf_unlock(&mut self, tab: TabId, password: String) {
        self.change_pdf(tab, |session| {
            session.unlock(password);
            true
        });
    }

    /// Search the text of the PDF in `tab` for `query`. The first match
    /// shows once the search ends. An empty query ends the search.
    pub fn search_pdf(&mut self, tab: TabId, query: &str) {
        self.change_pdf(tab, |session| {
            session.search(query);
            true
        });
    }

    pub fn pdf_next_match(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| session.step_match(true));
    }

    pub fn pdf_previous_match(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| session.step_match(false));
    }

    /// A press on the pages of the PDF in `tab` at `at`, in points from
    /// the top-left corner of the pages as [`PdfView::page_rect`] lays
    /// them out, at `now`. It starts selecting text from the character
    /// nearest it, or with `extend`, as Shift does, moves the end of the
    /// selection there. A second press in a row at the same place selects
    /// the word, and a third the line. A press without a drag leaves
    /// nothing selected.
    pub fn pdf_press(&mut self, tab: TabId, at: [f32; 2], extend: bool, now: std::time::Instant) {
        self.change_pdf(tab, |session| session.press(at, extend, now));
    }

    /// A drag on the pages of the PDF in `tab` from the last press to
    /// `at`, in the same points as [`Self::pdf_press`]: the selection runs
    /// from where you pressed to there, across lines and pages.
    pub fn pdf_drag(&mut self, tab: TabId, at: [f32; 2]) {
        self.change_pdf(tab, |session| session.drag(at));
    }

    /// The last press on the pages of the PDF in `tab` ended without a
    /// drag: follow the link it landed on, if any. A link to a place in
    /// the PDF scrolls there, and a link to a web page opens it in the
    /// browser.
    pub fn pdf_click(&mut self, tab: TabId) {
        let Some((changed, address)) = self.viewers.pdfs.get_mut(&tab).map(PdfSession::click)
        else {
            return;
        };
        self.after_link(changed, address);
    }

    /// Follow the link `index` of the page `page` of the PDF in `tab`, in
    /// the order [`PdfView::links`] lists them, as a screen reader asks.
    pub fn pdf_follow_link(&mut self, tab: TabId, page: usize, index: usize) {
        let Some((changed, address)) = self
            .viewers
            .pdfs
            .get_mut(&tab)
            .map(|session| session.follow_link(page, index))
        else {
            return;
        };
        self.after_link(changed, address);
    }

    fn after_link(&mut self, changed: bool, address: Option<String>) {
        if changed {
            self.listeners.emit(Change::Viewer);
        }
        if let Some(address) = address {
            self.open_link(&address);
        }
    }

    /// Go to the first or last page of the PDF in `tab`, or one page back
    /// or on from the page at the top of the view.
    pub fn pdf_step(&mut self, tab: TabId, step: crate::PdfPageStep) {
        self.change_pdf(tab, |session| session.step(step));
    }

    /// Select the text of every page of the PDF in `tab`.
    pub fn pdf_select_all(&mut self, tab: TabId) {
        self.change_pdf(tab, PdfSession::select_all);
    }

    /// Select nothing in the PDF in `tab`, as Escape does.
    pub fn pdf_clear_selection(&mut self, tab: TabId) {
        self.change_pdf(tab, PdfSession::clear_selection);
    }

    /// Copy the text selected in the PDF in `tab` to the clipboard. With
    /// nothing selected, the clipboard stays as it is. When the text of a
    /// page the selection runs across is still being read, the copy
    /// happens once it is.
    pub fn copy_pdf_selection(&mut self, tab: TabId) {
        let text = self.viewers.pdfs.get_mut(&tab).and_then(PdfSession::copy);
        if let Some(text) = text {
            self.system.copy_text(&text);
        }
    }

    /// Put the image the tab `tab` shows on the clipboard, as its client
    /// decoded it to `image`. A tab that shows no image copies nothing.
    pub fn copy_image(&mut self, tab: TabId, image: &crate::ClipboardImage) {
        if self.image(tab).is_some() {
            self.system.copy_image(image);
        }
    }

    /// Read the PDF in `tab` again after it couldn't open, as its Try
    /// again does.
    pub fn retry_pdf(&mut self, tab: TabId) {
        self.change_pdf(tab, |session| {
            session.retry();
            true
        });
    }

    /// The tiles the PDF tab `tab` asked its thread for that it hasn't
    /// drawn yet.
    #[cfg(feature = "test-hooks")]
    pub fn pdf_tiles_asked_for_testing(&self, tab: TabId) -> Vec<crate::PdfTileKey> {
        self.viewers
            .pdfs
            .get(&tab)
            .map(PdfSession::asked_for_testing)
            .unwrap_or_default()
    }

    /// Hold every PDF thread before it draws a page, until the hold drops,
    /// so tests can watch the window keep drawing meanwhile.
    #[cfg(feature = "test-hooks")]
    pub fn hold_pdf_rendering_for_testing(&self) -> crate::pdf::PdfRenderHold {
        self.viewers.gate.set(true);
        crate::pdf::PdfRenderHold(self.viewers.gate.clone())
    }

    /// Hold the sharp tiles of every PDF before they draw, until the hold
    /// drops, while previews and thumbnails draw.
    #[cfg(feature = "test-hooks")]
    pub fn hold_pdf_tiles_for_testing(&self) -> crate::pdf::PdfTileHold {
        self.viewers.gate.set_tiles(true);
        crate::pdf::PdfTileHold(self.viewers.gate.clone())
    }

    /// Make every drawing of a PDF page fail, until the guard drops, so
    /// tests can see what a page that can't be drawn shows.
    #[cfg(feature = "test-hooks")]
    pub fn fail_pdf_drawing_for_testing(&self) -> crate::pdf::PdfDrawFailure {
        self.viewers.gate.fail(true);
        crate::pdf::PdfDrawFailure(self.viewers.gate.clone())
    }

    /// Open the PDF at `relative_path` as `how` says, scrolled to the page
    /// `page` names: page 1 for none, the last page for one past the end.
    pub fn open_pdf_page(&mut self, relative_path: &str, page: Option<u32>, how: OpenAs) {
        self.open_file(relative_path, how);
        let Some(tab) = self
            .tabs
            .active()
            .filter(|tab| {
                tab.file()
                    .is_some_and(|file| file.relative_path == relative_path)
            })
            .map(crate::Tab::id)
        else {
            return;
        };
        if let Some(session) = self.viewers.pdfs.get_mut(&tab) {
            session.go_to_link_page(page);
            self.listeners.emit(Change::Viewer);
        }
    }

    /// Hand the file at `relative_path`, which opens in no tab, to the
    /// system's default app.
    pub(super) fn open_with_system(&mut self, relative_path: &str) {
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        if let Err(error) = workspace.open_with_system(relative_path) {
            let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
            let title = format!(
                "Couldn't open \u{201c}{}\u{201d}",
                shown_name(name, crate::EntryKind::File)
            );
            self.show_notice(&title, error, None);
        }
    }

    /// Bring the viewers in line with the tabs: open one for each PDF or
    /// image tab, follow tabs whose file moved, and drop the viewers of
    /// closed tabs.
    pub(super) fn sync_viewers(&mut self) {
        let Some(workspace) = &self.workspace else {
            self.viewers.clear();
            return;
        };
        let files: Vec<(TabId, String)> = self
            .tabs
            .list()
            .iter()
            .chain(self.side_tabs.list().iter())
            .filter_map(|tab| Some((tab.id(), tab.file()?.relative_path.clone())))
            .collect();
        let listeners = self.listeners.clone();
        let wake: Arc<dyn Fn() + Send + Sync> =
            Arc::new(move || listeners.emit(Change::WorkFinished));
        self.viewers.sync(&files, &workspace.shared_engine(), &wake);
    }

    /// Take in what the viewers' threads found. Returns whether any view
    /// changed.
    pub(super) fn poll_viewers(&mut self) -> bool {
        let changed = self.viewers.poll();
        if changed {
            self.listeners.emit(Change::Viewer);
            // A copy that waited for the text of the selected pages.
            let copies: Vec<String> = self
                .viewers
                .pdfs
                .values_mut()
                .filter_map(PdfSession::take_copy)
                .collect();
            for text in copies {
                self.system.copy_text(&text);
            }
        }
        changed
    }

    /// The files changed: each viewer reads its file again if another app
    /// replaced it.
    pub(super) fn check_viewers_on_disk(&mut self) {
        self.viewers.check();
    }
}

impl crate::Workspace {
    /// Hand the file at `relative_path` to the app the system opens its
    /// type with. The file must be in the workspace, off links, and must
    /// not be an app, script, installer or shortcut, since its default
    /// app would run code someone else wrote.
    pub(crate) fn open_with_system(&self, relative_path: &str) -> Result<(), AppError> {
        let path = self
            .engine()
            .resolve_managed_path(relative_path, "file_open")
            .map_err(|error| AppError::from_change(error, relative_path))?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                if could_run_code(&path, &metadata) {
                    let file_manager = match self.system().platform() {
                        Platform::MacOs => "Finder",
                        Platform::Windows => "Explorer",
                        Platform::Linux => "your file manager",
                        Platform::Ios => "Files",
                        Platform::Android => "your file manager",
                    };
                    return Err(AppError::new(
                        "open_not_allowed",
                        format!(
                            "Noura doesn't open apps or scripts. Show the file in \
                             {file_manager} and open it there."
                        ),
                    ));
                }
            }
            _ => {
                return Err(AppError::new(
                    "file_missing",
                    format!("{relative_path} isn't in the workspace anymore."),
                ));
            }
        }
        self.system().open_file(&path).map_err(|error| {
            tracing::warn!(%error, "the default app didn't open");
            AppError::new("open_failed", "No app on this computer opens this file.")
        })
    }
}
