//! The chooser: shown when no workspace is open, and when the last
//! workspace can't open. It is the legacy onboarding: an icon tile, a
//! title and a line, Open folder… and the recent workspaces, centered in
//! the window.

use app_core::RecentWorkspace;
use egui::{
    CentralPanel, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, accesskit::Role, vec2,
};

use crate::theme::{HAIRLINE, SPACE_0, SPACE_4, SPACE_8, SPACE_16, card_radius, control_sm_radius};
use crate::{
    NouraUi,
    common::{self, Btn, NodeBounds, Variant},
    icons,
    theme::{BODY_SIZE, ICON, LARGE_TITLE_SIZE, Palette, SUPPORTING_SIZE, Weight, font},
};

const WIDTH: f32 = 512.0 - 96.0;

pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui, problem: Option<&str>) {
    CentralPanel::default().show(ui, |ui| {
        ui.set_panel_bounds();
        let width = ui.available_width().min(WIDTH);
        let side = (ui.available_width() - width) / 2.0;
        ui.add_space((ui.available_height() * 0.15).min(120.0));
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                contents(state, ui, problem);
            });
        });
    });
}

fn contents(state: &mut NouraUi, ui: &mut Ui, problem: Option<&str>) {
    let lang = state.app.lang();
    let busy = state.app.is_busy();
    let palette = Palette::of(ui.ctx());
    let problem = problem.map(|problem| lang.message(problem));
    let (title, description, icon) = match problem.as_deref() {
        Some(problem) => (
            lang.pick(
                "Can\u{2019}t open the workspace",
                "Impossible d'ouvrir l'espace de travail",
                "No se puede abrir el espacio de trabajo",
            ),
            problem,
            icons::WARNING,
        ),
        None => (
            lang.pick("Open a folder", "Ouvrir un dossier", "Abrir una carpeta"),
            lang.pick(
                "Noura adds a .noura folder to it. Your files stay as they are.",
                "Noura y ajoute un dossier .noura. Vos fichiers restent inchangés.",
                "Noura añade una carpeta .noura. Tus archivos permanecen intactos.",
            ),
            icons::FOLDER_OPEN,
        ),
    };
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        ui.painter().rect(
            rect,
            card_radius(),
            palette.surface,
            Stroke::new(HAIRLINE, palette.border),
            StrokeKind::Inside,
        );
        let glyph = egui::Rect::from_center_size(rect.center(), vec2(ICON, ICON));
        icons::paint(ui.painter(), icon, glyph, palette.foreground, false);
        ui.add_space(SPACE_8);
        ui.label(crate::theme::text(
            ui.ctx(),
            title,
            LARGE_TITLE_SIZE,
            Weight::Semibold,
        ));
        ui.add(
            egui::Label::new(
                RichText::new(description)
                    .size(BODY_SIZE)
                    .color(palette.muted_foreground),
            )
            .wrap(),
        );
        ui.add_space(SPACE_8);
        ui.horizontal(|ui| {
            let icon = if busy {
                icons::SPINNER
            } else {
                icons::FOLDER_OPEN
            };
            let open = Btn::new(lang.pick(
                "Open folder\u{2026}",
                "Ouvrir un dossier\u{2026}",
                "Abrir carpeta\u{2026}",
            ))
            .icon(icon)
            .variant(Variant::Default)
            .enabled(!busy);
            let retry = problem.is_some().then(|| {
                Btn::new(lang.pick("Try again", "Réessayer", "Reintentar")).enabled(!busy)
            });
            let buttons = open.measure(ui)
                + retry.as_ref().map_or(0.0, |button| {
                    ui.spacing().item_spacing.x + button.measure(ui)
                });
            ui.add_space(((ui.available_width() - buttons) / 2.0).max(0.0));
            if open.show(ui).clicked() {
                state.pick_and_open();
            }
            if let Some(retry) = retry
                && retry.show(ui).clicked()
            {
                state.app.try_again();
            }
        });
    });
    ui.add_space(SPACE_16);
    common::notice(state, ui);

    let recents = state.app.recents().to_vec();
    if !recents.is_empty() {
        ui.separator();
        ui.add_space(SPACE_8);
        ui.horizontal(|ui| {
            ui.add_space(SPACE_8);
            ui.label(
                RichText::new(lang.pick("Recent", "Récents", "Recientes"))
                    .size(SUPPORTING_SIZE)
                    .color(palette.muted_foreground),
            );
        });
        ui.add_space(SPACE_4);
        common::section_card(ui.ctx()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_0;
            for (index, recent) in recents.iter().enumerate() {
                if index > 0 {
                    let y = ui.cursor().top();
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        y,
                        Stroke::new(HAIRLINE, palette.border),
                    );
                }
                if recent_row(ui, recent, !busy).clicked() {
                    state.app.open_recent(&recent.workspace_id);
                }
            }
        });
        ui.add_space(SPACE_8);
    }
}

/// One recent workspace: a ghost button with its name, and its folder
/// below in 12 px.
fn recent_row(ui: &mut Ui, recent: &RecentWorkspace, enabled: bool) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let name = egui::WidgetText::from(RichText::new(&recent.name).font(font(
        ui.ctx(),
        BODY_SIZE,
        Weight::Medium,
    )))
    .into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width - 16.0,
        egui::TextStyle::Body,
    );
    let path = egui::WidgetText::from(RichText::new(&recent.path).size(SUPPORTING_SIZE))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width - 16.0,
            egui::TextStyle::Small,
        );
    let height = 8.0 + name.size().y + path.size().y + 8.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &recent.name));
    let described = recent.path.clone();
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(described));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let inner = rect.shrink(SPACE_4);
        let corner = control_sm_radius();
        if enabled && response.is_pointer_button_down_on() {
            painter.rect_filled(
                inner,
                corner,
                common::mix(palette.control_hover, palette.foreground, 0.04),
            );
        } else if enabled && response.hovered() {
            painter.rect_filled(inner, corner, palette.control_hover);
        }
        if response.has_focus() {
            common::focus_ring(painter, inner, corner, &palette);
        }
        let at = rect.min + vec2(8.0, 8.0);
        let below = at + vec2(0.0, name.size().y);
        painter.galley(at, name, palette.foreground);
        painter.galley(below, path, palette.muted_foreground);
    }
    response
}
