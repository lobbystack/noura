//! The Orbs part of the AI plugin's page under Settings > Plugins: the
//! Skills list, each skill in `.agents/skills` with its name,
//! description, short hash and on or off switch, then Stop all Orbs. A
//! skill's name opens its `SKILL.md`. The kernel draws this part and
//! keeps the switches in the workspace's settings, so no plugin can turn
//! a skill on. Keep Orbs running and Runners join it once runners exist,
//! and Suggestions once Home suggests runs.

use app_core::{App, SkillRow};
use egui::{Align, Layout, RichText, Sense, Ui, UiBuilder, WidgetInfo, accesskit::Role};

use crate::theme::SPACE_4;
use crate::{
    ai::alert,
    common::{
        Btn, NodeBounds, Variant, badge, description, field_label, settings_card, settings_group,
        switch,
    },
    theme::{BODY_SIZE, Palette, SUPPORTING_SIZE},
};

/// Stop all Orbs' label.
pub(crate) const STOP_ALL: &str = "Stop all Orbs";

/// The group's title.
const SKILLS: &str = "Skills";

/// What the section remembers between frames.
#[derive(Default)]
pub(crate) struct OrbsSettingsView {
    /// Why the last change didn't go in.
    problem: Option<String>,
    /// Why Stop all Orbs didn't stop every Orb.
    stop_problem: Option<String>,
}

/// The Orbs part of the AI plugin's page: Skills, then Stop all Orbs.
pub(crate) fn section(ui: &mut Ui, app: &mut App, view: &mut OrbsSettingsView) {
    let skills = app.skills();
    let mut flipped: Option<(String, bool)> = None;
    let mut opened: Option<String> = None;
    settings_group(ui, SKILLS, |ui| {
        if let Some(problem) = &view.problem {
            alert(ui, problem);
        }
        if skills.is_empty() {
            field_label(ui, "No skills");
            description(ui, "Add skills to .agents/skills.");
            return;
        }
        for (index, skill) in skills.iter().enumerate() {
            if index > 0 {
                ui.separator();
            }
            row(ui, skill, &mut flipped, &mut opened);
        }
    });
    if let Some((name, on)) = flipped {
        view.problem = app.set_skill_on(&name, on).err().map(|error| error.message);
    }
    if let Some(name) = opened {
        view.problem = app.open_skill(&name).err().map(|error| error.message);
    }
    let mut stop = false;
    settings_card(ui, |ui| {
        if let Some(problem) = &view.stop_problem {
            alert(ui, problem);
        }
        stop = Btn::new(STOP_ALL)
            .variant(Variant::Destructive)
            .show(ui)
            .clicked();
    });
    if stop {
        view.stop_problem = app.stop_all_orbs().err().map(|error| error.message);
    }
}

/// One skill: its name, which opens its `SKILL.md`, a badge when it
/// changed or is invalid, its description or what's wrong, then its
/// short hash and its switch.
fn row(
    ui: &mut Ui,
    skill: &SkillRow,
    flipped: &mut Option<(String, bool)>,
    opened: &mut Option<String>,
) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(&skill.name);
    ui.bounded_scope(builder, |ui| {
        ui.horizontal_top(|ui| {
            let width = (ui.available_width() - 120.0).max(0.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = SPACE_4;
                ui.horizontal(|ui| {
                    let name = ui.add(
                        egui::Label::new(
                            RichText::new(&skill.name)
                                .monospace()
                                .size(BODY_SIZE)
                                .color(palette.foreground),
                        )
                        .sense(Sense::click()),
                    );
                    name.widget_info(|| WidgetInfo::labeled(Role::Link, true, &skill.name));
                    // Where the skill came from.
                    let name = name
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&skill.path);
                    if name.clicked() {
                        *opened = Some(skill.name.clone());
                    }
                    if skill.problem.is_some() {
                        badge(ui, "Invalid");
                    } else if skill.changed {
                        badge(ui, "Changed");
                    }
                });
                match (&skill.problem, &skill.description) {
                    (Some(problem), _) => {
                        ui.label(
                            RichText::new(problem_line(problem))
                                .size(BODY_SIZE)
                                .color(palette.destructive),
                        );
                    }
                    (None, Some(text)) => {
                        description(ui, text);
                    }
                    (None, None) => {}
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let mut on = skill.on;
                let valid = skill.problem.is_none();
                if switch(ui, &mut on, &skill.name, valid || skill.on).changed() {
                    *flipped = Some((skill.name.clone(), on));
                }
                if let Some(hash) = &skill.short_hash {
                    ui.label(
                        RichText::new(hash)
                            .monospace()
                            .size(SUPPORTING_SIZE)
                            .color(palette.muted_foreground),
                    );
                }
            });
        });
    });
}

/// What's wrong with a skill, from its problem, such as `name: invalid`.
fn problem_line(problem: &str) -> &'static str {
    match problem {
        "frontmatter: missing" => "SKILL.md has no frontmatter.",
        "frontmatter: invalid" => "SKILL.md's frontmatter can't be read.",
        "name: missing" => "SKILL.md has no name.",
        "name: invalid" => "The name must be lowercase letters, digits and hyphens.",
        "name: folder_mismatch" => "The name must match the folder.",
        "description: missing" => "SKILL.md has no description.",
        "description: invalid" => "The description must be 1 to 1,024 characters.",
        "files: symlink" => "The skill holds a symlink.",
        "files: too_large" => "The skill is too large.",
        _ => "Noura can't read the skill.",
    }
}
