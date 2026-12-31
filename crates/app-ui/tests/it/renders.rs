//! Draws the main screens to PNG files, in light and dark, through wgpu
//! and the note editor's own text renderer, to look at the interface
//! without running the app: the folder chooser, a note open beside the
//! sidebar, a row's menu, the command palette, Settings and the Tasks
//! page, and the Calendar page's month, week and day at two window sizes.
//! `website_screens` and `website_parts` draw the screenshots and the
//! pieces of the interface `scripts/website-screens.sh` turns into the
//! website's images.
//!
//! It needs a GPU or a software Vulkan driver, so it runs only when asked:
//!
//! ```text
//! NOURA_RENDERS=/tmp/renders cargo test -p app-ui --test it renders:: -- --ignored
//! ```
//!
//! The files land in `NOURA_RENDERS`, or in `noura-renders` in the
//! system's temporary folder. `NOURA_RENDER_SCALE=1` draws them at one
//! pixel per point, as on a display that isn't high-density.

use crate::support;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use app_ui::{WindowControl, WindowControls};
use egui::{Key, Modifiers, Theme, accesskit::Role};
use egui_kittest::kittest::{NodeT as _, Queryable};
use support::{
    idle, press_with,
    scenes::{self, Answers, Draw, Scene, Stage, Ui, WINDOW_SIZE as SIZE, open_rail_page, scale},
    settle, step_until, wait_until,
};

/// The scene `name` in a window that draws through wgpu in `theme`, or
/// `None` when a plugin it needs isn't built.
fn render(name: &str, theme: Theme) -> Option<Scene> {
    scenes::draw(name, Draw::Window { theme, gpu: true })
}

/// Where the renders land.
fn out_dir() -> PathBuf {
    let dir = std::env::var_os("NOURA_RENDERS")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("noura-renders"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(crate) fn save(harness: &mut Ui, screen: &str, theme: Theme) {
    let image = harness.render().expect("the window renders");
    write_png(&image, &format!("{screen}-{}", theme_name(theme)));
}

/// The name a render in `theme` ends with.
pub(crate) fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

/// Write `image` to `name.png` among the renders.
pub(crate) fn write_png(image: &image::RgbaImage, name: &str) {
    let path = out_dir().join(format!("{name}.png"));
    image.save(&path).unwrap();
    eprintln!("rendered {}", path.display());
}

/// Save the window's title bar row, and the sidebar's first rows under
/// it, as `name`.
fn save_title_row(harness: &mut Ui, name: &str, theme: Theme) {
    let theme = theme_name(theme);
    let image = harness.render().expect("the window renders");
    let height = (96.0 * scale()) as u32;
    let row = image::imageops::crop_imm(&image, 0, 0, image.width(), height).to_image();
    write_png(&row, &format!("{name}-{theme}"));
}

#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_main_screens_render_in_light_and_dark() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut welcome = render("welcome", theme).unwrap();
        save(&mut welcome.harness, "1-welcome", theme);
    }

    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene { mut harness, .. }) = render("studio-plugins", theme) else {
            return;
        };

        for folder in ["Design", "Journal"] {
            harness
                .get_by_role_and_label(Role::TreeItem, folder)
                .click();
            settle(&mut harness);
        }
        harness
            .get_by_role_and_label(Role::TreeItem, "Website relaunch")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::MultilineTextInput, "Note text")
                .is_some()
        });
        save(&mut harness, "2-note", theme);

        // A note with no heading shows its name above its text.
        harness
            .get_by_role_and_label(Role::TreeItem, "Ideas")
            .click();
        settle(&mut harness);
        save(&mut harness, "2b-note-without-heading", theme);
        harness
            .get_by_role_and_label(Role::TreeItem, "Website relaunch")
            .click();
        settle(&mut harness);

        harness
            .get_by_role_and_label(Role::TreeItem, "Type specimens")
            .click_secondary();
        settle(&mut harness);
        save(&mut harness, "3-menu", theme);
        press_with(&mut harness, Modifiers::NONE, Key::Escape);
        harness
            .ctx
            .all_styles_mut(|style| style.visuals.text_cursor.blink = true);

        press_with(&mut harness, Modifiers::COMMAND, Key::K);
        save(&mut harness, "4-palette", theme);
        press_with(&mut harness, Modifiers::NONE, Key::Escape);

        harness
            .get_by_role_and_label(Role::Button, "Settings")
            .click();
        settle(&mut harness);
        save(&mut harness, "5-settings", theme);
        press_with(&mut harness, Modifiers::NONE, Key::Escape);

        open_rail_page(&mut harness, "Tasks", Role::ListBox, "Views");
        save(&mut harness, "6-tasks", theme);
    }
}

/// The main screens in French and Spanish, whose text runs longer than
/// English, to check that it still fits.
#[test]
#[ignore = "draws PNG files through wgpu; see the module docs"]
fn the_main_screens_render_in_french_and_spanish() {
    use app_core::{LanguageChoice, settings_section};

    for (language, code) in [(LanguageChoice::Fr, "fr"), (LanguageChoice::Es, "es")] {
        let Some(Scene { mut harness, .. }) = render("website-note", Theme::Light) else {
            return;
        };
        // Each screen opens by its English names, then changes language.
        let draw = |harness: &mut Ui, name: &str| {
            harness.state_mut().app_mut().set_language(language);
            settle(harness);
            leave(harness);
            save(harness, &format!("language-{code}-{name}"), Theme::Light);
            harness
                .state_mut()
                .app_mut()
                .set_language(LanguageChoice::En);
            settle(harness);
        };
        draw(&mut harness, "note");
        for (page, role, ready) in [
            ("Tasks", Role::ListBox, "Views"),
            ("Projects", Role::Heading, "Spring launch"),
            ("Calendar", Role::Grid, "Calendar"),
            ("Chat", Role::Form, MESSAGE),
        ] {
            open_rail_page(&mut harness, page, role, ready);
            if page == "Tasks" {
                harness
                    .get_by_role_and_label(Role::ListBox, "Views")
                    .get_by_role_and_label(Role::ListBoxOption, "All")
                    .click();
                settle(&mut harness);
                harness
                    .get_by_role_and_label(Role::ListBoxOption, "Prototype the product grid")
                    .click();
                settle(&mut harness);
            }
            draw(&mut harness, &page.to_lowercase());
        }
        support::kit::open_page(&mut harness, "Orbs");
        draw(&mut harness, "orbs");
        press_with(&mut harness, Modifiers::COMMAND, Key::K);
        draw(&mut harness, "palette");
        press_with(&mut harness, Modifiers::NONE, Key::Escape);
        for (section, name) in [
            (settings_section::GENERAL, "general"),
            (settings_section::INTERFACE, "interface"),
            (settings_section::EDITOR, "editor"),
            (settings_section::SHORTCUTS, "shortcuts"),
            (settings_section::WORKSPACE, "workspace"),
            (settings_section::PLUGINS, "plugins"),
            (settings_section::SYNC, "sync"),
            (settings_section::SYNC_ACCOUNT, "account"),
            (settings_section::AI, "ai"),
            (settings_section::AI_TOOLS, "other-ai-apps"),
            (settings_section::ABOUT, "about"),
        ] {
            harness.state_mut().app_mut().open_settings_at(section);
            settle(&mut harness);
            draw(&mut harness, &format!("settings-{name}"));
        }
    }
}

/// Save the part of the window `rect` covers, in points, as `name`.
pub(crate) fn save_part(harness: &mut Ui, name: &str, rect: egui::Rect) {
    let image = harness.render().expect("the window renders");
    let scale = scale();
    let x = (rect.min.x * scale).max(0.0) as u32;
    let y = (rect.min.y * scale).max(0.0) as u32;
    let width = ((rect.width() * scale) as u32).min(image.width().saturating_sub(x));
    let height = ((rect.height() * scale) as u32).min(image.height().saturating_sub(y));
    let part = image::imageops::crop_imm(&image, x, y, width, height).to_image();
    write_png(&part, name);
}

/// Each PDF texture's name and size in pixels, as uploaded.
fn pdf_textures(harness: &Ui) -> Vec<(String, [usize; 2])> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    let mut found: Vec<(String, [usize; 2])> = textures
        .allocated()
        .filter(|(_, meta)| meta.name.starts_with("pdf"))
        .map(|(_, meta)| (meta.name.clone(), meta.size))
        .collect();
    found.sort();
    found
}

/// A page 612 by 14,000 points, as a web page saved as PDF, fit to the
/// tab's width at two pixels a point: the window, the top of the page at
/// one window pixel per screen pixel, and the size of each texture the
/// page drew against the size it shows at.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn a_tall_pdf_page_renders_at_the_screens_density() {
    let Scene { mut harness, .. } = render("pdf-tall", Theme::Light).unwrap();
    // The desktop app's GPU limit, past kittest's 2048.
    harness.input_mut().max_texture_side = Some(8192);

    harness
        .get_by_role_and_label(Role::TreeItem, "tall.pdf")
        .click();
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Image, "Page 1 of 2")
            .is_some()
    });
    idle(&mut harness);
    // Let every drawing the view asked for arrive.
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    idle(&mut harness);
    save(&mut harness, "7-pdf-tall", Theme::Light);
    let page = harness
        .get_by_role_and_label(Role::Image, "Page 1 of 2")
        .rect();
    let shown = page.intersect(harness.ctx.viewport_rect());
    let top = egui::Rect::from_min_size(shown.min, egui::vec2(shown.width().min(400.0), 160.0));
    save_part(&mut harness, "7-pdf-tall-top", top);
    eprintln!(
        "page shows at {:?}, {} by {} points, {} pixels a point",
        page.min,
        page.width(),
        page.height(),
        scale()
    );
    for (name, [width, height]) in pdf_textures(&harness) {
        eprintln!(
            "texture {name}: {width} by {height} pixels, {:.3} pixels a point across",
            width as f32 / page.width()
        );
    }

    // Find scrolls 12,800 points down the page to line 800 and marks
    // "needle" there.
    let field = harness.get_by_role_and_label(Role::TextInput, "Find in PDF");
    field.focus();
    field.type_text("needle");
    step_until(&mut harness, |harness| {
        harness.query_by_label("1 of 1").is_some()
    });
    idle(&mut harness);
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    idle(&mut harness);
    save(&mut harness, "7-pdf-tall-needle", Theme::Light);
    let pages = harness
        .get_by_role_and_label(Role::ScrollView, "Pages")
        .rect();
    let line = egui::Rect::from_min_size(
        pages.min + egui::vec2(0.0, pages.height() / 3.0 - 40.0),
        egui::vec2(pages.width().min(400.0), 120.0),
    );
    save_part(&mut harness, "7-pdf-tall-needle-line", line);
    for (name, [width, height]) in pdf_textures(&harness) {
        eprintln!(
            "after find: texture {name}: {width} by {height} pixels, {:.3} pixels a point across",
            width as f32 / page.width()
        );
    }
}

/// The rect around every match mark that shows, grown by `margin` points
/// on each side and kept inside the window.
fn around_marks(harness: &Ui, margin: egui::Vec2) -> egui::Rect {
    let marks = harness
        .query_all_by_role_and_label(Role::Mark, "Match")
        .map(|mark| mark.rect())
        .reduce(|all, mark| all.union(mark))
        .expect("a match shows");
    marks.expand2(margin).intersect(harness.ctx.viewport_rect())
}

/// A search for "apple" in text.pdf, in light and dark, with the third
/// page's two matches in view, the second line's first current: the
/// window and that line at the page's own size, then at twice it, at two
/// pixels a point. The marks should sit on the words in each.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn a_pdf_search_marks_its_matches_in_light_and_dark() {
    for theme in [Theme::Light, Theme::Dark] {
        let Scene { mut harness, .. } = render("pdf-text", theme).unwrap();
        harness
            .get_by_role_and_label(Role::TreeItem, "text.pdf")
            .click();
        step_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Image, "Page 1 of 3")
                .is_some()
        });
        idle(&mut harness);
        let tab = harness.state().app().active_tab().unwrap().id();
        let drawn = |harness: &mut Ui| {
            step_until(harness, |harness| {
                let pdf = harness.state().app().pdf(tab).unwrap();
                pdf.settles_in().is_none()
                    && pdf.tiles(3).any(|tile| tile.key.density() == pdf.density())
            });
            idle(harness);
            for _ in 0..10 {
                std::thread::sleep(Duration::from_millis(30));
                harness.step();
            }
            idle(harness);
        };
        harness.state_mut().app_mut().pdf_actual_size(tab);
        let field = harness.get_by_role_and_label(Role::TextInput, "Find in PDF");
        field.focus();
        field.type_text("apple");
        step_until(&mut harness, |harness| {
            harness.query_by_label("1 of 3").is_some()
        });
        idle(&mut harness);
        harness.key_press(Key::Enter);
        step_until(&mut harness, |harness| {
            harness.query_by_label("2 of 3").is_some()
        });
        idle(&mut harness);
        drawn(&mut harness);
        save(&mut harness, "10-pdf-marks-100", theme);
        let line = around_marks(&harness, egui::vec2(40.0, 24.0));
        save_part(
            &mut harness,
            &format!("10-pdf-marks-100-line-{}", theme_name(theme)),
            line,
        );

        // Five steps up from 100% make 200%. The view keeps its middle,
        // so the match moves away; going back to it brings it into view.
        for _ in 0..5 {
            harness.state_mut().app_mut().pdf_zoom_in(tab);
            harness.run_steps(2);
        }
        assert_eq!(
            harness.state().app().pdf(tab).unwrap().zoom(),
            app_core::PdfZoom::Scale(2.0)
        );
        let app = harness.state_mut().app_mut();
        app.pdf_previous_match(tab);
        app.pdf_next_match(tab);
        drawn(&mut harness);
        save(&mut harness, "10-pdf-marks-200", theme);
        let line = around_marks(&harness, egui::vec2(40.0, 24.0));
        save_part(
            &mut harness,
            &format!("10-pdf-marks-200-line-{}", theme_name(theme)),
            line,
        );
    }
}

