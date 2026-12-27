//! The dialog on `app-core`'s state: what each step draws from, and what
//! each press does.

use app_core::{NewPlace, OnboardingStep, RecentWorkspace, Screen, i18n::Lang};
use egui::{Area, Frame, Id, Order, Pos2, Sense, Ui};

use super::{Action, OFFERS, Place, Step, View, backdrop, default_name, dialog, forget};
use crate::{
    NouraUi,
    common::{self, BoundedModal},
    dialogs::Purpose,
    escape, preview,
    theme::prefers_reduced_motion,
};

/// How long the dialog and its picture take to clear, once a workspace
/// is open behind them.
const REVEAL: f32 = 0.28;

/// What a window keeps of the dialog between frames.
#[derive(Default)]
pub(crate) struct OnboardingView {
    /// What it showed last, which fades over the workspace that opened.
    shown: Option<Shown>,
    leaving: Option<f64>,
}

/// One frame's step, taken from `app-core`.
struct Shown {
    step: ShownStep,
    recents: Vec<RecentWorkspace>,
    name: String,
    plugins: [bool; OFFERS.len()],
    problem: Option<String>,
    busy: bool,
    waiting: bool,
}

enum ShownStep {
    Start,
    Problem { name: Option<String>, why: String },
    Create { path: String, place: NewPlace },
    Plugins { for_folder: bool },
}

impl Shown {
    fn of(app: &app_core::App) -> Option<Self> {
        let onboarding = app.onboarding()?;
        let lang = app.lang();
        let said = |text: &str| lang.message(text).into_owned();
        let step = match onboarding.step() {
            OnboardingStep::Start => match app.screen() {
                Screen::Chooser { problem: Some(why) } => ShownStep::Problem {
                    name: app.failed_workspace_name().map(str::to_owned),
                    why: said(why),
                },
                _ => ShownStep::Start,
            },
            OnboardingStep::Create => ShownStep::Create {
                path: app.new_workspace_path(),
                place: match onboarding.place() {
                    NewPlace::Refused(why) => NewPlace::Refused(said(why)),
                    place => place.clone(),
                },
            },
            OnboardingStep::Plugins => ShownStep::Plugins {
                for_folder: onboarding.for_folder(),
            },
        };
        let recents = app.recents().iter().map(|recent| RecentWorkspace {
            path: app.shown_path(&recent.path),
            ..recent.clone()
        });
        Some(Self {
            step,
            recents: recents.collect(),
            name: onboarding.name().to_owned(),
            plugins: OFFERS
                .each_ref()
                .map(|offer| onboarding.has_plugin(offer.id)),
            problem: onboarding.problem().map(said),
            busy: app.is_opening(),
            waiting: app.is_busy() && !app.is_opening(),
        })
    }

    fn view(&mut self, lang: Lang) -> View<'_> {
        let step = match &self.step {
            ShownStep::Start => Step::Start,
            ShownStep::Problem { name, why } => Step::Problem {
                name: name.as_deref().unwrap_or(lang.pick(
                    "the workspace",
                    "l\u{2019}espace de travail",
                    "el espacio de trabajo",
                )),
                why,
            },
            ShownStep::Create { path, place } => Step::Create {
                path,
                place: match place {
                    NewPlace::Free => Place::Free,
                    NewPlace::Unnamed => Place::Unnamed,
                    NewPlace::Taken => Place::Taken,
                    NewPlace::Refused(why) => Place::Refused(why),
                },
            },
            ShownStep::Plugins { for_folder } => Step::Plugins {
                for_folder: *for_folder,
            },
        };
        View {
            step,
            recents: &self.recents,
            name: &mut self.name,
            plugins: &mut self.plugins,
            problem: self.problem.as_deref(),
            busy: self.busy,
            waiting: self.waiting,
        }
    }
}

/// Draw the dialog with no workspace open.
pub(crate) fn show(state: &mut NouraUi, ui: &mut Ui) {
    let lang = state.app.lang();
    let Some(mut shown) = Shown::of(&state.app) else {
        return;
    };
    common::bottom_bars(state, ui);
    let pressed = super::show(ui, lang, &mut shown.view(lang));
    carry_out(ui.ctx(), state, lang, &shown, pressed);
    state.onboarding.shown = Some(shown);
    state.onboarding.leaving = None;
}

