//! Regression tests for text alignment, narrow (640 px) layouts, and FR/ES
//! labels.

use app_core::{LanguageChoice, settings_section};
use egui::{Event, Key, Modifiers, Rect, Shape, accesskit::Role, vec2};
use egui_kittest::kittest::{By, NodeT, Queryable};

use crate::support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::{Ui, open_page},
    plugins::{CALENDAR, GRAPH, ORBS, PROJECTS, TASKS},
    scenes::{Draw, Stage},
    settle, wait_until,
};

fn text_shapes(harness: &Ui) -> Vec<(String, Rect, bool)> {
    fn collect(shape: &Shape, out: &mut Vec<(String, Rect, bool)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
            Shape::Text(text) => {
                let rect = Rect::from_min_size(text.pos, text.galley.size());
                out.push((text.galley.job.text.clone(), rect, text.galley.elided));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        collect(&clipped.shape, &mut out);
    }
    out
}

fn find_text_rect(harness: &Ui, needle: &str) -> Option<(String, Rect, bool)> {
    text_shapes(harness)
        .into_iter()
        .find(|(text, _, _)| text.contains(needle))
}

#[test]
fn search_settings_and_find_in_pdf_are_vertically_centered() {
    // 1. Settings search input
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(app_core::Platform::current()),
    );
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(settings_section::GENERAL);
    settle(&mut harness);

    let field_rect = harness
        .get_by_role_and_label(Role::TextInput, "Search settings")
        .rect();
    let (_, text_rect, _) =
        find_text_rect(&harness, "Search settings").expect("Search settings hint should paint");
    let diff = (text_rect.center().y - field_rect.center().y).abs();
    assert!(
        diff <= 1.5,
        "Search settings text not centered: text={text_rect:?} (cy={}), field={field_rect:?} (cy={})",
        text_rect.center().y,
        field_rect.center().y
    );

    // 2. PDF viewer "Find in PDF" input
    let pdf_app_data = tempfile::tempdir().unwrap();
    let pdf_parent = tempfile::tempdir().unwrap();
    let folder = pdf_parent.path().join("Garden");
    create_workspace(pdf_app_data.path(), &folder);
    let pdf_bytes = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../app-core/tests/fixtures/pdf/text.pdf"),
    )
    .unwrap();
    std::fs::write(folder.join("text.pdf"), pdf_bytes).unwrap();
    let mut pdf_harness = harness_with(
        pdf_app_data.path(),
        FakePicker::default(),
        FakeSystem::new(app_core::Platform::current()),
    );
    settle(&mut pdf_harness);
    pdf_harness
        .get_by_role_and_label(Role::TreeItem, "text.pdf")
        .click();
    wait_until(&mut pdf_harness, |h| {
        h.query_by_role_and_label(Role::TextInput, "Find in PDF")
            .is_some()
    });
    settle(&mut pdf_harness);
    let pdf_field_rect = pdf_harness
        .get_by_role_and_label(Role::TextInput, "Find in PDF")
        .rect();
    let (_, pdf_text_rect, _) =
        find_text_rect(&pdf_harness, "Find in PDF").expect("Find in PDF hint should paint");
    let pdf_diff = (pdf_text_rect.center().y - pdf_field_rect.center().y).abs();
    assert!(
        pdf_diff <= 1.5,
        "Find in PDF text not centered: text={pdf_text_rect:?} (cy={}), field={pdf_field_rect:?} (cy={})",
        pdf_text_rect.center().y,
        pdf_field_rect.center().y
    );
}