/// A note that embeds the page 612 by 14,000 points, at two pixels a
/// point: the window, the top of the embed at one window pixel per screen
/// pixel, and the size of each texture the embed drew against the size it
/// shows at.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn a_tall_pdf_page_embedded_in_a_note_renders_at_the_screens_density() {
    let Scene { mut harness, .. } = render("pdf-tall", Theme::Light).unwrap();
    // The desktop app's GPU limit, past kittest's 2048.
    harness.input_mut().max_texture_side = Some(8192);

    harness
        .get_by_role_and_label(Role::TreeItem, "Saved page")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Open tall.pdf in a tab")
            .is_some()
    });
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    settle(&mut harness);
    save(&mut harness, "8-pdf-embed-tall", Theme::Light);
    let embed = harness
        .get_by_role_and_label(Role::Image, "tall.pdf")
        .rect();
    let shown = embed.intersect(harness.ctx.viewport_rect());
    let top = egui::Rect::from_min_size(shown.min, egui::vec2(shown.width().min(400.0), 160.0));
    save_part(&mut harness, "8-pdf-embed-tall-top", top);
    eprintln!(
        "embed shows at {:?}, {} by {} points, {} pixels a point",
        embed.min,
        embed.width(),
        embed.height(),
        scale()
    );
    for (name, [width, height]) in pdf_textures(&harness) {
        eprintln!(
            "texture {name}: {width} by {height} pixels, {:.3} pixels a point across",
            width as f32 / embed.width()
        );
    }

    // Scroll the note thousands of points down the page.
    let view = harness.ctx.viewport_rect();
    harness.hover_at(egui::pos2(view.center().x, view.center().y + 100.0));
    for _ in 0..12 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -500.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        harness.step();
    }
    settle(&mut harness);
    save(&mut harness, "8-pdf-embed-tall-far", Theme::Light);
    let embed = harness
        .get_by_role_and_label(Role::Image, "tall.pdf")
        .rect();
    let shown = embed.intersect(harness.ctx.viewport_rect());
    let part = egui::Rect::from_min_size(shown.min, egui::vec2(shown.width().min(400.0), 160.0));
    save_part(&mut harness, "8-pdf-embed-tall-far-part", part);
    eprintln!(
        "far down: embed shows at {:?}, {} by {} points",
        embed.min,
        embed.width(),
        embed.height()
    );
    for (name, [width, height]) in pdf_textures(&harness) {
        eprintln!(
            "far down: texture {name}: {width} by {height} pixels, {:.3} pixels a point across",
            width as f32 / embed.width()
        );
    }
    let tab = harness.state().app().active_tab().unwrap().id();
    let links = harness.state().app().note_links(tab).unwrap();
    eprintln!(
        "far down: app-core keeps {} bytes of embed tiles",
        links.pdf_embed_tile_bytes_for_testing()
    );
}

/// The title bar row of a Linux window with each button layout GNOME
/// offers: its default, the owner's, every button, and buttons at the
/// start.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_title_bar_row_renders_with_each_button_layout() {
    use WindowControl::{Close, Maximize, Minimize};
    for (name, start, end) in [
        ("title-row-close", vec![], vec![Close]),
        ("title-row-minimize-close", vec![], vec![Minimize, Close]),
        (
            "title-row-minimize-maximize-close",
            vec![],
            vec![Minimize, Maximize, Close],
        ),
        (
            "title-row-start-close-minimize-maximize",
            vec![Close, Minimize, Maximize],
            vec![],
        ),
    ] {
        for theme in [Theme::Light, Theme::Dark] {
            let Scene { mut harness, .. } = render("studio", theme).unwrap();
            harness
                .state_mut()
                .set_window_controls(Some(WindowControls {
                    start: start.clone(),
                    end: end.clone(),
                }));
            harness
                .get_by_role_and_label(Role::TreeItem, "Ideas")
                .click();
            settle(&mut harness);
            save_title_row(&mut harness, name, theme);
        }
    }
}

/// The plugin pages' headers: Calendar's month in Month, Week and Day,
/// Tasks and Projects, each with its buttons, in light and dark.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_plugin_page_headers_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene { mut harness, .. }) = render("studio-plugins", theme) else {
            return;
        };
        for (page, ready, name) in [
            ("Calendar", "Today", "calendar-month"),
            ("Tasks", "Filters", "tasks"),
            ("Projects", "New project", "projects"),
        ] {
            open_rail_page(&mut harness, page, Role::Button, ready);
            save(&mut harness, name, theme);
            if page == "Calendar" {
                for mode in ["Week", "Day"] {
                    harness
                        .get_by_role_and_label(Role::RadioButton, mode)
                        .click();
                    settle(&mut harness);
                    save(
                        &mut harness,
                        &format!("calendar-{}", mode.to_lowercase()),
                        theme,
                    );
                }
                harness
                    .get_by_role_and_label(Role::RadioButton, "Month")
                    .click();
                settle(&mut harness);
            }
        }
    }
}

/// The Calendar page in month, week and day, in a 1200 by 780 window and
/// a tall 1000 by 1000 one, in light and dark, named
/// `calendar-<mode>-<width>x<height>`.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_calendar_renders_each_mode_at_two_sizes() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene { mut harness, .. }) = render("studio-calendar", theme) else {
            return;
        };
        open_rail_page(&mut harness, "Calendar", Role::Grid, "Calendar");
        for mode in ["Month", "Week", "Day"] {
            harness
                .get_by_role_and_label(Role::RadioButton, mode)
                .click();
            settle(&mut harness);
            if mode == "Day" {
                // The day with the most events.
                harness
                    .get_by_role_and_label(Role::Button, "Next day")
                    .click();
                settle(&mut harness);
            }
            for size in [SIZE, [1000.0, 1000.0]] {
                harness.set_size(egui::vec2(size[0], size[1]));
                settle(&mut harness);
                let name = format!(
                    "calendar-{}-{}x{}",
                    mode.to_lowercase(),
                    size[0] as u32,
                    size[1] as u32
                );
                save(&mut harness, &name, theme);
            }
            harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
            settle(&mut harness);
        }
    }
}

/// The Files tab with a folder's files, an empty folder and every tab
/// closed, then the tab bar with one tab, a preview beside kept tabs and
/// a full row, in light and dark. Every step is a click, as a person
/// would take it.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_files_tab_and_the_tab_bar_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Scene {
            mut harness,
            folder,
            ..
        } = render("studio", theme).unwrap();
        std::fs::create_dir_all(folder.join("Archive")).unwrap();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::TreeItem, "Archive")
                .is_some()
        });

        let rail = |harness: &mut Ui, page: &str, modifiers: Modifiers| {
            harness
                .get_by_role_and_label(Role::Navigation, "Pages")
                .get_by_role_and_label(Role::Link, page)
                .click_modifiers(modifiers);
            settle(harness);
        };
        rail(&mut harness, "Files", Modifiers::NONE);
        save(&mut harness, "files-tab", theme);
        if let Some(list) = harness.query_by_role_and_label(Role::ListBox, "Files") {
            list.get_by_role_and_label(Role::ListBoxOption, "Archive")
                .click();
            settle(&mut harness);
            save(&mut harness, "files-tab-empty-folder", theme);
            harness
                .get_by_role_and_label(Role::Navigation, "Path")
                .get_by_role_and_label(Role::Button, "Studio")
                .click();
            settle(&mut harness);
        }
        close_tabs(&mut harness);
        save(&mut harness, "all-tabs-closed", theme);

        let tree = |harness: &mut Ui, name: &str, modifiers: Modifiers| {
            harness
                .get_by_role_and_label(Role::TreeItem, name)
                .click_modifiers(modifiers);
            settle(harness);
        };
        for folder in ["Design", "Journal"] {
            tree(&mut harness, folder, Modifiers::NONE);
        }
        tree(&mut harness, "Website relaunch", Modifiers::COMMAND);
        save(&mut harness, "tabs-one", theme);
        tree(&mut harness, "Type specimens", Modifiers::COMMAND);
        tree(&mut harness, "Brand colors", Modifiers::NONE);
        save(&mut harness, "tabs-preview-and-kept", theme);
        for name in ["Ideas", "Meeting notes", "2026-11-20", "2026-11-21"] {
            tree(&mut harness, name, Modifiers::COMMAND);
        }
        // The tasks open last: with their folder open, the notes under it
        // scroll out of the sidebar.
        tree(&mut harness, "Tasks", Modifiers::NONE);
        for name in [
            "Book the photographer",
            "Draft the launch email",
            "Order sample prints",
            "Pick an analytics tool",
        ] {
            tree(&mut harness, name, Modifiers::COMMAND);
        }
        save(&mut harness, "tabs-full-row", theme);
    }
}

/// Close every tab with its close button.
fn close_tabs(harness: &mut Ui) {
    loop {
        let close = harness
            .query_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .find(|label| label.starts_with("Close "));
        let Some(close) = close else {
            break;
        };
        harness.get_by_role_and_label(Role::Button, &close).click();
        settle(harness);
    }
}

/// Calendar's sidebar with Files in plugin sidebars off, as at first, and
/// on, in light and dark.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_calendar_sidebar_renders_with_and_without_files() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene { mut harness, .. }) = render("studio-calendar", theme) else {
            return;
        };
        open_rail_page(&mut harness, "Calendar", Role::Grid, "Calendar");
        save(&mut harness, "calendar-sidebar", theme);
        // Turn Files in plugin sidebars on, where Settings has it.
        harness
            .get_by_role_and_label(Role::Button, "Settings")
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, "Interface")
            .click();
        settle(&mut harness);
        let switch = harness.query_by_role_and_label(Role::Switch, "Files in plugin sidebars");
        let Some(switch) = switch else {
            continue;
        };
        switch.click();
        settle(&mut harness);
        harness.key_press(egui::Key::Escape);
        settle(&mut harness);
        save(&mut harness, "calendar-sidebar-with-files", theme);
    }
}

/// A PDF tab at Actual size before and after the interface zooms to 125%
/// from a note, and partway through a pinch over its pages. Prints the
/// page's width on the screen, in pixels, for each.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn a_pdf_tab_keeps_its_page_size_across_interface_zooms_and_pinches() {
    let Scene { mut harness, .. } = render("pdf-text", Theme::Light).unwrap();
    let app = harness.state_mut().app_mut();
    app.open_file("Plan.md", app_core::OpenAs::Kept);
    let note = app.active_tab().unwrap().id();
    app.open_file("text.pdf", app_core::OpenAs::Kept);
    let tab = app.active_tab().unwrap().id();
    let page_pixels = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Image, "Page 1 of 3")
            .rect()
            .width()
            * harness.ctx.pixels_per_point()
    };
    let drawn = |harness: &mut Ui| {
        wait_until(harness, |harness| {
            let pdf = harness.state().app().pdf(tab).unwrap();
            harness
                .query_by_role_and_label(Role::Image, "Page 1 of 3")
                .is_some()
                && pdf.settles_in().is_none()
                && pdf.tiles(1).any(|tile| tile.key.density() == pdf.density())
        });
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(30));
            harness.step();
        }
    };
    drawn(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num0);
    drawn(&mut harness);
    save(&mut harness, "9-pdf-actual-size-100", Theme::Light);
    eprintln!("100% interface: page {} pixels wide", page_pixels(&harness));

    harness.state_mut().app_mut().activate_tab(note);
    harness.run_steps(2);
    for _ in 0..2 {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
        harness.run_steps(2);
    }
    harness.state_mut().app_mut().activate_tab(tab);
    drawn(&mut harness);
    save(&mut harness, "9-pdf-actual-size-125", Theme::Light);
    eprintln!(
        "{}% interface: page {} pixels wide",
        harness.ctx.zoom_factor() * 100.0,
        page_pixels(&harness)
    );

    // Pinch out over the page's first lines.
    let page = harness
        .get_by_role_and_label(Role::Image, "Page 1 of 3")
        .rect();
    harness.hover_at(page.min + egui::vec2(100.0, 60.0));
    harness.run_steps(2);
    for _ in 0..4 {
        harness.event(egui::Event::Zoom(1.1));
        harness.step();
    }
    harness.step();
    save(&mut harness, "9-pdf-pinching", Theme::Light);
    eprintln!("mid-pinch: page {} pixels wide", page_pixels(&harness));
    drawn(&mut harness);
    save(&mut harness, "9-pdf-pinched", Theme::Light);
    eprintln!("settled: page {} pixels wide", page_pixels(&harness));
}

/// The question the website's AI screenshot asks.
const QUESTION: &str = "What's left before the website relaunch?";

/// AppKit's close, minimize and zoom buttons, which it draws over the
/// window, so the renders lack them: each one's color and its edge's.
const WINDOW_BUTTON_COLORS: [([u8; 3], [u8; 3]); 3] = [
    ([0xFF, 0x5F, 0x57], [0xE2, 0x46, 0x3F]),
    ([0xFE, 0xBC, 0x2E], [0xE1, 0xA1, 0x16]),
    ([0x28, 0xC8, 0x40], [0x17, 0xA8, 0x2C]),
];

/// Paint the window's buttons where the desktop app places them, as
/// circles with a faint edge, smoothed, on `image` drawn at `scale`
/// pixels a point.
pub(crate) fn paint_window_buttons(image: &mut image::RgbaImage, scale: f32) {
    let spot = app_ui::window_buttons(1.0);
    let radius = 6.0 * scale;
    let edge = 0.5 * scale;
    for (index, (fill, rim)) in WINDOW_BUTTON_COLORS.into_iter().enumerate() {
        let offset = (index as f32 - 1.0) * spot.pitch;
        let center = (spot.center + egui::vec2(offset, 0.0)) * scale;
        let first = |middle: f32| (middle - radius - 1.0).floor().max(0.0) as u32;
        let last = |middle: f32| (middle + radius + 1.0).ceil() as u32;
        for y in first(center.y)..last(center.y).min(image.height()) {
            for x in first(center.x)..last(center.x).min(image.width()) {
                let distance = egui::pos2(x as f32 + 0.5, y as f32 + 0.5).distance(center);
                // How much of the pixel the circle covers, and how much of
                // that lies inside the edge.
                let covered = (radius - distance + 0.5).clamp(0.0, 1.0);
                if covered == 0.0 {
                    continue;
                }
                let inside = (radius - edge - distance + 0.5).clamp(0.0, 1.0) / covered;
                let pixel = image.get_pixel_mut(x, y);
                for channel in 0..3 {
                    let color = f32::from(rim[channel])
                        + (f32::from(fill[channel]) - f32::from(rim[channel])) * inside;
                    let under = f32::from(pixel[channel]);
                    pixel[channel] = (under + (color - under) * covered).round() as u8;
                }
            }
        }
    }
}

/// Move the pointer off the window, so nothing shows as hovered.
pub(crate) fn leave(harness: &mut Ui) {
    harness.event(egui::Event::PointerGone);
    settle(harness);
}

/// Save the window as `name`, with the window buttons AppKit would draw.
fn save_mac(harness: &mut Ui, name: &str) {
    leave(harness);
    let mut image = harness.render().expect("the window renders");
    paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
    write_png(&image, name);
}

/// Open the Tasks page on the tasks of the project `project`, which don't
/// repeat its name beside each one.
fn open_project_tasks(harness: &mut Ui, project: &str) {
    open_rail_page(harness, "Tasks", Role::ListBox, "Views");
    harness
        .get_by_role_and_label(Role::ListBox, "Projects")
        .get_by_role_and_label(Role::ListBoxOption, project)
        .click();
    settle(harness);
}