/// Over the open workspace: the dialog, once you start a new workspace
/// from it, or what's left of the dialog that opened it.
pub(crate) fn show_over_workspace(state: &mut NouraUi, ui: &mut Ui) {
    let lang = state.app.lang();
    let ctx = ui.ctx().clone();
    if let Some(mut shown) = Shown::of(&state.app) {
        if state.onboarding.leaving.take().is_some() {
            forget(&ctx);
        }
        let window = ctx.content_rect();
        let id = Id::unique("new-workspace");
        let modal = BoundedModal::new(id, Frame::NONE, common::BACKDROP).show(&ctx, |ui| {
            ui.allocate_exact_size(window.size(), Sense::hover());
            if preview::is_open(ui.ctx()) {
                escape::keep(ui.ctx(), ui.layer_id());
                preview::take_escape(ui.ctx());
            }
            dialog(ui, window, lang, &mut shown.view(lang), 1.0)
        });
        if modal.inner.is_some() {
            preview::close(&ctx);
        }
        carry_out(&ctx, state, lang, &shown, modal.inner);
        state.onboarding.shown = None;
        return;
    }
    let Some(shown) = &mut state.onboarding.shown else {
        if !matches!(state.app.screen(), Screen::Loading) {
            forget(&ctx);
        }
        return;
    };
    let now = ui.input(|input| input.time);
    let since = *state.onboarding.leaving.get_or_insert(now);
    let gone = (((now - since) as f32) / REVEAL).clamp(0.0, 1.0);
    if gone >= 1.0 || prefers_reduced_motion(&ctx) {
        state.onboarding = OnboardingView::default();
        forget(&ctx);
        return;
    }
    let left = 1.0 - egui::emath::easing::cubic_out(gone);
    let window = ctx.content_rect();
    Area::new(Id::unique("onboarding-leaves"))
        .order(Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .interactable(false)
        .show(&ctx, |ui| {
            let mut painter = ui.painter().clone();
            painter.set_opacity(left);
            backdrop::paint(&painter, window, ui.visuals().dark_mode);
            // The dialog goes first, so the workspace shows where it was.
            let strength = (1.0 - gone * 2.0).max(0.0);
            let mut view = shown.view(lang);
            view.busy = true;
            dialog(ui, window, lang, &mut view, strength);
        });
    ctx.request_repaint();
}

/// Take what was typed and turned on, then do what was pressed.
fn carry_out(
    ctx: &egui::Context,
    state: &mut NouraUi,
    lang: Lang,
    shown: &Shown,
    pressed: Option<Action>,
) {
    let app = &mut state.app;
    match shown.step {
        ShownStep::Create { .. } => app.name_new_workspace(&shown.name),
        ShownStep::Plugins { .. } => {
            for (offer, on) in OFFERS.iter().zip(shown.plugins) {
                if app
                    .onboarding()
                    .is_some_and(|onboarding| onboarding.has_plugin(offer.id) != on)
                {
                    app.set_onboarding_plugin(offer.id, on);
                }
            }
        }
        ShownStep::Start | ShownStep::Problem { .. } => {}
    }
    match pressed {
        None => {}
        Some(Action::New) => app.start_new_workspace(default_name(lang)),
        Some(Action::OpenFolder) => state.pick_and_open(ctx),
        Some(Action::OpenSynced) => {
            app.open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
        }
        Some(Action::OpenRecent(id)) => app.open_recent(&id),
        Some(Action::TryAgain) => app.try_again(),
        Some(Action::ChangePlace) => {
            let title = lang.pick(
                "Choose a location",
                "Choisir un emplacement",
                "Elige una ubicación",
            );
            state.dialogs.ask(ctx, Purpose::PlaceWorkspace, title);
        }
        Some(Action::OpenTaken) => app.open_taken_folder(),
        Some(Action::Back) => app.back_in_onboarding(),
        Some(Action::Continue) => app.continue_onboarding(),
        Some(Action::Finish) => app.finish_onboarding(),
    }
}