#[test]
fn this_computer_device_row_is_vertically_centered_in_its_card() {
    let app_data = tempfile::tempdir().unwrap();
    let mut harness = crate::account::with_devices(app_data.path());
    settle(&mut harness);
    let devices_group = harness
        .query_all(By::new().role(Role::Group).label("Devices"))
        .next()
        .expect("Devices group should show");
    let device_node = devices_group
        .query_all(By::new().role(Role::Label))
        .find(|n| {
            n.accesskit_node()
                .value()
                .is_some_and(|v| v == "This computer")
        })
        .expect("This computer row should show");
    let text_rect = device_node.rect();
    let mut card_rects = Vec::new();
    fn collect_rects(shape: &Shape, out: &mut Vec<Rect>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_rects(s, out)),
            Shape::Rect(r)
                if r.fill != egui::Color32::TRANSPARENT
                    && r.rect.height() > 20.0
                    && r.rect.height() < 200.0
                    && r.rect.width() > 200.0 =>
            {
                out.push(r.rect);
            }
            _ => {}
        }
    }
    for clipped in &harness.output().shapes {
        collect_rects(&clipped.shape, &mut card_rects);
    }
    let card = card_rects
        .into_iter()
        .filter(|r| r.contains_rect(text_rect))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap_or_else(|| panic!("no enclosing card rect for {text_rect:?}"));
    let mut seps = Vec::new();
    fn collect_hlines(shape: &Shape, out: &mut Vec<f32>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_hlines(s, out)),
            Shape::LineSegment { points, .. }
                if (points[0].y - points[1].y).abs() < 0.5
                    && (points[1].x - points[0].x).abs() > 100.0 =>
            {
                out.push(points[0].y);
            }
            _ => {}
        }
    }
    for clipped in &harness.output().shapes {
        collect_hlines(&clipped.shape, &mut seps);
    }
    let sep_below = seps
        .iter()
        .copied()
        .filter(|&y| y > text_rect.bottom() && y < card.bottom())
        .min_by(|a, b| a.total_cmp(b))
        .expect("separator below This computer");
    let top_gap = text_rect.top() - card.top();
    let bottom_gap = sep_below - text_rect.bottom();
    assert!(
        (top_gap - bottom_gap).abs() <= 2.0,
        "This computer row not vertically centered: top_gap={top_gap}, bottom_gap={bottom_gap}, text={text_rect:?}, card={card:?}, sep_below={sep_below}"
    );
}