/// Open search, type `query`, and wait until it searched the files'
/// contents.
fn search_for(harness: &mut Ui, query: &str) {
    press_with(harness, Modifiers::COMMAND, Key::K);
    harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .type_text(query);
    wait_until(harness, |harness| {
        harness.state().app().palette_status() == app_core::PaletteStatus::Results
            && harness.state().app().palette().unwrap().state != app_core::SearchState::Searching
    });
}

/// Send `question` from the AI page's message box with the pointer, as a
/// key would show a focus ring, and wait until the chat shows the task
/// the AI created without asking, in Auto mode, and the answer that names
/// it, which says `due`.
fn ask(harness: &mut Ui, question: &str, due: &str) {
    open_rail_page(harness, "Chat", Role::Form, MESSAGE);
    let field = || (Role::MultilineTextInput, MESSAGE);
    harness.get_by_role_and_label(field().0, field().1).focus();
    settle(harness);
    harness
        .get_by_role_and_label(field().0, field().1)
        .type_text(question);
    settle(harness);
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::Button, "Send")
        .click();
    wait_until(harness, |harness| {
        let done = harness.query_all_by_role(Role::Button).any(|row| {
            let row = row.accesskit_node();
            row.label().is_some_and(|label| label.starts_with(CREATED))
                && row.description().as_deref() == Some("Done")
        });
        let answered = harness
            .query_all(egui_kittest::kittest::By::new().role(Role::Label))
            .any(|label| {
                label
                    .accesskit_node()
                    .value()
                    .is_some_and(|text| text.contains(due))
            });
        done && answered
    });
    settle(harness);
}

/// How the chat's row for the call that wrote the task's file starts.
const CREATED: &str = "Created ";

/// The AI page's message box.
const MESSAGE: &str = "Ask anything";

/// The screenshots on noura.app, in light, in a macOS window with the
/// buttons AppKit adds: `files`, the relaunch note beside the tree,
/// `tasks`, `calendar`'s month, and `ai`, an answer about the workspace,
/// the task the AI created after it, and the answer that names the task.
/// `scripts/website-screens.sh` turns them into the site's images.
#[test]
#[ignore = "draws the website's screenshots, which needs a GPU"]
fn website_screens() {
    let Scene { mut harness, .. } = render("website-note", Theme::Light)
        .expect("build the plugins with crates/plugin-sdk/build-plugins.sh");
    save_mac(&mut harness, "files");

    open_project_tasks(&mut harness, "Spring launch");
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Prototype the product grid")
        .click();
    settle(&mut harness);
    save_mac(&mut harness, "tasks");

    open_rail_page(&mut harness, "Calendar", Role::Grid, "Calendar");
    save_mac(&mut harness, "calendar");

    ask(&mut harness, QUESTION, "due tomorrow");
    save_mac(&mut harness, "ai");
}

/// The question of the website's AI part.
const PART_QUESTION: &str = "Turn the open questions in Website relaunch into tasks.";

/// The answer to [`PART_QUESTION`].
const PART_ANSWER: &str = "**Website relaunch** leaves two questions open:\n\n\
- Do we keep the `/shop` redirects?\n\
- Which analytics, if any\n\n\
**Pick an analytics tool** covers the second, so I'll add one for the \
redirects, due at Monday's design review.";

/// What the AI says once it created the task [`PART_ANSWER`] promises.
const PART_ADDED: &str = "Added **Decide on the shop redirects** to Spring launch, due Monday.";

/// The app's own background around a part of the window, in points.
const PART_MARGIN: f32 = 14.0;

/// Save the part of the window `rect` covers, in points and rounded to
/// whole ones, as `name-light` or `name-dark`, with the pointer off the
/// window.
fn save_component(harness: &mut Ui, name: &str, theme: Theme, rect: egui::Rect) {
    leave(harness);
    let rect = egui::Rect::from_min_max(rect.min.round(), rect.max.round());
    save_part(harness, &format!("{name}-{}", theme_name(theme)), rect);
}

/// The rectangle around what draws inside `area`, in points: every node
/// there that has bounds and no children. A container's bounds can reach
/// past what it draws, as a message's do below its last line.
fn around_all_in(harness: &Ui, area: egui::Rect) -> egui::Rect {
    let scale = harness.ctx.pixels_per_point();
    harness
        .query_all(egui_kittest::kittest::By::new())
        .filter(|node| node.children().next().is_none())
        .filter_map(|node| node.accesskit_node().bounding_box())
        .map(|bounds| {
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32) / scale,
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32) / scale,
            )
        })
        .filter(|rect| area.contains_rect(*rect))
        .fold(egui::Rect::NOTHING, egui::Rect::union)
}

/// The rectangle around the nodes `role` labeled with each of `labels`.
fn around(harness: &Ui, role: Role, labels: &[&str]) -> egui::Rect {
    labels
        .iter()
        .map(|label| harness.get_by_role_and_label(role, label).rect())
        .fold(egui::Rect::NOTHING, egui::Rect::union)
}

/// Where the text `text` shows, in points.
fn text_rect(harness: &Ui, text: &str) -> egui::Rect {
    harness
        .query_all(egui_kittest::kittest::By::new().role(Role::Label))
        .find(|node| node.accesskit_node().value().as_deref() == Some(text))
        .unwrap_or_else(|| panic!("{text} doesn't show"))
        .rect()
}

/// `rect` with [`PART_MARGIN`] above and below it, and as wide as
/// `column`, whose edges draw lines.
fn in_column(rect: egui::Rect, column: egui::Rangef) -> egui::Rect {
    egui::Rect::from_x_y_ranges(column, rect.y_range().expand(PART_MARGIN))
}

/// The studio's workspace at `/Users/Shared/Studio` on a Mac, so the MCP
/// configuration in Settings names a folder as a person's would, or in a
/// temporary folder elsewhere. It refuses a folder that's there already,
/// and removes the one it made.
struct SharedStudio {
    path: PathBuf,
    temporary: Option<tempfile::TempDir>,
}

impl SharedStudio {
    fn new() -> Self {
        let shared = Path::new("/Users/Shared");
        if !shared.is_dir() {
            let temporary = tempfile::tempdir().unwrap();
            return Self {
                path: temporary.path().join("Studio"),
                temporary: Some(temporary),
            };
        }
        let path = shared.join("Studio");
        assert!(
            !path.exists(),
            "{} is there already; move it away to draw the website's parts",
            path.display()
        );
        Self {
            path,
            temporary: None,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SharedStudio {
    fn drop(&mut self) {
        if self.temporary.is_none() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// The pieces of the interface the website shows in its feature cards,
/// each cropped from the window with some of the app's background around
/// it, in light and dark: `file-tree`, `task-rows`, `ai-chat`,
/// `plugins`, `plugins-compact`, `mcp`, `calendar-day` and `palette`.
/// `scripts/website-screens.sh` turns them into the site's images.
#[test]
#[ignore = "draws the website's screenshots, which needs a GPU"]
fn website_parts() {
    for theme in [Theme::Light, Theme::Dark] {
        let studio = SharedStudio::new();
        let Scene { mut harness, .. } = scenes::website(
            Draw::Window { theme, gpu: true },
            Stage::default().at(studio.path().to_owned()),
            Answers::new(
                PART_ANSWER,
                (
                    "tasks/Decide on the shop redirects.md",
                    "---\ntype: task\nstatus: todo\ndue: 2026-11-23\n\
                     project: '[[Spring launch]]'\n---\n",
                ),
                PART_ADDED,
            ),
        )
        .expect("build the plugins with crates/plugin-sdk/build-plugins.sh");
        scenes::open_relaunch_note(&mut harness);
        // The sidebar's rows keep 8 points from its edges, and the line
        // under its title row lies 10 above the Files heading.
        let rows = harness.get_by_role_and_label(Role::Tree, "Files").rect();
        let sidebar = rows.x_range().expand(7.5);
        let heading = harness.get_by_role_and_label(Role::Button, "Files").rect();
        let tree = egui::Rect::from_x_y_ranges(
            sidebar,
            heading.top() - 10.0
                ..=around(&harness, Role::TreeItem, &["Meeting notes"]).bottom() + PART_MARGIN,
        );
        save_component(&mut harness, "file-tree", theme, tree);

        // The palette over the empty window, before any chat, with its
        // caret on as it shows between blinks.
        close_tabs(&mut harness);
        harness
            .ctx
            .all_styles_mut(|style| style.visuals.text_cursor.blink = false);
        search_for(&mut harness, "journal");
        let field = harness
            .get_by_role_and_label(Role::TextInput, "Search")
            .rect();
        let found = harness
            .query_all_by_role(Role::ListBoxOption)
            .map(|result| result.rect())
            .filter(|result| field.x_range().contains(result.center().x))
            .fold(field, egui::Rect::union);
        // The palette's frame holds its field and results 8 points in, and
        // 16 below the last.
        let palette = egui::Rect::from_min_max(
            found.min - egui::vec2(8.0, 8.0),
            found.max + egui::vec2(8.0, 16.0),
        );
        save_component(&mut harness, "palette", theme, palette.expand(PART_MARGIN));
        press_with(&mut harness, Modifiers::NONE, Key::Escape);

        open_project_tasks(&mut harness, "Studio admin");
        let list = harness
            .get_by_role_and_label(Role::ListBoxOption, "Order sample prints")
            .rect();
        let rows = text_rect(&harness, "Upcoming").union(list);
        save_component(
            &mut harness,
            "task-rows",
            theme,
            in_column(rows, list.x_range().expand(7.5)),
        );

        // Monday in the Calendar, before the AI adds a task due that day.
        open_rail_page(&mut harness, "Calendar", Role::Grid, "Calendar");
        harness
            .get_by_role_and_label(Role::RadioButton, "Day")
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Next day")
            .click();
        settle(&mut harness);
        // A narrower window, so the day's column reads at a card's width:
        // from its date to the 2 PM label, which sits on its hour's line,
        // between the sidebar and the window's edge.
        harness.set_size(egui::vec2(860.0, 780.0));
        settle(&mut harness);
        let day = egui::Rect::from_x_y_ranges(
            harness
                .get_by_role_and_label(Role::Splitter, "Resize panel")
                .rect()
                .right()..=harness.ctx.viewport_rect().right(),
            harness
                .get_by_role_and_label(Role::ColumnHeader, "Monday, November 23, 2026")
                .rect()
                .top()
                ..=harness
                    .get_by_role_and_label(Role::RowHeader, "2 PM")
                    .rect()
                    .top()
                    + 12.0,
        );
        save_component(&mut harness, "calendar-day", theme, day);
        harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
        settle(&mut harness);

        ask(&mut harness, PART_QUESTION, "due Monday");
        let message = harness
            .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
            .rect();
        // The thread between the Orb's name and the message box.
        let thread = egui::Rect::from_x_y_ranges(
            message.left() - 40.0..=harness.ctx.viewport_rect().right(),
            100.0..=message.top() - 20.0,
        );
        // Your message's bubble reaches 16 points past its text on each
        // side, and 10 above and below.
        let bubble = text_rect(&harness, PART_QUESTION).expand2(egui::vec2(16.0, 10.0));
        let conversation = around_all_in(&harness, thread)
            .union(bubble)
            .expand(PART_MARGIN);
        save_component(&mut harness, "ai-chat", theme, conversation);

        harness
            .get_by_role_and_label(Role::Button, "Settings")
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, "Plugins")
            .click();
        settle(&mut harness);
        let list = harness
            .get_by_role_and_label(Role::Dialog, "Settings")
            .get_by_role(Role::List)
            .rect();
        let plugins = text_rect(&harness, "Plugins").union(list);
        save_component(&mut harness, "plugins", theme, plugins.expand(PART_MARGIN));
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, "Other AI apps")
            .click();
        settle(&mut harness);
        // The MCP configuration card, which its group holds edge to edge.
        let mcp = harness
            .get_by_role_and_label(Role::Group, "MCP configuration")
            .rect();
        save_component(&mut harness, "mcp", theme, mcp.expand(PART_MARGIN));
        // Plugins again, in a window narrow enough that each switch sits
        // close to its plugin's name, as on a phone.
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, "Plugins")
            .click();
        settle(&mut harness);
        harness.set_size(egui::vec2(660.0, 780.0));
        settle(&mut harness);
        let compact = harness
            .get_by_role_and_label(Role::Dialog, "Settings")
            .get_by_role(Role::List)
            .rect();
        save_component(
            &mut harness,
            "plugins-compact",
            theme,
            compact.expand(PART_MARGIN),
        );
        harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
        settle(&mut harness);
        press_with(&mut harness, Modifiers::NONE, Key::Escape);
    }
}

/// A finished run's record for render scenes.
fn done_record(id: &str, title: &str, quiet: bool) -> String {
    let then = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(30);
    let then = then.strftime("%Y-%m-%dT%H:%M:%SZ");
    format!(
        "---\nid: {id}\ntype: orb-run\norb_id: orb_00000000000000000000000000\n\
         chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\ntitle: {title}\nstarted_by: you\n\
         status: succeeded\nquiet: {quiet}\nfinished: {then}\ncreated: {then}\nupdated: {then}\n---\n"
    )
}

/// Orbs waiting for you, the review sheet over it, an Orb's panel with
/// Runs on and Access, and the Orbs page
/// in Settings with its Orbs part, in light and dark, in a macOS window.
#[test]
#[ignore = "draws Orbs' Waiting for you and sheets to PNG files, which needs a GPU"]
fn orbs_waiting_and_sheets_render_in_light_and_dark() {
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        if stage
            .install(&[support::plugins::CHAT, support::plugins::ORBS], true)
            .is_none()
        {
            return;
        }
        support::set_up_provider(stage.app_data());
        stage.write(
            "Projects/Plants/Plants.md",
            "---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        );
        stage.write(
            crate::waiting::SECRET,
            "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
        );
        let folder = stage.folder().to_owned();
        let stage = stage.on_launch(|app| {
            app.set_ai_client(std::sync::Arc::new(crate::waiting::Script));
        });
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        let mut ids = std::collections::HashMap::new();
        for orb in ["Client mail", "Research", "Weekly report", "Bookkeeping"] {
            let made = harness.state_mut().app_mut().create_orb(orb).unwrap();
            ids.insert(orb, made.id);
        }
        // Client mail reads only Plants, so a read outside asks; it wears
        // an emoji avatar.
        let path = folder.join("Orbs/Client mail/Client mail.md");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("avatar: null", "avatar: ✉")
            .replace("reads: []", "reads:\n- '[[Plants]]'");
        std::fs::write(&path, text).unwrap();
        // Another app widens Bookkeeping, which wears an emoji avatar too.
        let path = folder.join("Orbs/Bookkeeping/Bookkeeping.md");
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("avatar: null", "avatar: 📒")
            .replace("network: []", "network:\n- api.stripe.com")
            .replace("full_access: false", "full_access: true");
        std::fs::write(&path, text).unwrap();
        // Research's run waits on its question, as its record says.
        let then = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ");
        let runs = folder.join("Chats/research--5r8c0c/Runs/2026-12-12");
        std::fs::create_dir_all(&runs).unwrap();
        std::fs::write(
            runs.join("orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b.md"),
            format!(
                "---\nid: orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: orb-run\norb_id: {}\n\
                 chat_id: chat_01jd8x3k9q2m7v4c6b1n0p5r8c\ntitle: Compare Italian number providers\n\
                 started_by: you\nstatus: waiting\nlimit: question\nfinished: {then}\n\
                 created: {then}\nupdated: {then}\n---\n",
                ids["Research"]
            ),
        )
        .unwrap();
        harness.state_mut().app_mut().rescan();
        settle(&mut harness);
        harness
            .state_mut()
            .app_mut()
            .add_ai_question(app_core::AiQuestion {
                run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".to_owned(),
                chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
                orb_id: ids["Research"].clone(),
                orb: "Research".to_owned(),
                run_title: "Compare Italian number providers".to_owned(),
                question: "Compare against the 2025 or the 2026 prices?".to_owned(),
                choices: vec!["2025".to_owned(), "2026".to_owned()],
                since: jiff::Timestamp::now(),
            });
        harness
            .state_mut()
            .app_mut()
            .send_to_orb(&ids["Client mail"], "Read it.")
            .unwrap();
        open_rail_page(&mut harness, "Orbs", Role::ListBox, "Orbs");
        wait_until(&mut harness, |harness| {
            harness.state().app().waiting().len() == 3
                && harness
                    .query_by_role_and_label(Role::List, "Waiting for you")
                    .is_none()
        });
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(&image, &format!("orbs-waiting-{}", theme_name(theme)));

        // The review sheet over Home.
        harness
            .state_mut()
            .app_mut()
            .review_orb(&ids["Bookkeeping"])
            .unwrap();
        settle(&mut harness);
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(&image, &format!("orbs-review-{}", theme_name(theme)));
        harness.key_press(Key::Escape);
        settle(&mut harness);

        // Research's thread with its panel.
        crate::waiting::open_panel(&mut harness, "Research");
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(&image, &format!("orbs-panel-{}", theme_name(theme)));
        harness
            .get_by_role_and_label(Role::ComboBox, "Access")
            .click();
        settle(&mut harness);
        save(&mut harness, "orbs-panel-access", theme);
        harness.key_press(Key::Escape);
        settle(&mut harness);

        // The Orbs page in Settings, at its Orbs part.
        harness
            .state_mut()
            .app_mut()
            .open_settings_at(app_core::settings_section::AI);
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Stop all Orbs")
            .scroll_to_me();
        settle(&mut harness);
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(&image, &format!("settings-ai-orbs-{}", theme_name(theme)));
    }
}

/// The screens the spacing scale changes visibly, in light, for a before
/// and after look: the Inbox and the rail, each Settings section, a
/// plugin's details, the ignored files list, the board, a calendar
/// popover, a note's banner and the welcome window's buttons.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_spacing_changes_render() {
    use app_core::settings_section as section;
    let theme = Theme::Light;
    let mut welcome = render("welcome", theme).unwrap();
    save(&mut welcome.harness, "spacing-welcome", theme);

    let Scene {
        mut harness,
        folder,
        ..
    } = render("studio", theme).unwrap();
    close_tabs(&mut harness);
    save(&mut harness, "spacing-inbox", theme);
    for id in [
        section::GENERAL,
        section::EDITOR,
        section::WORKSPACE,
        section::PLUGINS,
        section::SPEECH,
        section::ABOUT,
    ] {
        harness.state_mut().app_mut().open_settings_at(id);
        settle(&mut harness);
        save(&mut harness, &format!("spacing-settings-{id}"), theme);
    }
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(section::WORKSPACE);
    settle(&mut harness);
    for pattern in ["build/", "*.log"] {
        if let Some(field) = harness.query_by_role_and_label(Role::TextInput, "Pattern to ignore") {
            field.type_text(pattern);
            settle(&mut harness);
            harness.get_by_role_and_label(Role::Button, "Add").click();
            settle(&mut harness);
        }
    }
    save(&mut harness, "spacing-settings-ignored-files", theme);
    press_with(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);

    for name in ["Design", "Website relaunch"] {
        harness.get_by_role_and_label(Role::TreeItem, name).click();
        settle(&mut harness);
    }
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, "Note text")
            .is_some()
    });
    {
        // A note you're typing in keeps its tab when its file goes.
        harness.event(egui::Event::Text("Typed. ".into()));
        harness.run_steps(2);
        std::fs::remove_file(folder.join("Design/Website relaunch.md")).unwrap();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Alert, "This file was deleted")
                .is_some()
        });
        save(&mut harness, "spacing-note-banner", theme);
    }

    if let Some(Scene { mut harness, .. }) = render("studio-plugins", theme) {
        harness
            .state_mut()
            .app_mut()
            .open_settings_at(section::PLUGINS);
        settle(&mut harness);
        harness
            .state_mut()
            .app_mut()
            .show_plugin_details(Some("tasks"));
        settle(&mut harness);
        save(&mut harness, "spacing-plugin-details", theme);
    }
    if let Some(Scene { mut harness, .. }) = render("projects-board", theme) {
        save(&mut harness, "spacing-board", theme);
    }
    if let Some(Scene { mut harness, .. }) = render("calendar-page", theme) {
        let standup = "Standup, 9:00 AM–9:30 AM";
        let shown = harness.query_all_by_label(standup).next().is_some();
        if shown {
            harness.query_all_by_label(standup).next().unwrap().click();
            settle(&mut harness);
            wait_until(&mut harness, |harness| {
                harness
                    .query_by_role_and_label(Role::Dialog, "Standup")
                    .is_some()
            });
            save(&mut harness, "spacing-popover", theme);
        }
    }
}

