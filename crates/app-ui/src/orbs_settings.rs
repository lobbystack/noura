//! The Orbs part of the Orbs plugin's page under Settings > Plugins: Keep
//! running (Keep Orbs running and Runners), the Skills list, then
//! Suggestions and Stop all Orbs. Noura draws this part and keeps the
//! switches in the workspace's settings, so no plugin can turn a skill
//! on, keep Orbs running or stop the Orbs. A plugin's settings live on
//! its page here, never in a Settings section of their own.

use app_core::{App, SkillRow};
use egui::{
    Align, Id, Layout, RichText, Sense, TextEdit, Ui, UiBuilder, WidgetInfo, accesskit::Role,
};

use crate::theme::{
    BODY_SIZE, SPACE_2, SPACE_4, SPACE_12, SPACE_16, SUPPORTING_SIZE, control_sm_radius, margin,
};
use crate::{
    ai::alert,
    common::{
        Btn, NodeBounds, Size, Variant, description, dialog, dialog_footer, dialog_title,
        field_label, section_card, switch,
    },
    plugins::status_badge,
    theme::Palette,
};

/// Stop all Orbs' label.
pub(crate) const STOP_ALL: &str = "Stop all Orbs";
/// Keep Orbs running's label and its one disclosure.
pub(crate) const KEEP_RUNNING: &str = "Keep Orbs running";
pub(crate) const KEEP_RUNNING_LINE: &str = "Runs on Noura's servers when your computers are off.";
/// The group's titles.
const KEEP_GROUP: &str = "Keep running";
const SKILLS: &str = "Skills";

/// What the section remembers between frames.
#[derive(Default)]
pub(crate) struct OrbsSettingsView {
    /// Why the last change didn't go in.
    problem: Option<String>,
    /// Why Stop all Orbs didn't stop every Orb.
    stop_problem: Option<String>,
    /// The Add runner pairing dialog, while it's open.
    runner_flow: Option<RunnerFlow>,
    /// Cached workspace Orbs settings so scrolling doesn't re-read or hash skills.
    cached: Option<CachedOrbsSettings>,
    /// Last scroll or pointer motion, used to avoid metadata checks mid-scroll.
    last_motion: Option<std::time::Instant>,
}

struct CachedOrbsSettings {
    workspace: Option<String>,
    listing_version: u64,
    ai_version: u64,
    skills_stamp: u64,
    skills: Vec<SkillRow>,
    keep_running: bool,
    suggestions: bool,
    runners: Vec<String>,
}

fn cached_orbs_settings<'a>(
    app: &App,
    slot: &'a mut Option<CachedOrbsSettings>,
    in_motion: bool,
) -> &'a CachedOrbsSettings {
    let workspace = app.workspace().map(|ws| ws.id().to_owned());
    let listing_version = app.listing_version();
    let ai_version = app.ai_version();
    let mut skills_stamp = None;
    let fresh = slot.as_ref().is_some_and(|cached| {
        if cached.workspace != workspace
            || cached.listing_version != listing_version
            || cached.ai_version != ai_version
        {
            return false;
        }
        if in_motion {
            return true;
        }
        let stamp = app.skills_stamp();
        skills_stamp = Some(stamp);
        stamp == cached.skills_stamp
    });
    if !fresh {
        let skills_stamp = skills_stamp.unwrap_or_else(|| app.skills_stamp());
        *slot = Some(CachedOrbsSettings {
            workspace,
            listing_version,
            ai_version,
            skills_stamp,
            skills: app.skills(),
            keep_running: app.orbs_keep_running_on(),
            suggestions: app.ai_suggestions_on(),
            runners: app.orbs_runners(),
        });
    }
    slot.as_ref().expect("orbs settings cache was populated")
}

#[derive(Default)]
struct RunnerFlow {
    link: String,
}

