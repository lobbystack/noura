//! A plugin's page that asks to be drawn again draws once its time came
//! and a window shows it, and no other page draws with it. A plugin's
//! notification shows at the time it asked for, one at a time, while the
//! plugin runs.

use crate::support;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_core::{App, PluginAction, PluginEvent, PluginPlace};
use support::{
    FakeSystem, Fixture,
    plugins::{self, PluginFolder},
    settle,
};

const TICKING: &str = "plugin:ticker:ticking";
const STILL: &str = "plugin:ticker:still";
const VIEWS: &str = "name = \"views\"";
const NOTIFICATIONS: &str = "name = \"notifications\"";

struct Open {
    app: App,
    system: Arc<FakeSystem>,
    _fixture: Fixture,
    _folder: PluginFolder,
}

fn open(capabilities: &[&str]) -> Option<Open> {
    let folder = plugins::folder_for("ticker_plugin", "ticker", capabilities)?;
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    plugins::install(&mut app, folder.path());
    app.act_on_plugin("ticker", PluginAction::SetEnabled(true));
    settle(&mut app);
    Some(Open {
        app,
        system,
        _fixture: fixture,
        _folder: folder,
    })
}

impl Open {
    fn press(&mut self, node: &str) {
        self.app.send_plugin_event(
            &PluginPlace::Page(TICKING.to_owned()),
            &PluginEvent::Pressed(node.to_owned()),
        );
        settle(&mut self.app);
    }

    fn drawn(&self, page: &str) -> u32 {
        let texts = plugins::texts(&self.app, page).unwrap();
        texts[0].strip_prefix("Drawn ").unwrap().parse().unwrap()
    }

    fn said(&self) -> String {
        plugins::texts(&self.app, TICKING).unwrap()[1].clone()
    }

    /// The titles of the notifications that show.
    fn shown(&self) -> Vec<String> {
        let shown = self.system.notifier.shown();
        shown.into_iter().map(|shown| shown.title).collect()
    }
}

/// Leave Noura running for `time`, with no window that shows the page.
fn wait(app: &mut App, time: Duration) {
    let until = Instant::now() + time;
    while Instant::now() < until {
        app.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    settle(app);
}

#[test]
fn a_page_draws_again_when_its_time_came_and_a_window_shows_it() {
    let Some(mut open) = open(&[VIEWS]) else {
        return;
    };
    // A page that asked for nothing draws only after something happens.
    assert_eq!(open.app.plugin_page_redraw(TICKING), None);
    open.press("start");
    let (ticking, still) = (open.drawn(TICKING), open.drawn(STILL));

    // 0 seconds count as 1, and the last call counts.
    let left = open.app.plugin_page_redraw(TICKING).expect("it waits");
    assert!(left <= Duration::from_secs(1), "{left:?}");
    assert_eq!(open.app.plugin_page_redraw(STILL), None);
    assert_eq!(open.drawn(TICKING), ticking);

    // No window shows it, so it doesn't draw, however long that takes.
    wait(&mut open.app, Duration::from_millis(2300));
    assert_eq!(open.drawn(TICKING), ticking);

    // A window shows it: it draws once, though the window asks for each
    // frame, and the other page doesn't draw.
    assert_eq!(open.app.plugin_page_redraw(TICKING), None);
    assert_eq!(open.app.plugin_page_redraw(TICKING), None);
    settle(&mut open.app);
    assert_eq!(open.drawn(TICKING), ticking + 1);
    assert_eq!(open.drawn(STILL), still);

    // It asked again as it drew.
    assert!(open.app.plugin_page_redraw(TICKING).is_some());

    // A newer request takes the place of the one that waited.
    open.press("later");
    let left = open.app.plugin_page_redraw(TICKING).expect("it waits");
    assert!(left > Duration::from_secs(3500), "{left:?}");

    // A page that stops asking stops drawing.
    open.press("stop");
    assert_eq!(open.app.plugin_page_redraw(TICKING), None);

    // The request goes with the plugin.
    open.press("start");
    open.app
        .act_on_plugin("ticker", PluginAction::SetEnabled(false));
    settle(&mut open.app);
    assert_eq!(open.app.plugin_page_redraw(TICKING), None);
}

#[test]
fn a_notification_shows_at_the_time_its_plugin_asked_for() {
    let Some(mut open) = open(&[VIEWS, NOTIFICATIONS]) else {
        return;
    };
    // One waits per plugin: the newer one takes its place.
    open.press("focus");
    assert_eq!(open.said(), "Said: asked for focus");
    open.press("break");
    assert_eq!(open.shown(), [""; 0]);
    wait(&mut open.app, Duration::from_millis(3000));
    assert_eq!(open.shown(), ["break is over"]);

    // It takes back one that waits.
    open.press("focus");
    open.press("withdraw");
    wait(&mut open.app, Duration::from_millis(3000));
    assert_eq!(open.shown(), ["break is over"]);

    // Not later than a day.
    open.press("never");
    assert!(open.said().contains("86400"), "{}", open.said());

    // One that waits goes with its plugin, as the ones that show do.
    open.press("focus");
    open.app
        .act_on_plugin("ticker", PluginAction::SetEnabled(false));
    wait(&mut open.app, Duration::from_millis(3000));
    assert_eq!(open.shown(), [""; 0]);
}

#[test]
fn a_notification_at_a_given_time_needs_the_capability() {
    let Some(mut open) = open(&[VIEWS]) else {
        return;
    };
    open.press("focus");
    assert!(
        open.said().contains("CapabilityNotDeclared"),
        "{}",
        open.said()
    );
}

#[test]
fn a_denied_timer_notification_shows_an_in_app_notice() {
    let Some(mut open) = open(&[VIEWS, NOTIFICATIONS]) else {
        return;
    };
    open.system.notifier.set_denied(true);
    open.press("break");
    assert!(support::notice(&open.app).is_none());

    wait(&mut open.app, Duration::from_millis(3000));
    assert!(open.shown().is_empty());
    let notice = open
        .app
        .notice()
        .expect("denied OS notification shows in-app notice");
    assert_eq!(notice.title, "break is over");
    assert_eq!(notice.kind, app_core::NoticeKind::Done);
    assert!(notice.stays);
}