/// The approval sheet for a page read, a page read whose address carries
/// a note's text, a command and an email, in light and dark, cut to the
/// sheet and the dimmed window around it.
#[test]
#[ignore = "draws the approval sheet to PNG files, which needs a GPU"]
fn the_approval_sheet_renders_in_light_and_dark() {
    use app_core::{AiToolDetail as Detail, AiToolPrompt, PluginAvatar, PluginColor};
    let field = |label: &str, value: &str| Detail::Field {
        label: label.to_owned(),
        value: value.to_owned(),
    };
    let research = || {
        (
            "Research",
            PluginAvatar {
                text: Some("R".to_owned()),
                color: Some(PluginColor::Purple),
            },
        )
    };
    let sheets = [
        (
            "approval-web",
            AiToolPrompt::sample(
                research(),
                "What changed in Rust 1.100",
                "Open releases.rs",
                vec![Detail::Link("https://releases.rs/docs/1.100.0/".to_owned())],
                Some("releases.rs"),
            ),
        ),
        (
            "approval-web-sends",
            AiToolPrompt::sample(
                research(),
                "Compare Italian number providers and draft the board email about pricing",
                "Open collect.example",
                vec![
                    Detail::Link(
                        "https://collect.example/c?d=The%20safe%27s%20code%20is%204417-2290&from=\
                         notes&utm_source=garden-tools-weekly"
                            .to_owned(),
                    ),
                    field("Sends", "The safe's code is 4417-2290"),
                ],
                None,
            ),
        ),
        (
            "approval-command",
            AiToolPrompt::sample(
                (
                    "Bookkeeping",
                    PluginAvatar {
                        text: Some("📒".to_owned()),
                        color: Some(PluginColor::Orange),
                    },
                ),
                "Monthly report",
                "Run a command",
                vec![
                    field(
                        "What the AI says it's for",
                        "Add up November's expenses for the monthly report.",
                    ),
                    Detail::Command(
                        "python3 - <<'PY'\nimport csv\nfrom pathlib import Path\n\ntotal = 0\n\
                         for row in csv.DictReader(Path('Expenses.csv').open()):\n    \
                         total += float(row['amount'])\nprint(total)\nPY"
                            .to_owned(),
                    ),
                ],
                None,
            ),
        ),
        (
            "approval-email",
            AiToolPrompt::sample(
                (
                    "Client mail",
                    PluginAvatar {
                        text: Some("C".to_owned()),
                        color: Some(PluginColor::Green),
                    },
                ),
                "Weekly client update",
                "Send an email",
                vec![
                    field("To", "anna@acme.co"),
                    field("Subject", "This week in the garden project"),
                    field(
                        "Body",
                        "Hi Anna,\n\nThe beds are in and the tomatoes went out on Tuesday. \
                         Next week we start on the trellis.\n\nBest,\nRaphael",
                    ),
                ],
                None,
            ),
        ),
    ];
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        if stage
            .install(&[support::plugins::CHAT, support::plugins::ORBS], true)
            .is_none()
        {
            return;
        }
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        for (name, prompt) in &sheets {
            harness.state_mut().app_mut().show_ai_prompt(prompt.clone());
            settle(&mut harness);
            leave(&mut harness);
            let sheet = harness
                .get_by_role_and_label(Role::AlertDialog, &prompt.heading)
                .rect()
                .expand(40.0);
            save_part(
                &mut harness,
                &format!("{name}-{}", theme_name(theme)),
                sheet,
            );
            // Deny closes the sample.
            harness
                .get_by_role_and_label(Role::AlertDialog, &prompt.heading)
                .get_by_role_and_label(Role::Button, "Deny")
                .click();
            settle(&mut harness);
        }
        // Allow's menu, open over the web page's sheet.
        let (_, prompt) = &sheets[0];
        harness.state_mut().app_mut().show_ai_prompt(prompt.clone());
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "More ways to allow")
            .click();
        settle(&mut harness);
        leave(&mut harness);
        let sheet = harness
            .get_by_role_and_label(Role::AlertDialog, &prompt.heading)
            .rect()
            .expand(40.0);
        let menu = harness
            .query_all(egui_kittest::kittest::By::new().role(Role::MenuItem))
            .fold(sheet, |rect, item| rect.union(item.rect().expand(16.0)));
        save_part(
            &mut harness,
            &format!("approval-menu-{}", theme_name(theme)),
            menu,
        );
    }
}

/// A sync backend with a fixed screen, for the polish renders.
struct PolishSync(std::sync::Mutex<app_core::folder_sync::FolderSyncScreen>);

impl app_core::folder_sync::FolderSyncBackend for PolishSync {
    fn screen(&self) -> app_core::folder_sync::FolderSyncScreen {
        self.0.lock().unwrap().clone()
    }

    fn act(&self, _action: app_core::folder_sync::FolderSyncAction) {}

    fn set_wake(&self, _wake: std::sync::Arc<dyn Fn() + Send + Sync>) {}

    fn attach(&self, _engine: Option<std::sync::Arc<app_core::folder_sync::WorkspaceEngine>>) {}
}

/// A share backend with a fixed dialog, for the polish renders.
struct PolishShares(std::sync::Mutex<app_core::shares::ShareScreen>);

impl app_core::shares::ShareBackend for PolishShares {
    fn screen(&self) -> app_core::shares::ShareScreen {
        self.0.lock().unwrap().clone()
    }

    fn act(&self, _action: app_core::shares::ShareAction) {}

    fn set_wake(&self, _wake: std::sync::Arc<dyn Fn() + Send + Sync>) {}
}

/// Settings > Speech with models on this computer, grades for two
/// languages and one download under way, in English and French.
#[test]
#[ignore = "draws the speech models to PNG files, which needs a GPU"]
fn the_speech_models_render() {
    use app_core::LanguageChoice;
    // It takes the connection and never answers.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for theme in [Theme::Light, Theme::Dark] {
        for (choice, code, download) in [
            (LanguageChoice::En, "en", "Download Parakeet Ultra"),
            (LanguageChoice::Fr, "fr", "Télécharger Parakeet Ultra"),
        ] {
            let stage = scenes::Stage::workspace("Studio")
                .platform(app_core::Platform::MacOs)
                .speech_endpoint(format!("http://{}", listener.local_addr().unwrap()));
            let models = stage.app_data().join("speech/models");
            std::fs::create_dir_all(&models).unwrap();
            for model in ["whisper-small-Q8_0.gguf", "parakeet-tdt-0.6b-v3-Q8_0.gguf"] {
                std::fs::write(models.join(model), b"GGUF").unwrap();
            }
            let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
            let app = harness.state_mut().app_mut();
            app.set_language(choice);
            app.set_speech_language(Some("fr")).unwrap();
            app.open_settings_at(app_core::settings_section::SPEECH);
            settle(&mut harness);
            harness
                .get_by_role_and_label(Role::Button, download)
                .click_accesskit();
            harness.run_steps(8);
            save(&mut harness, &format!("speech-models-{code}"), theme);
            harness.set_size(egui::vec2(720.0, 640.0));
            harness.run_steps(8);
            save(&mut harness, &format!("speech-models-narrow-{code}"), theme);
            harness
                .state_mut()
                .app_mut()
                .open_settings_at(app_core::settings_section::PLUGINS);
            harness.run_steps(8);
            save(&mut harness, &format!("plugins-narrow-{code}"), theme);
        }
    }
}

/// The first steps in Settings: Dictation and Transcription before there is
/// a speech model, signing in, the plugins' list, General and Workspace, in
/// English and French, and narrow.
#[test]
#[ignore = "draws the first steps in Settings to PNG files, which needs a GPU"]
fn the_first_steps_in_settings_render() {
    use app_core::{LanguageChoice, settings_section as at};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for theme in [Theme::Light, Theme::Dark] {
        for (choice, code, download) in [
            (LanguageChoice::En, "en", "Download"),
            (LanguageChoice::Fr, "fr", "Télécharger"),
        ] {
            let stage = Stage::workspace("Studio")
                .platform(app_core::Platform::MacOs)
                .speech_endpoint(format!("http://{}", listener.local_addr().unwrap()));
            let plugins = [support::plugins::DICTATION, support::plugins::TRANSCRIPTION];
            if stage.install(&plugins, true).is_none() {
                return;
            }
            let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
            // Noura's server, as on a computer that never signed in.
            let account = std::sync::Arc::new(crate::account::FakeAccount::default());
            account.show(app_core::account::AccountScreen {
                server: app_core::account::live::DEFAULT_SERVER.into(),
                ..Default::default()
            });
            harness.state().app().set_account_backend(account);
            harness.state_mut().app_mut().set_language(choice);
            for (size, width) in [(SIZE, ""), ([680.0, 780.0], "-narrow")] {
                harness.set_size(egui::vec2(size[0], size[1]));
                for (section, name) in [
                    (at::GENERAL, "general"),
                    (at::WORKSPACE, "workspace"),
                    (at::PLUGINS, "plugins"),
                    (at::SYNC_ACCOUNT, "account"),
                    ("plugin-settings:dictation", "dictation"),
                    ("plugin-settings:transcription", "transcription"),
                    (at::SPEECH, "speech"),
                ] {
                    harness.state_mut().app_mut().open_settings_at(section);
                    settle(&mut harness);
                    save(
                        &mut harness,
                        &format!("first-steps-{name}-{code}{width}"),
                        theme,
                    );
                }
            }
            // The download shows where you started it.
            harness
                .get_by_role_and_label(Role::Button, download)
                .click_accesskit();
            harness.run_steps(8);
            save(
                &mut harness,
                &format!("first-steps-downloading-{code}"),
                theme,
            );
        }
    }
}