/// The Orbs part of the AI plugin's page: Keep running, Skills, then
/// Suggestions and Stop all Orbs.
pub(crate) fn section(ui: &mut Ui, app: &mut App, view: &mut OrbsSettingsView) {
    let (focused_now, moving_now) = ui.input(|i| {
        let focused = i
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::WindowFocused(true)));
        let moving = i
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::MouseWheel { .. }))
            || i.smooth_scroll_delta != egui::Vec2::ZERO
            || i.pointer.delta() != egui::Vec2::ZERO
            || i.pointer.any_down();
        (focused, moving)
    });
    if focused_now {
        view.last_motion = None;
    } else if moving_now {
        view.last_motion = Some(std::time::Instant::now());
    }
    let in_motion = view
        .last_motion
        .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(250));
    let _ = cached_orbs_settings(app, &mut view.cached, in_motion);
    let snapshot = view
        .cached
        .take()
        .expect("orbs settings cache was populated");
    let mut invalidated = keep_running(ui, app, view, snapshot.keep_running, &snapshot.runners);
    let skills = &snapshot.skills;
    let mut flipped: Option<(String, bool)> = None;
    let mut opened: Option<String> = None;
    crate::settings::card_group(ui, SKILLS, |ui| {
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
    let mut stop = false;
    let mut suggestions = snapshot.suggestions;
    let mut suggestions_changed = false;
    section_card(ui.ctx())
        .inner_margin(margin(SPACE_16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_12;
            if let Some(problem) = &view.stop_problem {
                alert(ui, problem);
            }
            ui.horizontal(|ui| {
                field_label(ui, "Suggestions");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if switch(ui, &mut suggestions, "Suggestions", true).changed() {
                        suggestions_changed = true;
                        if let Err(error) = app.set_ai_suggestions(suggestions) {
                            view.stop_problem = Some(error.message);
                        }
                    }
                });
            });
            stop = Btn::new(STOP_ALL)
                .variant(Variant::Destructive)
                .show(ui)
                .clicked();
        });
    invalidated |= suggestions_changed;
    if let Some((name, on)) = flipped {
        view.problem = app.set_skill_on(&name, on).err().map(|error| error.message);
        invalidated = true;
    }
    if let Some(name) = opened {
        view.problem = app.open_skill(&name).err().map(|error| error.message);
    }
    if stop {
        view.stop_problem = app.stop_all_orbs().err().map(|error| error.message);
        invalidated = true;
    }
    if !invalidated
        && view.cached.is_none()
        && app.listing_version() == snapshot.listing_version
        && app.ai_version() == snapshot.ai_version
    {
        view.cached = Some(snapshot);
    }
    runner_dialog(ui, app, view);
}

/// Keep running: the Keep Orbs running switch with its one disclosure, or
/// See plans without the paid plan, then Runners with Add runner.
fn keep_running(
    ui: &mut Ui,
    app: &mut App,
    view: &mut OrbsSettingsView,
    keep_running_on: bool,
    runners: &[String],
) -> bool {
    let paid = app.plan_paid();
    let mut on = keep_running_on;
    let mut see_plans = false;
    let mut add_runner = false;
    let mut problem = None;
    let mut toggled = false;
    crate::settings::card_group(ui, KEEP_GROUP, |ui| {
        let palette = Palette::of(ui.ctx());
        ui.horizontal_top(|ui| {
            let trailing_width = if paid {
                32.0
            } else {
                Btn::new("See plans").size(Size::Sm).measure(ui)
            };
            let width = (ui.available_width() - trailing_width - SPACE_12).max(0.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = SPACE_4;
                ui.label(
                    RichText::new(KEEP_RUNNING)
                        .size(BODY_SIZE)
                        .color(palette.foreground),
                );
                ui.label(
                    RichText::new(KEEP_RUNNING_LINE)
                        .size(SUPPORTING_SIZE)
                        .color(palette.muted_foreground),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if paid {
                    if switch(ui, &mut on, KEEP_RUNNING, true).changed() {
                        toggled = true;
                        problem = app
                            .set_orbs_keep_running(on)
                            .err()
                            .map(|error| error.message);
                    }
                } else if Btn::new("See plans").size(Size::Sm).show(ui).clicked() {
                    see_plans = true;
                }
            });
        });
        if let Some(problem) = &problem {
            alert(ui, problem);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Runners")
                    .size(BODY_SIZE)
                    .color(palette.foreground),
            );
            if !runners.is_empty() {
                ui.label(
                    RichText::new(runners.join(", "))
                        .size(SUPPORTING_SIZE)
                        .color(palette.muted_foreground),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if Btn::new("Add runner").size(Size::Sm).show(ui).clicked() {
                    add_runner = true;
                }
            });
        });
    });
    if see_plans {
        app.open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
    }
    if add_runner {
        view.runner_flow = Some(RunnerFlow::default());
    }
    toggled
}