fn text_shapes_clipped(harness: &Ui) -> Vec<(String, Rect, Rect, bool)> {
    fn collect(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect, Rect, bool)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
            Shape::Text(text) => {
                let rect = text.visual_bounding_rect();
                out.push((text.galley.job.text.clone(), rect, clip, text.galley.elided));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

fn audit_screen(harness: &Ui, screen: &str, report: &mut Vec<String>) {
    for (t, r, clip, elided) in text_shapes_clipped(harness) {
        if elided && !t.starts_with("https://") {
            report.push(format!("ELIDED {screen}: '{t}' rect={r:?} clip={clip:?}"));
        }
        if r.width() > 1.0 && r.left() < clip.left() - 1.0 {
            report.push(format!(
                "CLIPPED_L {screen}: '{t}' left={} < clip_left={} rect={r:?}",
                r.left(),
                clip.left()
            ));
        }
        if r.width() > 1.0 && r.right() > clip.right() + 1.0 {
            report.push(format!(
                "CLIPPED_R {screen}: '{t}' right={} > clip_right={} rect={r:?}",
                r.right(),
                clip.right()
            ));
        }
    }
}

#[test]
fn narrow_640px_empty_projects_and_graph_and_calendar_and_orbs_and_locales() {
    let stage = Stage::workspace("Empty");
    if stage
        .install(&[TASKS, PROJECTS, CALENDAR, GRAPH, ORBS], true)
        .is_none()
    {
        return;
    }
    let mut harness = stage.draw(Draw::Test).harness;
    harness.set_size(vec2(640.0, 420.0));
    settle(&mut harness);

    let mut report = Vec::new();

    for lang in [LanguageChoice::En, LanguageChoice::Fr, LanguageChoice::Es] {
        harness.state_mut().app_mut().set_language(lang);
        settle(&mut harness);
        let nav_name = match lang {
            LanguageChoice::En | LanguageChoice::System | LanguageChoice::Fr => "Pages",
            LanguageChoice::Es => "Páginas",
        };
        let click_rail = |h: &mut Ui, label: &str| {
            h.get_by_role_and_label(Role::Navigation, nav_name)
                .get_by_role_and_label(Role::Link, label)
                .click();
        };
        let (doc_name, files_name, projects_name, graph_name, empty_graph, cal_name, tasks_name) =
            match lang {
                LanguageChoice::En | LanguageChoice::System => (
                    "Document",
                    "Files",
                    "Projects",
                    "Graph",
                    "No files yet",
                    "Calendar",
                    "Tasks",
                ),
                LanguageChoice::Fr => (
                    "Document",
                    "Fichiers",
                    "Projets",
                    "Graphe",
                    "Aucun fichier",
                    "Calendrier",
                    "Tâches",
                ),
                LanguageChoice::Es => (
                    "Documento",
                    "Archivos",
                    "Proyectos",
                    "Grafo",
                    "Aún no hay archivos",
                    "Calendario",
                    "Tareas",
                ),
            };

        // 0. Files page
        click_rail(&mut harness, files_name);
        settle(&mut harness);
        audit_screen(&harness, &format!("files {lang:?}"), &mut report);

        // 1. Empty Projects page
        click_rail(&mut harness, projects_name);
        wait_until(&mut harness, |h| {
            h.query_by_role_and_label(Role::Heading, projects_name)
                .is_some()
        });
        settle(&mut harness);
        let before = harness
            .get_by_role_and_label(Role::Heading, projects_name)
            .rect();
        let doc = harness.get_by_role_and_label(Role::Region, doc_name).rect();
        harness.event(Event::PointerMoved(doc.center()));
        harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-200.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        settle(&mut harness);
        let after = harness
            .get_by_role_and_label(Role::Heading, projects_name)
            .rect();
        if after.left() != before.left() {
            report.push(format!(
                "OVERFLOW projects {lang:?}: {} -> {}",
                before.left(),
                after.left()
            ));
        }
        // Also try opposite scroll direction
        harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(200.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        settle(&mut harness);
        let after2 = harness
            .get_by_role_and_label(Role::Heading, projects_name)
            .rect();
        if after2.left() != before.left() {
            report.push(format!(
                "OVERFLOW2 projects {lang:?}: {} -> {}",
                before.left(),
                after2.left()
            ));
        }
        audit_screen(&harness, &format!("projects {lang:?}"), &mut report);

        // 2. Empty Graph page
        click_rail(&mut harness, graph_name);
        wait_until(&mut harness, |h| h.query_by_label(empty_graph).is_some());
        settle(&mut harness);
        let before = harness.get_by_label(empty_graph).rect();
        let doc = harness.get_by_role_and_label(Role::Region, doc_name).rect();
        harness.event(Event::PointerMoved(doc.center()));
        harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-200.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        settle(&mut harness);
        let after = harness.get_by_label(empty_graph).rect();
        if after.left() != before.left() {
            report.push(format!(
                "OVERFLOW graph {lang:?}: {} -> {}",
                before.left(),
                after.left()
            ));
        }
        harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(200.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        settle(&mut harness);
        let after2 = harness.get_by_label(empty_graph).rect();
        if after2.left() != before.left() {
            report.push(format!(
                "OVERFLOW2 graph {lang:?}: {} -> {}",
                before.left(),
                after2.left()
            ));
        }
        audit_screen(&harness, &format!("graph {lang:?}"), &mut report);

        // 3. Calendar month header
        click_rail(&mut harness, cal_name);
        wait_until(&mut harness, |h| h.query_by_role(Role::Grid).is_some());
        settle(&mut harness);
        audit_screen(&harness, &format!("calendar {lang:?}"), &mut report);

        // 4. Tasks page
        click_rail(&mut harness, tasks_name);
        settle(&mut harness);
        audit_screen(&harness, &format!("tasks {lang:?}"), &mut report);

        // 5. Settings dialog across key sections
        for section in [
            settings_section::GENERAL,
            settings_section::INTERFACE,
            settings_section::EDITOR,
            settings_section::SHORTCUTS,
            settings_section::WORKSPACE,
            settings_section::SYNC_ACCOUNT,
            settings_section::SYNC,
            settings_section::AI,
            settings_section::AI_TOOLS,
            settings_section::PLUGINS,
            settings_section::ABOUT,
        ] {
            harness.state_mut().app_mut().open_settings_at(section);
            settle(&mut harness);
            audit_screen(
                &harness,
                &format!("settings/{section} {lang:?}"),
                &mut report,
            );
        }
        harness.state_mut().app_mut().close_settings();
        settle(&mut harness);
    }

    // 6. Orbs with a realistic Orb name at 640px in EN/FR/ES
    harness
        .state_mut()
        .app_mut()
        .set_language(LanguageChoice::En);
    settle(&mut harness);
    open_page(&mut harness, "Orbs");
    wait_until(&mut harness, |h| {
        h.query_by_label("Create your first Orb").is_some()
    });
    harness
        .query_all(By::new().role(Role::Button).label("New Orb"))
        .next()
        .unwrap()
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Orb name")
        .type_text("Research Assistant");
    harness.key_press(Key::Enter);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::ListBoxOption, "Research Assistant")
            .is_some()
    });
    settle(&mut harness);
    for lang in [LanguageChoice::En, LanguageChoice::Fr, LanguageChoice::Es] {
        harness.state_mut().app_mut().set_language(lang);
        settle(&mut harness);
        audit_screen(&harness, &format!("orbs-panel {lang:?}"), &mut report);
    }
    // Close the side panel so we also verify the Orb pill and connect buttons.
    harness
        .get_by_role_and_label(Role::Button, "Cerrar")
        .click();
    settle(&mut harness);
    for lang in [LanguageChoice::En, LanguageChoice::Fr, LanguageChoice::Es] {
        harness.state_mut().app_mut().set_language(lang);
        settle(&mut harness);
        audit_screen(&harness, &format!("orbs-chat {lang:?}"), &mut report);
    }

    if !report.is_empty() {
        panic!("640px audit findings:\n{}", report.join("\n"));
    }
}