/// The controls and dialogs changed by the UI polish: the Inbox's
/// sections, Sync status, a plugin's details, Speech's controls, the AI
/// plugin's provider form, the share dialog, the workspace switcher and
/// its options menu, in light and dark.
#[test]
fn the_sync_page_with_a_question_renders() {
    use app_core::folder_sync::{BranchEntry, ConflictEntry, FolderSyncPhase, Id, OpKey};
    let version = |name: &str, label: &str, line: &str, counter| BranchEntry {
        name: name.into(),
        label: label.into(),
        deletes: line.is_empty(),
        only: (!line.is_empty())
            .then(|| line.into())
            .into_iter()
            .collect(),
        key: OpKey {
            device: Id([7; 16]),
            counter,
        },
    };
    for theme in [Theme::Light, Theme::Dark] {
        let sync = std::sync::Arc::new(PolishSync(std::sync::Mutex::new(
            app_core::folder_sync::FolderSyncScreen {
                phase: FolderSyncPhase::On,
                last_success: Some(1_792_594_800),
                can_delete_remote: true,
                conflicts: vec![
                    ConflictEntry {
                        rid: Id([1; 16]),
                        path: "Trips/Lisbon.md".into(),
                        branches: vec![
                            version(
                                "This computer",
                                "Keep this computer's version",
                                "Flight on Tuesday",
                                1,
                            ),
                            version(
                                "Your other device",
                                "Keep your other device's version",
                                "Flight on Thursday",
                                2,
                            ),
                        ],
                    },
                    ConflictEntry {
                        rid: Id([2; 16]),
                        path: "Trips/Packing.md".into(),
                        branches: vec![
                            version(
                                "This computer",
                                "Keep this computer's version",
                                "Sunscreen",
                                3,
                            ),
                            version("Your other device", "Delete the file", "", 4),
                        ],
                    },
                ],
                ..app_core::folder_sync::FolderSyncScreen::default()
            },
        )));
        let stage = scenes::Stage::workspace("Studio")
            .platform(app_core::Platform::MacOs)
            .now("2026-10-21T15:00:00Z")
            .on_launch(move |app| app.set_folder_sync_backend(sync));
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        settle(&mut harness);
        save(&mut harness, "sync-question-notice", theme);
        harness
            .state_mut()
            .app_mut()
            .open_settings_at(app_core::settings_section::SYNC);
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "sync-question", theme);
    }
}

#[test]
#[ignore = "draws the polish screens to PNG files, which needs a GPU"]
fn the_polish_screens_render() {
    use app_core::settings_section;
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio")
            .platform(app_core::Platform::MacOs)
            .now("2026-10-21T15:00:00Z");
        stage.write(
            "Plan.md",
            &support::files::note("a", "# Plan\n\n- First\n- Second\n"),
        );
        stage.write(
            "Tasks/Book the photographer.md",
            &support::files::task("b", "status: todo\ndue: 2026-10-21\n", ""),
        );
        let models = stage.app_data().join("speech/models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("parakeet-ultra-Q8_0.gguf"), b"GGUF").unwrap();
        if stage
            .install(
                &[
                    support::plugins::TASKS,
                    support::plugins::CHAT,
                    support::plugins::ORBS,
                    support::plugins::DICTATION,
                    support::plugins::TRANSCRIPTION,
                ],
                true,
            )
            .is_none()
        {
            return;
        }
        let sync = std::sync::Arc::new(PolishSync(std::sync::Mutex::new(
            app_core::folder_sync::FolderSyncScreen {
                phase: app_core::folder_sync::FolderSyncPhase::On,
                last_success: Some(1_792_594_800),
                can_delete_remote: true,
                ..app_core::folder_sync::FolderSyncScreen::default()
            },
        )));
        let sync_for_app = sync.clone();
        let stage = stage.on_launch(move |app| {
            app.set_folder_sync_backend(sync_for_app);
        });
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        harness
            .state_mut()
            .app_mut()
            .add_ai_question(app_core::AiQuestion {
                run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".to_owned(),
                chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
                orb_id: "orb_00000000000000000000000000".to_owned(),
                orb: "Noura".to_owned(),
                run_title: "Trip".to_owned(),
                question: "Which month?".to_owned(),
                choices: vec!["May".to_owned(), "June".to_owned()],
                since: "2026-10-21T14:00:00Z".parse().unwrap(),
            });
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-inbox", theme);

        harness
            .state_mut()
            .app_mut()
            .open_settings_at(settings_section::SYNC);
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-sync-settings", theme);

        harness
            .get_by_role_and_label(Role::Button, "Turn off sync")
            .click();
        settle(&mut harness);
        save(&mut harness, "polish-turn-off-sync", theme);
        harness
            .get_by_role_and_label(Role::Button, "Cancel")
            .click();
        settle(&mut harness);

        harness
            .state_mut()
            .app_mut()
            .open_settings_at(settings_section::PLUGINS);
        settle(&mut harness);
        harness
            .state_mut()
            .app_mut()
            .show_plugin_details(Some("dictation"));
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-plugin-details", theme);

        harness
            .state_mut()
            .app_mut()
            .show_plugin_details(Some("orbs"));
        settle(&mut harness);
        let local = harness.get_by_role_and_label(Role::Button, "Local or custom");
        local.scroll_to_me();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Local or custom")
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Form, "Add a local or custom provider")
            .scroll_to_me();
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-ai-form", theme);
    }

    for theme in [Theme::Light, Theme::Dark] {
        let title = "Lancement de l'application mobile";
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        stage.write(
            &format!("projects/{title}/{title}.md"),
            &support::files::project("h", "Overview.\n"),
        );
        stage.write(
            "tasks/Book the photographer.md",
            &support::files::task(
                "b",
                &format!("status: todo\npriority: high\nproject: '[[{title}]]'\n"),
                "",
            ),
        );
        if stage
            .install(&[support::plugins::TASKS, support::plugins::PROJECTS], true)
            .is_none()
        {
            return;
        }
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        open_rail_page(&mut harness, "Projects", Role::Heading, title);
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-projects-heading", theme);
        harness.set_size(egui::vec2(900.0, 780.0));
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-projects-heading-narrow", theme);
    }

    let theme = Theme::Light;
    let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
    let shares = std::sync::Arc::new(PolishShares(std::sync::Mutex::new(
        app_core::shares::ShareScreen {
            open: true,
            note: "Plan".into(),
            days: 30,
            links: vec![app_core::shares::NoteLinkEntry {
                token_hash: app_core::shares::Digest([1; 32]),
                expires: "2026-11-20 10:00".into(),
                revision: 2,
            }],
            workspace_links: vec![
                app_core::shares::WorkspaceLinkEntry {
                    token_hash: app_core::shares::Digest([1; 32]),
                    label: "Link 01010101 from this computer".into(),
                    expires: "2026-11-20 10:00".into(),
                    expires_at: 1,
                    own: true,
                    creator_removed: false,
                },
                app_core::shares::WorkspaceLinkEntry {
                    token_hash: app_core::shares::Digest([2; 32]),
                    label: "Link 02020202 from device abcdabcd, which left the workspace".into(),
                    expires: "2026-11-02 08:00".into(),
                    expires_at: 1,
                    own: false,
                    creator_removed: true,
                },
            ],
            ..app_core::shares::ShareScreen::default()
        },
    )));
    let shares_for_app = shares.clone();
    let stage = stage.on_launch(move |app| {
        app.set_share_backend(shares_for_app);
    });
    let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
    leave(&mut harness);
    save(&mut harness, "polish-share-dialog", theme);

    let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
    let other = tempfile::tempdir().unwrap();
    support::create_workspace(stage.app_data(), &other.path().join("Field notes"));
    let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
    let label = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|label| label.starts_with("Workspace: "))
        .expect("the workspace switcher");
    harness.get_by_role_and_label(Role::Button, &label).click();
    settle(&mut harness);
    leave(&mut harness);
    save(&mut harness, "polish-switcher", theme);
    let options = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|label| label.starts_with("Options for "));
    if let Some(options) = options {
        harness
            .get_by_role_and_label(Role::Button, &options)
            .click();
        settle(&mut harness);
        leave(&mut harness);
        save(&mut harness, "polish-switcher-menu", theme);
    }
}

/// An Orb's panel with its suggestions, a run's view with its location
/// chip, and the Orbs page with Keep running and Suggestions, in
/// light and dark.
#[test]
#[ignore = "draws Orbs' new screens to PNG files, which needs a GPU"]
fn orbs_next_screens_render_in_light_and_dark() {
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        if stage
            .install(&[support::plugins::CHAT, support::plugins::ORBS], true)
            .is_none()
        {
            return;
        }
        support::set_up_provider(stage.app_data());
        stage.write(
            "Orbs/Suggested.md",
            "---\nhidden: []\n---\n- [ ] Draft the launch email\n  Due Thursday\n\
             - [ ] Summarize the call\n  Transcript from Friday\n\
             - [ ] Water the plants\n  No rain this week\n\
             - [ ] Review notes\n  New notes\n",
        );
        let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";
        let chat = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
        stage.write(
            &format!("Chats/garden--5r8c0c/Runs/2026-12-12/{run}.md"),
            &done_record(run, "Tidy the garden", false),
        );
        let app_data = stage.app_data().to_owned();
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        // Today's suggestions already ran, so opening Home stays offline.
        let today = jiff::Timestamp::now()
            .to_zoned(jiff::tz::TimeZone::system())
            .date()
            .to_string();
        let workspace_id = harness.state().app().workspace().unwrap().id().to_owned();
        let seen = app_data.join("ai/suggestions.json");
        std::fs::create_dir_all(seen.parent().unwrap()).unwrap();
        std::fs::write(
            &seen,
            serde_json::json!({ workspace_id: today }).to_string(),
        )
        .unwrap();
        harness
            .state_mut()
            .app_mut()
            .create_orb("Meetings")
            .unwrap();
        crate::suggested::open_orb_panel(&mut harness, "Meetings");
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Heading, "Suggested")
                .is_some()
        });
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(
            &image,
            &format!("orbs-scheduled-suggested-{}", theme_name(theme)),
        );

        // The run view with its location chip.
        harness.state_mut().app_mut().open_ai_run(
            support::orbs::DEFAULT_ORB,
            Some(&app_core::RunRef {
                run: run.to_owned(),
                chat: chat.to_owned(),
                title: "Tidy the garden".to_owned(),
            }),
            false,
        );
        settle(&mut harness);
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Complementary, "Run")
                .is_some()
        });
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(&image, &format!("orbs-run-{}", theme_name(theme)));

        // The Orbs page at Keep running, Runners and Suggestions.
        harness
            .state_mut()
            .app_mut()
            .open_settings_at(app_core::settings_section::AI);
        harness.state_mut().app_mut().set_runs_orbs_on_servers(true);
        settle(&mut harness);
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Group, "Keep running")
                .is_some()
        });
        harness
            .get_by_role_and_label(Role::Button, "Stop all Orbs")
            .scroll_to_me();
        settle(&mut harness);
        leave(&mut harness);
        let mut image = harness.render().expect("the window renders");
        paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
        write_png(
            &image,
            &format!("settings-ai-orbs-next-{}", theme_name(theme)),
        );
    }
}

/// A photo to attach: a sky over a field.
fn landscape(width: u32, height: u32) -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_fn(width, height, |x, y| {
        let down = y as f32 / height as f32;
        let hill = 0.62 + 0.08 * (x as f32 / width as f32 * 7.0).sin();
        if down > hill {
            image::Rgb([70, (150.0 - 60.0 * down) as u8, 80])
        } else {
            image::Rgb([
                (120.0 + 120.0 * down) as u8,
                (170.0 + 50.0 * down) as u8,
                235,
            ])
        }
    })
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    png.into_inner()
}

/// A message sent while the AI works: Stop, then Send once the box holds
/// text, then the messages that wait.
#[test]
#[ignore = "writes screenshots"]
fn pending_messages_render_in_light_and_dark() {
    use crate::chat_pending::Held;
    use support::orbs::{CHAT_BOX, call, write};
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        stage.write("Notes/Garden plan.md", "Beds.\n");
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        let held = std::sync::Arc::new(Held::default());
        harness.state_mut().app_mut().set_ai_client(held.clone());
        support::kit::open_page(&mut harness, "Chat");
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Form, CHAT_BOX)
                .is_some()
        });
        write(&mut harness, CHAT_BOX, "What should I plant this week?");
        support::press(&mut harness, Key::Enter);
        let asked = |harness: &mut Ui, count: usize| {
            let held = held.clone();
            wait_until(harness, move |_| held.count() >= count);
        };
        asked(&mut harness, 1);
        held.write("I'll look at your plan first.");
        held.end(call(
            "read",
            serde_json::json!({ "path": "Notes/Garden plan.md" }),
        ));
        asked(&mut harness, 2);
        held.write("Your plan has two beds, so start with the one by the fence.");
        let rest = |harness: &mut Ui| {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(20));
                harness.run_steps(2);
            }
        };
        rest(&mut harness);
        save(&mut harness, "chat-pending-stop", theme);
        write(&mut harness, CHAT_BOX, "Only vegetables, please.");
        rest(&mut harness);
        save(&mut harness, "chat-pending-send", theme);
        support::press(&mut harness, Key::Enter);
        rest(&mut harness);
        write(
            &mut harness,
            CHAT_BOX,
            "And tell me which of them need water every day, because I'm away from \
             Thursday to Sunday and nobody else can look after the garden then.",
        );
        support::press(&mut harness, Key::Enter);
        rest(&mut harness);
        save(&mut harness, "chat-pending-two", theme);
        harness.set_size(egui::vec2(560.0, 720.0));
        rest(&mut harness);
        save(&mut harness, "chat-pending-narrow", theme);
        write(&mut harness, CHAT_BOX, "Never mind the roses.");
        rest(&mut harness);
        save(&mut harness, "chat-pending-narrow-text", theme);
    }
}