/// The Add runner pairing dialog: paste the link the runner prints, check
/// the code matches, then Approve or Cancel.
fn runner_dialog(ui: &mut Ui, app: &mut App, view: &mut OrbsSettingsView) {
    let Some(flow_state) = view.runner_flow.as_mut() else {
        return;
    };
    let mut close = false;
    let mut approved = false;
    let modal = dialog(ui.ctx(), Id::unique("add-runner")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label("Add runner");
        ui.bounded_scope(builder, |ui| {
            ui.set_width(420.0);
            dialog_title(ui, "Add runner");
            ui.add_space(SPACE_12);
            field_label(ui, "Paste the runner\u{2019}s link");
            ui.add(
                TextEdit::singleline(&mut flow_state.link)
                    .hint_text("https://")
                    .desired_width(f32::INFINITY),
            )
            .accessible_name("Paste the runner\u{2019}s link");
            if !flow_state.link.trim().is_empty() {
                ui.add_space(SPACE_12);
                ui.label("Check the code matches");
                description(ui, &pairing_code(&flow_state.link));
            }
            let ready = !flow_state.link.trim().is_empty();
            let pressed = dialog_footer(
                ui,
                vec![
                    Btn::new("Cancel"),
                    Btn::new("Approve").variant(Variant::Default).enabled(ready),
                ],
            );
            if pressed[0].clicked() {
                close = true;
            }
            if pressed[1].clicked() {
                approved = true;
                close = true;
            }
        });
    });
    // Escape closes this dialog rather than Settings underneath.
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    // No app-core runner pairing API exists yet; Approve closes the preview flow.
    let _ = app;
    if close || modal.should_close() {
        view.runner_flow = None;
    }
    let _ = approved;
}

/// The 8-digit pairing code derived from a runner's link, in two groups of
/// four, so both screens show the same one to compare.
fn pairing_code(link: &str) -> String {
    let mut value: u32 = 0x811c_9dc5;
    for byte in link.trim().bytes() {
        value ^= u32::from(byte);
        value = value.wrapping_mul(0x0100_0193);
    }
    let value = value % 100_000_000;
    format!("{:04} {:04}", value / 10_000, value % 10_000)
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
                    let bg = ui.painter().add(egui::Shape::Noop);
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
                    if ui.is_rect_visible(name.rect) {
                        let pad = name.rect.expand2(egui::vec2(SPACE_4, SPACE_2)); // half-step: hover pill around skill link
                        let corner = control_sm_radius();
                        if name.is_pointer_button_down_on() {
                            ui.painter().set(
                                bg,
                                egui::Shape::rect_filled(
                                    pad,
                                    corner,
                                    crate::common::mix(palette.accent, palette.foreground, 0.06),
                                ),
                            );
                        } else if name.hovered() {
                            ui.painter()
                                .set(bg, egui::Shape::rect_filled(pad, corner, palette.accent));
                        }
                        if name.has_focus() {
                            crate::common::focus_ring(ui.painter(), pad, corner, &palette);
                        }
                    }
                    // Where the skill came from.
                    let name = name
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&skill.path);
                    if name.clicked() {
                        *opened = Some(skill.name.clone());
                    }
                    if skill.problem.is_some() {
                        status_badge(ui, "Invalid", false);
                    } else if skill.changed {
                        status_badge(ui, "Changed", true);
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
        "frontmatter: missing" => "SKILL.md has no frontmatter; add a YAML header at the top.",
        "frontmatter: invalid" => {
            "Can\u{2019}t read SKILL.md\u{2019}s frontmatter; fix its YAML syntax."
        }
        "name: missing" => "SKILL.md has no name; add a name field to its frontmatter.",
        "name: invalid" => {
            "Name must use lowercase letters, digits, and hyphens; rename it in SKILL.md."
        }
        "name: folder_mismatch" => "Name doesn\u{2019}t match the folder; update one to match.",
        "description: missing" => {
            "SKILL.md has no description; add a description field to its frontmatter."
        }
        "description: invalid" => {
            "Description must be 1 to 1,024 characters; shorten or update it in SKILL.md."
        }
        "files: symlink" => "Skill contains a symlink; replace it with a regular file.",
        "files: too_large" => "Skill is too large; remove unused files from its folder.",
        _ => "Can\u{2019}t read this skill; check its SKILL.md file.",
    }
}