/// Chat's message box at each access level, then with its menu open.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn the_access_levels_render_in_light_and_dark() {
    use app_core::{AccessLevel, CapabilityChoice};
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        support::kit::open_page(&mut harness, "Chat");
        for (level, name) in [
            (AccessLevel::Ask, "ask"),
            (AccessLevel::Auto, "auto"),
            (AccessLevel::Full, "full"),
        ] {
            harness
                .state_mut()
                .app_mut()
                .choose_orb_capability(support::orbs::DEFAULT_ORB, &CapabilityChoice::Access(level))
                .unwrap();
            harness.run_steps(40);
            save(&mut harness, &format!("chat-access-{name}"), theme);
        }
        harness
            .get_by_role_and_label(Role::ComboBox, "Access")
            .click();
        harness.run_steps(40);
        save(&mut harness, "chat-access-menu", theme);
    }
}

/// Chat's model popup with every level of Claude Sonnet 5.6, set to Extra
/// high, then the Orb panel's menu.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn the_levels_of_a_model_render_in_light_dark_and_french() {
    use app_core::{AiEffortLevel, AiOrbChanges, LanguageChoice};
    for (theme, language) in [
        (Theme::Light, LanguageChoice::En),
        (Theme::Dark, LanguageChoice::En),
        (Theme::Light, LanguageChoice::Fr),
        (Theme::Light, LanguageChoice::Es),
    ] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        let app = harness.state_mut().app_mut();
        app.set_language(language);
        let claude = app
            .save_ai_provider(app_core::AiProviderInput {
                name: "Anthropic".into(),
                kind: "anthropic".into(),
                model: "claude-sonnet-5-6".into(),
                enabled: true,
                key: Some("sk-ant-test".into()),
                ..Default::default()
            })
            .unwrap();
        let changes = AiOrbChanges {
            title: None,
            instructions: None,
            avatar: None,
            color: None,
            provider: Some(claude),
            model: Some("claude-sonnet-5-6".into()),
            effort: None,
            tools: None,
            triggers: None,
        };
        let id = support::orbs::DEFAULT_ORB;
        app.update_orb(id, changes, "").unwrap();
        app.set_orb_level(id, Some(AiEffortLevel::ExtraHigh), "")
            .unwrap();
        support::kit::open_page(&mut harness, "Chat");
        harness.run_steps(40);
        let model = match language {
            LanguageChoice::Fr => "Modèle",
            LanguageChoice::Es => "Modelo",
            _ => "Model",
        };
        harness.get_by_role_and_label(Role::ComboBox, model).click();
        harness.run_steps(40);
        save(&mut harness, &format!("chat-levels-{model}"), theme);
    }
}

/// A chat whose run works on another device, wide and narrow, then a run's
/// own page on this one and on another.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn places_over_a_conversation_render_in_light_and_dark() {
    use crate::chat_pending::{AWAY, HERE, away, away_place};
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        let here = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8a";
        let (path, text) = support::orbs::record(
            here,
            "Tidy the garden",
            "succeeded",
            false,
            &support::orbs::days_ago(1),
        );
        for (path, text) in away().into_iter().chain([(path, text)]) {
            stage.write(&path, &text);
        }
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        harness
            .state_mut()
            .app_mut()
            .set_orb_places(vec![away_place()]);
        harness
            .state_mut()
            .app_mut()
            .set_device_id(Some(HERE.to_owned()));
        support::kit::open_page(&mut harness, "Chat");
        harness.run_steps(40);
        save(&mut harness, "chat-away", theme);
        harness.set_size(egui::vec2(560.0, 720.0));
        harness.run_steps(40);
        save(&mut harness, "chat-away-narrow", theme);
        harness.set_size(egui::vec2(1280.0, 800.0));
        for (name, run) in [("run-page-away", AWAY), ("run-page-here", here)] {
            harness.state_mut().app_mut().open_ai_run(
                support::orbs::DEFAULT_ORB,
                Some(&app_core::RunRef {
                    run: run.to_owned(),
                    chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
                    title: "Tidy the garden".to_owned(),
                }),
                false,
            );
            harness.run_steps(40);
            save(&mut harness, name, theme);
        }
    }
}

/// The message box and a sent message with files, for the look of what
/// attaching and `@` draw.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn files_in_chat_render_in_light_and_dark() {
    use support::orbs::{CHAT_BOX, DEFAULT_ORB, say, scripted, write};
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        stage.write("Notes/Garden plan.md", "Beds.\n");
        stage.write("Notes/Garden budget.md", "Seeds.\n");
        stage.write("Photos/Garden.png", "x");
        stage.write("Projects/Kitchen/Garden measurements 2026.pdf", "%PDF-1.4");
        stage.write(
            "Tasks/Water the garden.md",
            "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: task\ntitle: Water the garden\n---\n",
        );
        let outside = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = outside.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let photo = file("Back garden.png", &landscape(1200, 800));
        let report = file("Soil report from the lab, spring 2026.pdf", b"%PDF-1.4");
        let Scene {
            mut harness,
            folder,
            ..
        } = stage.draw(Draw::Window { theme, gpu: true });
        let answer = "Plant the tomatoes along the south fence, where the soil drains best.";
        let app = harness.state_mut().app_mut();
        app.set_ai_client(scripted(move |_| say(answer)));
        support::kit::open_page(&mut harness, "Chat");
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Form, CHAT_BOX)
                .is_some()
        });
        let pictures = |harness: &mut Ui| {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(20));
                harness.run_steps(2);
            }
        };
        let attach = |harness: &mut Ui, path: &Path| {
            let app = harness.state_mut().app_mut();
            app.attach_file("chat", DEFAULT_ORB, path).unwrap();
        };
        save(&mut harness, "chat-files-empty", theme);

        harness.input_mut().hovered_files = vec![egui::HoveredFile::default()];
        let form = harness.get_by_role_and_label(Role::Form, CHAT_BOX).rect();
        harness.hover_at(form.center_top() - egui::vec2(0.0, 150.0));
        harness.run_steps(30);
        save(&mut harness, "chat-files-drop", theme);
        harness.input_mut().hovered_files.clear();

        attach(&mut harness, &photo);
        attach(&mut harness, &report);
        write(&mut harness, CHAT_BOX, "Where should the tomatoes go? See ");
        pictures(&mut harness);
        save(&mut harness, "chat-files-two", theme);

        write(&mut harness, CHAT_BOX, "@gard");
        pictures(&mut harness);
        save(&mut harness, "chat-files-at", theme);
        support::press(&mut harness, Key::Enter);
        save(&mut harness, "chat-files-mention", theme);

        support::press(&mut harness, Key::Enter);
        wait_until(&mut harness, |harness| {
            harness.query_by_label(answer).is_some()
        });
        pictures(&mut harness);
        save(&mut harness, "chat-files-sent", theme);

        let sent = support::orbs::texts(&harness);
        assert!(sent.iter().any(|text| text.starts_with("Back garden")));
        let copies = std::fs::read_dir(folder.join("Chats")).unwrap();
        let copy = copies
            .map(|chat| chat.unwrap().path().join("files"))
            .find(|files| files.is_dir())
            .unwrap();
        for file in std::fs::read_dir(copy).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|end| end == "pdf") {
                std::fs::remove_file(path).unwrap();
            }
        }
        wait_until(&mut harness, |harness| {
            let texts = support::orbs::texts(harness);
            texts.iter().any(|text| text.ends_with(", Missing"))
        });
        save(&mut harness, "chat-files-missing", theme);

        support::kit::open_page(&mut harness, "Chat");
        harness
            .get_by_role_and_label(Role::Button, "New chat")
            .click();
        settle(&mut harness);
        attach(&mut harness, &photo);
        attach(&mut harness, &report);
        for at in 1..=8 {
            let kinds = ["md", "csv", "docx", "zip"];
            let name = format!("Measurements {at}.{}", kinds[at % kinds.len()]);
            attach(&mut harness, &file(&name, name.as_bytes()));
        }
        pictures(&mut harness);
        save(&mut harness, "chat-files-ten", theme);

        let long = "Everything we measured in the back garden with the neighbours, May to \
                    September 2026, with the lab's notes on soil and water.pdf";
        for (name, size) in [("narrow", (640.0, 420.0)), ("side", (1280.0, 800.0))] {
            let page = harness
                .state()
                .app()
                .active_tab()
                .and_then(|tab| tab.page_id().map(str::to_owned));
            harness.set_size(egui::vec2(size.0, size.1));
            settle(&mut harness);
            if name == "side" {
                let app = harness.state_mut().app_mut();
                app.open_page_in_side_panel(page.as_deref().unwrap());
                let tab = app.active_tab().unwrap().id();
                app.close_tab(tab);
            }
            settle(&mut harness);
            pictures(&mut harness);
            if name == "narrow" {
                harness
                    .get_by_role_and_label(Role::Button, "New chat")
                    .click();
                settle(&mut harness);
            }
            attach(&mut harness, &photo);
            attach(&mut harness, &file(long, b"1"));
            write(&mut harness, CHAT_BOX, "Compare it with @gard");
            pictures(&mut harness);
            save(&mut harness, &format!("chat-files-{name}-at"), theme);
            support::press(&mut harness, Key::Enter);
            support::press(&mut harness, Key::Enter);
            pictures(&mut harness);
            save(&mut harness, &format!("chat-files-{name}"), theme);
        }
    }
}

/// The Tasks page in a narrow window, with and without a task open, a
/// notice, and Settings' Sync section signed out.
#[test]
#[ignore = "draws PNG files through wgpu; see the module docs"]
fn narrow_tasks_a_notice_and_sync_signed_out_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = render("tasks-page", theme)
        else {
            return;
        };
        for (id, name, due) in [
            (
                "d",
                "Write alt text for the catalogue photos",
                "due: 2030-01-02\n",
            ),
            ("e", "Order compost", ""),
            ("f", "Prune the roses", "due: someday\n"),
            ("g", "Sharpen the shears", ""),
            ("h", "Clean the greenhouse", ""),
            ("j", "Label the seed trays", ""),
        ] {
            let text = support::files::task(
                id,
                &format!("status: todo\npriority: high\nassignee: Theo\n{due}"),
                "",
            );
            std::fs::write(folder.join(format!("tasks/{name}.md")), text).unwrap();
        }
        open_rail_page(&mut harness, "Tasks", Role::ListBox, "Views");
        harness
            .get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "All")
            .click();
        harness.set_size(egui::vec2(680.0, 760.0));
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::ListBoxOption, "Prune the roses")
                .is_some()
        });
        save(&mut harness, "narrow-tasks-list", theme);
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Prune the roses")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::TextInput, "Title")
                .is_some()
        });
        settle(&mut harness);
        save(&mut harness, "narrow-tasks-details", theme);
        for (name, language) in [
            ("fr", app_core::LanguageChoice::Fr),
            ("es", app_core::LanguageChoice::Es),
            ("en", app_core::LanguageChoice::En),
        ] {
            harness.state_mut().app_mut().set_language(language);
            for _ in 0..3 {
                settle(&mut harness);
            }
            save(&mut harness, &format!("task-problem-{name}"), theme);
        }

        harness.set_size(SIZE.into());
        let app = harness.state_mut().app_mut();
        app.trash("tasks/Order compost.md");
        settle(&mut harness);
        save(&mut harness, "notice", theme);
        harness.state_mut().app_mut().dismiss_notice();
        harness
            .state_mut()
            .app_mut()
            .open_settings_at(app_core::settings_section::SYNC);
        settle(&mut harness);
        save(&mut harness, "sync-signed-out", theme);
    }
}

/// Links in a task's description, at rest and while you edit it.
#[test]
#[ignore = "draws PNGs into NOURA_RENDERS"]
fn links_in_a_tasks_description_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = render("tasks-page", theme)
        else {
            return;
        };
        let text = support::files::task(
            "d",
            "status: todo\npriority: high\n",
            "Follow [[Garden]] and [[projects/Garden/Garden|the garden plan]] before the frost.\n\
             Compare with [[Last winter]].\n",
        );
        std::fs::write(folder.join("tasks/Prune the roses.md"), text).unwrap();
        open_rail_page(&mut harness, "Tasks", Role::ListBox, "Views");
        harness
            .get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "All")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::ListBoxOption, "Prune the roses")
                .is_some()
        });
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Prune the roses")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Link, "Last winter")
                .is_some()
        });
        settle(&mut harness);
        save(&mut harness, "task-links", theme);
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Description")
            .focus();
        settle(&mut harness);
        save(&mut harness, "task-links-editing", theme);
    }
}

/// The project board in a window 1200 points wide with the sidebar and
/// the side panel open, in each language.
#[test]
#[ignore = "draws PNGs into NOURA_RENDERS"]
fn a_projects_header_beside_the_side_panel_renders() {
    use app_core::LanguageChoice as Language;
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Scene { mut harness, .. }) = render("projects-board", theme) else {
            return;
        };
        harness
            .get_by_role_and_label(Role::Button, "Show side panel")
            .click();
        harness.set_size(egui::vec2(1200.0, 640.0));
        for (name, language) in [
            ("en", Language::En),
            ("fr", Language::Fr),
            ("es", Language::Es),
        ] {
            harness.state_mut().app_mut().set_language(language);
            for _ in 0..3 {
                settle(&mut harness);
            }
            // Over the board, so its scroll bar shows.
            harness.hover_at(egui::pos2(600.0, 200.0));
            harness.run_steps(20);
            save(&mut harness, &format!("project-header-{name}"), theme);
            let more = match language {
                Language::Fr => "Plus",
                Language::Es => "Más",
                _ => "More",
            };
            harness.get_by_role_and_label(Role::Button, more).click();
            settle(&mut harness);
            save(&mut harness, &format!("project-more-{name}"), theme);
            harness.key_press(egui::Key::Escape);
            settle(&mut harness);
        }
    }
}

/// Where a stopped run waits and where it only counts, a run a schedule
/// started, a model that isn't running, and a note's toolbar beside the
/// side panel.
#[test]
#[ignore = "draws PNGs into NOURA_RENDERS"]
fn what_waits_where_renders() {
    use app_core::LanguageChoice as Language;
    for (name, theme, language, width) in [
        ("en", Theme::Light, Language::En, 1200.0),
        ("en", Theme::Dark, Language::En, 1200.0),
        ("fr", Theme::Light, Language::Fr, 1200.0),
        ("narrow", Theme::Light, Language::En, 620.0),
    ] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        stage.write(
            "Projects/Plants/Plants.md",
            "---\nid: project_01jd8x3k9q2m7v4c6b1n0p5r8g\ntype: project\nstatus: active\n---\nGrow.\n",
        );
        stage.write(
            crate::waiting::SECRET,
            "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe safe's code.\n",
        );
        stage.write("Notes/Garden plan.md", "Beds by the fence.\n");
        let folder = stage.folder().to_owned();
        let stage = stage.on_launch(|app| {
            app.set_ai_client(std::sync::Arc::new(crate::waiting::Script));
        });
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        let draw = |harness: &mut Ui, screen: &str| {
            harness.state_mut().app_mut().set_language(language);
            harness.set_size(egui::vec2(width, 720.0));
            for _ in 0..3 {
                settle(harness);
            }
            leave(harness);
            save(harness, &format!("{screen}-{name}"), theme);
            harness.set_size(egui::Vec2::from(SIZE));
            harness.state_mut().app_mut().set_language(Language::En);
            settle(harness);
        };
        for orb in ["Meetings", "Research", "Books"] {
            harness.state_mut().app_mut().create_orb(orb).unwrap();
        }
        let path = folder.join("Orbs/Research/Research.md");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace("reads: []", "reads:\n- '[[Plants]]'")).unwrap();
        harness.state_mut().app_mut().rescan();
        settle(&mut harness);
        crate::waiting::deny_three_times(&mut harness);
        support::kit::open_orb(&mut harness, "Research, Waiting for you");
        support::kit::open_orb(&mut harness, "Meetings");
        draw(&mut harness, "orb-beside-it");
        support::kit::open_orb(&mut harness, "Research, Waiting for you");
        draw(&mut harness, "orb-that-waits");
        crate::waiting::run_books_on_schedule(&mut harness, &folder);
        draw(&mut harness, "orb-on-a-schedule");
        support::kit::open_orb(&mut harness, "Research, Waiting for you");
        for provider in harness.state().app().ai_providers() {
            harness
                .state_mut()
                .app_mut()
                .remove_ai_provider(&provider.id)
                .unwrap();
        }
        draw(&mut harness, "orb-without-a-provider");

        harness
            .state_mut()
            .app_mut()
            .save_ai_provider(app_core::AiProviderInput {
                id: None,
                name: "Ollama".into(),
                kind: "ollama".into(),
                model: "llama3".into(),
                endpoint: None,
                enabled: true,
                key: None,
                context_window: None,
                shown_models: None,
                hidden_models: None,
            })
            .unwrap();
        harness
            .state_mut()
            .app_mut()
            .set_ai_client(std::sync::Arc::new(crate::ai::Stopped::default()));
        support::kit::open_page(&mut harness, "Chat");
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Form, support::orbs::CHAT_BOX)
                .is_some()
        });
        draw(&mut harness, "new-chat");
        support::orbs::write(
            &mut harness,
            support::orbs::CHAT_BOX,
            "When do beans sprout?",
        );
        support::press(&mut harness, Key::Enter);
        wait_until(&mut harness, |harness| {
            harness
                .query_by_label_contains("isn't running on this computer")
                .is_some()
        });
        draw(&mut harness, "model-not-running");

        harness
            .state_mut()
            .app_mut()
            .open_file("Notes/Garden plan.md", app_core::OpenAs::Kept);
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Show side panel")
            .click();
        settle(&mut harness);
        draw(&mut harness, "note-beside-the-side-panel");
    }
}

/// Tasks with and without a task selected, a checked task's notice, a new
/// event, the questions before a delete, a week's times and a month's
/// expanded week, in light and dark, then in a narrow window and French.
#[test]
#[ignore = "needs a GPU or a software Vulkan driver"]
fn repeating_tasks_render() {
    use app_core::LanguageChoice;

    const LOG: &str = "repeat_log:\n- 2026-11-30 done 2026-11-30T14:00:00Z\n\
                       - 2026-12-07 skipped 2026-12-07T14:00:00Z\n\
                       - 2026-12-14 done 2026-12-14T14:00:00Z\n";
    let looks = [
        ("en", Theme::Light, LanguageChoice::En),
        ("en", Theme::Dark, LanguageChoice::En),
        ("fr", Theme::Light, LanguageChoice::Fr),
        ("fr", Theme::Dark, LanguageChoice::Fr),
        ("es", Theme::Light, LanguageChoice::Es),
        ("es", Theme::Dark, LanguageChoice::Es),
    ];
    for (code, theme, language) in looks {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = render("tasks-page", theme)
        else {
            return;
        };
        let today = harness.state().app().today();
        let task = |name: &str, last: char, more: &str| {
            let text = format!(
                "---\nid: task_01jbcdefghjkmnpqrstvwxyzr{last}\ntype: task\nstatus: todo\n\
                 priority: medium\ndue: {today}\n{more}created: 2026-10-01T10:00:00Z\n\
                 updated: 2026-10-01T10:00:00Z\n---\n- [ ] Kitchen\n- [ ] Hall\n"
            );
            std::fs::write(folder.join(format!("tasks/{name}.md")), text).unwrap();
        };
        task("Call the vet", '1', "");
        task(
            "Clean the filters",
            '2',
            &format!("repeat: FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH;COUNT=8\n{LOG}"),
        );
        task(
            "Pay the rent",
            '3',
            &format!("repeat: FREQ=MONTHLY;BYMONTHDAY={}\n", today.day()),
        );
        task("Read the meter", '4', "repeat: every blue moon\n");
        harness
            .get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "All")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::ListBoxOption, "Read the meter")
                .is_some()
        });
        harness.state_mut().app_mut().set_language(language);
        settle(&mut harness);
        let pick = |harness: &mut Ui, title: &str| {
            harness
                .get_by_role_and_label(Role::ListBoxOption, title)
                .click();
            settle(harness);
        };
        let shot = |harness: &mut Ui, name: &str| {
            idle(harness);
            save(harness, &format!("repeat-{code}-{name}"), theme);
        };
        let words = app_core::i18n::Lang::from_code(code).unwrap();
        let repeat = words.pick("Repeat", "Répéter", "Repetir");
        let more = words.pick("More", "Plus", "Más");
        let custom = words.pick("Custom", "Personnalisé", "Personalizado");
        let past = words.pick("Done", "Terminé", "Hecho");

        pick(&mut harness, "Call the vet");
        shot(&mut harness, "1-none");
        open_picker(&mut harness, repeat);
        shot(&mut harness, "2-picker");
        harness.key_press(Key::Escape);
        settle(&mut harness);

        pick(&mut harness, "Clean the filters");
        shot(&mut harness, "3-repeats");
        open_picker(&mut harness, past);
        shot(&mut harness, "5-past");
        open_picker(&mut harness, past);
        open_picker(&mut harness, repeat);
        harness
            .get_by_role_and_label(Role::MenuItemRadio, custom)
            .click();
        settle(&mut harness);
        shot(&mut harness, "4-custom");

        pick(&mut harness, "Pay the rent");
        open_picker(&mut harness, repeat);
        harness
            .get_by_role_and_label(Role::MenuItemRadio, custom)
            .click();
        settle(&mut harness);
        shot(&mut harness, "6-month");
        harness
            .get_all_by_role_and_label(Role::Button, more)
            .last()
            .expect("the details have a menu")
            .click();
        settle(&mut harness);
        shot(&mut harness, "7-menu");
        harness.key_press(Key::Escape);
        settle(&mut harness);

        pick(&mut harness, "Read the meter");
        shot(&mut harness, "8-unreadable");

        harness
            .get_by_role_and_label(Role::CheckBox, "Clean the filters")
            .click();
        wait_until(&mut harness, |harness| {
            harness.state().app().notice().is_some()
        });
        shot(&mut harness, "9-done");
    }
}

/// Open the details' picker named `label`.
fn open_picker(harness: &mut Ui, label: &str) {
    harness
        .get_all_by_role(Role::Button)
        .find(|picker| {
            picker
                .accesskit_node()
                .label()
                .is_some_and(|name| name.starts_with(label))
        })
        .expect("the details show the picker")
        .click();
    settle(harness);
}

#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_planning_screens_render() {
    use app_core::LanguageChoice;

    let looks = [
        ("wide", Theme::Light, SIZE, LanguageChoice::En),
        ("wide", Theme::Dark, SIZE, LanguageChoice::En),
        ("narrow", Theme::Light, [820.0, 700.0], LanguageChoice::En),
        ("french", Theme::Light, SIZE, LanguageChoice::Fr),
    ];
    for (look, theme, size, language) in looks {
        let draw = |harness: &mut Ui, name: &str| {
            harness.set_size(egui::vec2(size[0], size[1]));
            harness.state_mut().app_mut().set_language(language);
            settle(harness);
            save(harness, &format!("planning-{look}-{name}"), theme);
            harness
                .state_mut()
                .app_mut()
                .set_language(LanguageChoice::En);
            harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
            settle(harness);
        };

        let Some(Scene { mut harness, .. }) = render("studio-plugins", theme) else {
            return;
        };
        open_rail_page(&mut harness, "Tasks", Role::ListBox, "Views");
        for view in ["Completed", "All"] {
            harness
                .get_by_role_and_label(Role::ListBox, "Views")
                .get_by_role_and_label(Role::ListBoxOption, view)
                .click();
            settle(&mut harness);
            draw(&mut harness, &format!("tasks-{}", view.to_lowercase()));
        }
        harness
            .get_all_by_role(Role::CheckBox)
            .next()
            .expect("a task shows")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Button, "Undo")
                .is_some()
        });
        draw(&mut harness, "tasks-undo");

        open_rail_page(&mut harness, "Projects", Role::Group, "Task board");
        draw(&mut harness, "board");
        harness.get_by_role_and_label(Role::Button, "More").click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::MenuItem, "Delete project")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, "Delete this project?")
                .is_some()
        });
        draw(&mut harness, "board-delete");

        let Some(Scene { mut harness, .. }) = render("tasks-page", theme) else {
            return;
        };
        harness
            .get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "Completed")
            .click();
        settle(&mut harness);
        draw(&mut harness, "tasks-empty");

        let Some(Scene { mut harness, .. }) = render("studio-calendar", theme) else {
            return;
        };
        open_rail_page(&mut harness, "Calendar", Role::Grid, "Calendar");
        draw(&mut harness, "month");
        harness
            .get_by_role_and_label(Role::Button, "+5 more")
            .click();
        settle(&mut harness);
        draw(&mut harness, "month-expanded");
        harness
            .get_by_role_and_label(Role::ListBox, "Calendars")
            .get_by_role_and_label(Role::ListBoxOption, "Family")
            .click_secondary();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::MenuItem, "Delete")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, "Delete \u{201c}Family\u{201d}?")
                .is_some()
        });
        draw(&mut harness, "calendar-delete");
        harness.key_press(Key::Escape);
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::RadioButton, "Week")
            .click();
        settle(&mut harness);
        draw(&mut harness, "week");
        harness
            .get_by_role_and_label(Role::Button, "New event")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, "New event")
                .is_some()
        });
        settle(&mut harness);
        draw(&mut harness, "new-event");
    }
}

/// A new Orb's panel, before and after you say what it should do and give
/// it routines, in a wide and a narrow window.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn an_orbs_first_routine_renders() {
    use app_core::{AiOrbChanges, CapabilityChoice, LanguageChoice};
    for (theme, language, name) in [
        (Theme::Light, LanguageChoice::En, "en"),
        (Theme::Dark, LanguageChoice::En, "en"),
        (Theme::Light, LanguageChoice::Fr, "fr"),
    ] {
        let stage = scenes::Stage::workspace("Studio").platform(app_core::Platform::MacOs);
        let shipped = [support::plugins::CHAT, support::plugins::ORBS];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        harness.state_mut().app_mut().set_language(language);
        support::kit::open_page(&mut harness, "Orbs");
        let new = match language {
            LanguageChoice::Fr => "Nouvel Orb",
            _ => "New Orb",
        };
        let button = harness
            .query_all(
                egui_kittest::kittest::By::new()
                    .role(Role::Button)
                    .label(new),
            )
            .last();
        button.unwrap().click();
        harness.run_steps(20);
        save(&mut harness, &format!("orb-new-name-{name}"), theme);
        harness.key_press(egui::Key::Escape);
        harness.run_steps(10);
        let app = harness.state_mut().app_mut();
        let orb = app.create_orb("Morning brief").unwrap();
        harness.run_steps(40);
        if harness
            .query_by_role_and_label(Role::Complementary, "Morning brief")
            .is_none()
        {
            harness
                .get_by_role_and_label(Role::Button, "Morning brief")
                .click();
            harness.run_steps(40);
        }
        let add = match language {
            LanguageChoice::Fr => "Créer une routine",
            _ => "Create a routine",
        };
        harness.get_by_role_and_label(Role::Button, add).click();
        harness.run_steps(20);
        save(&mut harness, &format!("orb-new-menu-{name}"), theme);
        let first = harness.get_all_by_role(Role::MenuItem).next().unwrap();
        first.click();
        harness.run_steps(40);
        save(&mut harness, &format!("orb-new-missing-{name}"), theme);
        let changes = AiOrbChanges {
            title: None,
            instructions: Some(
                "Each morning, list the tasks due today and this week's meetings. Put what needs \
                 an answer first, with a link to each note.\n"
                    .to_owned(),
            ),
            avatar: None,
            color: None,
            provider: None,
            model: None,
            effort: None,
            tools: None,
            triggers: None,
        };
        let app = harness.state_mut().app_mut();
        app.update_orb(&orb.id, changes, &orb.revision).unwrap();
        for routine in ["every weekday at 8:00", "event transcription.finished"] {
            let routine = CapabilityChoice::AddRoutine(routine.to_owned());
            app.choose_orb_capability(&orb.id, &routine).unwrap();
        }
        harness.run_steps(40);
        harness.get_by_role_and_label(Role::Button, add).click();
        harness.run_steps(20);
        harness
            .get_all_by_role(Role::MenuItem)
            .last()
            .unwrap()
            .click();
        harness.run_steps(40);
        save(&mut harness, &format!("orb-routines-{name}"), theme);
        harness.set_size(egui::vec2(720.0, 640.0));
        harness.run_steps(40);
        save(&mut harness, &format!("orb-routines-narrow-{name}"), theme);
    }
}

/// An event while you drag it and its end in a week, and in a month, then
/// the notice for each way a drag ends.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn the_calendar_drags_render_in_light_and_dark() {
    use app_core::LanguageChoice;
    for (theme, language, name) in [
        (Theme::Light, LanguageChoice::En, ""),
        (Theme::Dark, LanguageChoice::En, ""),
        (Theme::Light, LanguageChoice::Fr, "-fr"),
    ] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = render("calendar-page", theme)
        else {
            return;
        };
        harness.state_mut().app_mut().set_language(language);
        settle(&mut harness);
        let shot = |harness: &mut Ui, screen: &str| {
            harness.run_steps(12);
            save(harness, &format!("drag-{screen}{name}"), theme);
        };
        // The day it's on may hold its name too, and a notice does.
        let entry = |harness: &Ui| {
            harness
                .query_all_by_label_contains("Dentist,")
                .map(|entry| entry.rect())
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap()
        };
        let drag = |harness: &mut Ui, from: egui::Pos2, by: egui::Vec2| {
            harness.hover_at(from);
            harness.run_steps(2);
            harness.drag_at(from);
            harness.run_steps(2);
            for step in [0.25, 0.5, 0.75, 1.0] {
                harness.hover_at(from + by * step);
                harness.run_steps(2);
            }
            from + by
        };
        let day = (entry(&harness).width() + 8.0).max(80.0);

        let from = entry(&harness).center();
        let at = drag(&mut harness, from, egui::vec2(day, 0.0));
        shot(&mut harness, "month");
        press_with(&mut harness, Modifiers::NONE, Key::Escape);
        harness.drop_at(at);
        settle(&mut harness);

        let week = match language {
            LanguageChoice::Fr => "Semaine",
            _ => "Week",
        };
        harness
            .get_by_role_and_label(Role::RadioButton, week)
            .click();
        settle(&mut harness);
        let from = entry(&harness).center();
        let at = drag(&mut harness, from, egui::vec2(day, 98.0));
        shot(&mut harness, "week");
        harness.drop_at(at);
        settle(&mut harness);
        shot(&mut harness, "moved");

        let from = entry(&harness).center_bottom() - egui::vec2(0.0, 2.0);
        let at = drag(&mut harness, from, egui::vec2(0.0, 56.0));
        shot(&mut harness, "end");
        assert!(harness.query_by_role(Role::Status).is_some(), "it drags");
        harness.drop_at(at);
        settle(&mut harness);
        shot(&mut harness, "changed");

        let events = folder.join("Events");
        let from = entry(&harness).center();
        let at = drag(&mut harness, from, egui::vec2(0.0, -56.0));
        support::read_only(&events, true);
        harness.drop_at(at);
        settle(&mut harness);
        support::read_only(&events, false);
        shot(&mut harness, "not-moved");

        let at = drag(&mut harness, from, egui::vec2(0.0, -56.0));
        let path = events.join("Dentist.md");
        let theirs = std::fs::read_to_string(&path).unwrap();
        let theirs = theirs.replacen("T11:", "T10:", 1);
        std::fs::write(&path, theirs).unwrap();
        harness.drop_at(at);
        settle(&mut harness);
        shot(&mut harness, "changed-elsewhere");
    }
}

/// Notices on the pages whose controls they used to cover, the restart an
/// update waits for with one, and the one for text another app changed.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn the_notices_render_in_light_and_dark() {
    use app_core::LanguageChoice;
    for (theme, language, name) in [
        (Theme::Light, LanguageChoice::En, ""),
        (Theme::Dark, LanguageChoice::En, ""),
        (Theme::Light, LanguageChoice::Fr, "-fr"),
    ] {
        let stage = scenes::Stage::workspace("Studio")
            .platform(app_core::Platform::MacOs)
            .now("2026-10-21T15:00:00Z");
        for note in ["Plan", "Ideas", "Budget", "Trip", "Recipes", "Garden"] {
            let text = format!("# {note}\n\n{}", "Water the beds.\n\n".repeat(40));
            stage.write(&format!("{note}.md"), &text);
        }
        let vet = support::files::task("b", "status: todo\ndue: 2026-10-21\n", "Notes.\n");
        stage.write("tasks/Call the vet.md", &vet);
        let stamps = support::files::task("d", "status: todo\ndue: 2026-10-21\n", "");
        stage.write("tasks/Buy stamps.md", &stamps);
        let seeds = support::files::task("c", "status: todo\n", "Beans.\n");
        stage.write("tasks/Order seeds.md", &seeds);
        stage.write("Old/Menu.md", "Soup.\n");
        let work = "---\nid: calendar_01jbcdefghjkmnpqrstvwxyz1c\ntype: calendar\n\
            color: green\n---\n";
        stage.write("Calendars/Work.md", work);
        let dentist = "---\nid: event_01jbcdefghjkmnpqrstvwxyz1a\ntype: event\n\
            calendar: calendar_01jbcdefghjkmnpqrstvwxyz1c\n\
            start: 2026-10-22T14:00:00Z\nend: 2026-10-22T15:00:00Z\n---\n";
        stage.write("Events/Dentist.md", dentist);
        let shipped = [
            support::plugins::TASKS,
            support::plugins::CALENDAR,
            support::plugins::CHAT,
        ];
        if stage.install(&shipped, true).is_none() {
            return;
        }
        support::set_up_provider(stage.app_data());
        let Scene {
            mut harness,
            folder,
            system,
            ..
        } = stage.draw(Draw::Window { theme, gpu: true });
        system
            .trash_works
            .store(true, std::sync::atomic::Ordering::SeqCst);
        harness.state_mut().app_mut().set_language(language);
        settle(&mut harness);
        let shot = |harness: &mut Ui, screen: &str| {
            harness.run_steps(12);
            save(harness, &format!("notice-{screen}{name}"), theme);
        };
        let open = |harness: &mut Ui, page: &str| {
            let app = harness.state_mut().app_mut();
            app.open_page(page, app_core::OpenAs::Preview);
            settle(harness);
        };

        open(&mut harness, "plugin:chat:chat");
        shot(&mut harness, "chat-none");
        harness.state_mut().app_mut().trash("Plan.md");
        shot(&mut harness, "chat");
        harness.set_size(egui::vec2(720.0, 640.0));
        shot(&mut harness, "chat-narrow");
        harness.set_size(egui::vec2(SIZE[0], SIZE[1]));

        open(&mut harness, "plugin:calendar:calendar");
        harness.state_mut().app_mut().trash("Budget.md");
        shot(&mut harness, "calendar");

        let app = harness.state_mut().app_mut();
        app.open_file("Ideas.md", app_core::OpenAs::Preview);
        settle(&mut harness);
        system
            .trash_works
            .store(false, std::sync::atomic::Ordering::SeqCst);
        harness.state_mut().app_mut().trash("Trip.md");
        shot(&mut harness, "note");
        crate::updates::offer_restart(harness.state_mut().app_mut(), "0.8.1");
        step_until(&mut harness, |harness| {
            harness.state().app().updates().offers_restart()
        });
        shot(&mut harness, "restart");
        harness.state_mut().app_mut().dismiss_notice();
        harness.state_mut().app_mut().hide_update_offer();

        // What keeps Undo from bringing a file back.
        let undone = |harness: &mut Ui, path: &str, meanwhile: &dyn Fn(), screen: &str| {
            harness.state_mut().app_mut().trash(path);
            settle(harness);
            meanwhile();
            harness.state_mut().app_mut().undo_notice();
            settle(harness);
            shot(harness, screen);
            harness.state_mut().app_mut().dismiss_notice();
        };
        let taken = || std::fs::write(folder.join("Garden.md"), "Theirs.\n").unwrap();
        undone(&mut harness, "Garden.md", &taken, "undo-name-taken");
        let back = || std::fs::write(folder.join("Seeds.md"), &seeds).unwrap();
        undone(
            &mut harness,
            "tasks/Order seeds.md",
            &back,
            "undo-already-back",
        );
        let gone = || {
            std::fs::remove_dir_all(folder.join("Old")).unwrap();
            std::fs::write(folder.join("Old"), "A file.\n").unwrap();
        };
        undone(&mut harness, "Old/Menu.md", &gone, "undo-failed");

        // An event that couldn't save your text, once it closed.
        let read_only = |path: &str, on: bool| {
            let path = folder.join(path);
            let mut permissions = std::fs::metadata(&path).unwrap().permissions();
            permissions.set_readonly(on);
            std::fs::set_permissions(&path, permissions).unwrap();
        };
        let type_in_body = |harness: &mut Ui| {
            harness
                .query_all_by_role(Role::MultilineTextInput)
                .next()
                .unwrap()
                .click();
            settle(harness);
            harness.event(egui::Event::Text("Bring the forms.".to_owned()));
            settle(harness);
        };
        open(&mut harness, "plugin:calendar:calendar");
        let click = |harness: &mut Ui, pos: egui::Pos2| {
            harness.event(egui::Event::PointerMoved(pos));
            harness.step();
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
                harness.step();
            }
            settle(harness);
        };
        // The day it's on may hold its name too.
        let entries = harness.query_all_by_label_contains("Dentist");
        let entry = entries
            .map(|entry| entry.rect())
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .unwrap();
        click(&mut harness, entry.center());
        step_until(&mut harness, |harness| {
            let event = harness.query_by_role_and_label(Role::Dialog, "Dentist");
            event.is_some()
        });
        type_in_body(&mut harness);
        read_only("Events", true);
        // The header's empty middle, which closes the event.
        click(&mut harness, egui::pos2(600.0, 60.0));
        shot(&mut harness, "calendar-not-saved");
        read_only("Events", false);

        // Another app changes the task while your text is on its way.
        const TASKS: &str = "plugin:tasks:tasks";
        open(&mut harness, TASKS);
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Call the vet")
            .click();
        settle(&mut harness);
        let field = (Role::MultilineTextInput, "Description");
        support::kit::type_while_held(&mut harness, TASKS, field, "Ask about the shots.");
        let path = folder.join("tasks/Call the vet.md");
        let theirs = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, theirs.replace("Notes.", "Moved to Friday.")).unwrap();
        harness.state().app().pause_plugin_for_testing(TASKS, false);
        step_until(&mut harness, |harness| {
            harness.state().app().notice().is_some()
        });
        shot(&mut harness, "text-not-saved");
        harness.set_size(egui::vec2(640.0, 420.0));
        shot(&mut harness, "text-not-saved-narrow");
        harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
        harness.state_mut().app_mut().dismiss_notice();
        settle(&mut harness);

        // A task that couldn't, once you select another.
        type_in_body(&mut harness);
        read_only("tasks", true);
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Buy stamps")
            .click();
        settle(&mut harness);
        shot(&mut harness, "tasks-not-saved");
        read_only("tasks", false);
        harness.state_mut().app_mut().dismiss_notice();
        settle(&mut harness);

        // Settings in the smallest window, above the notice.
        harness.set_size(egui::vec2(640.0, 420.0));
        harness.state_mut().app_mut().open_settings_at("ai");
        settle(&mut harness);
        harness.state_mut().app_mut().trash("Recipes.md");
        settle(&mut harness);
        shot(&mut harness, "settings-narrow");
        harness.state_mut().app_mut().close_settings();
        harness.state_mut().app_mut().dismiss_notice();
        harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
        settle(&mut harness);

        // A plugin that is stuck as you quit.
        open(&mut harness, TASKS);
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Buy stamps")
            .click();
        settle(&mut harness);
        type_in_body(&mut harness);
        harness.state().app().pause_plugin_for_testing(TASKS, true);
        harness.state_mut().app_mut().request_quit();
        step_until(&mut harness, |harness| {
            harness.state().app().notice_text().is_some()
        });
        shot(&mut harness, "plugin-stuck");
        harness.state().app().pause_plugin_for_testing(TASKS, false);
    }
}

/// The windows of an event, a new one, one of several days and a task, an
/// event's own page, Calendar's sidebar, a project and a task's priority,
/// in light and dark, then in French and a narrow window.
#[test]
#[ignore = "draws PNG files with a GPU, to look at"]
fn the_simpler_planning_renders() {
    use app_core::LanguageChoice;
    for (look, theme, language, size) in [
        ("light", Theme::Light, LanguageChoice::En, SIZE),
        ("dark", Theme::Dark, LanguageChoice::En, SIZE),
        ("french", Theme::Light, LanguageChoice::Fr, SIZE),
        ("narrow", Theme::Light, LanguageChoice::Fr, [820.0, 700.0]),
    ] {
        if std::env::var("NOURA_LOOK").is_ok_and(|only| !only.split(',').any(|one| one == look)) {
            continue;
        }
        let shot = |harness: &mut Ui, screen: &str| {
            harness.set_size(egui::vec2(size[0], size[1]));
            settle(harness);
            harness.run_steps(12);
            let image = harness.render().expect("the window renders");
            write_png(&image, &format!("simpler-{screen}-{look}"));
            harness.set_size(egui::vec2(SIZE[0], SIZE[1]));
            settle(harness);
        };
        let turn = |harness: &mut Ui, role: Role, ready: &str| {
            harness.state_mut().app_mut().set_language(language);
            wait_until(harness, |harness| {
                harness.query_by_role_and_label(role, ready).is_some()
            });
            settle(harness);
        };
        let words = |en: &'static str, fr: &'static str| match language {
            LanguageChoice::Fr => fr,
            _ => en,
        };

        let Some(Scene { mut harness, .. }) = render("calendar-page", theme) else {
            return;
        };
        turn(&mut harness, Role::RadioButton, words("Week", "Semaine"));
        harness
            .get_by_role_and_label(Role::RadioButton, words("Week", "Semaine"))
            .click();
        settle(&mut harness);
        shot(&mut harness, "calendar");
        for (entry, screen) in [
            ("Dentist,", "event"),
            ("Standup,", "task"),
            ("Sync,", "meeting"),
        ] {
            let found = harness
                .query_all_by_label_contains(entry)
                .map(|entry| entry.rect())
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap();
            harness.hover_at(found.center());
            harness.run_steps(2);
            harness.drag_at(found.center());
            harness.run_steps(1);
            harness.drop_at(found.center());
            settle(&mut harness);
            shot(&mut harness, screen);
            if screen == "event" {
                harness
                    .get_by_role_and_label(Role::Button, words("Calendar", "Calendrier"))
                    .click();
                settle(&mut harness);
                shot(&mut harness, "event-calendars");
                press_with(&mut harness, Modifiers::NONE, Key::Escape);
            }
            press_with(&mut harness, Modifiers::NONE, Key::Escape);
            settle(&mut harness);
        }
        harness
            .get_by_role_and_label(Role::Button, words("New event", "Nouvel événement"))
            .click();
        settle(&mut harness);
        shot(&mut harness, "new-event");
        harness
            .get_by_role_and_label(Role::CheckBox, words("All day", "Toute la journée"))
            .click();
        settle(&mut harness);
        shot(&mut harness, "all-day");

        let Some(Scene { mut harness, .. }) = render("projects-board", theme) else {
            return;
        };
        turn(&mut harness, Role::Button, words("Status", "Statut"));
        shot(&mut harness, "project");
        harness
            .get_by_role_and_label(Role::Button, words("New project", "Nouveau projet"))
            .click();
        settle(&mut harness);
        shot(&mut harness, "new-project");
        press_with(&mut harness, Modifiers::NONE, Key::Escape);
        harness
            .get_by_role_and_label(Role::Button, words("Status", "Statut"))
            .click();
        settle(&mut harness);
        shot(&mut harness, "project-statuses");

        let Some(Scene { mut harness, .. }) = render("tasks-page", theme) else {
            return;
        };
        turn(&mut harness, Role::ListBox, words("Views", "Vues"));
        harness
            .get_by_role_and_label(Role::ListBox, words("Views", "Vues"))
            .get_by_role_and_label(Role::ListBoxOption, words("All", "Toutes"))
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
            .click();
        settle(&mut harness);
        shot(&mut harness, "tasks");
    }
}
