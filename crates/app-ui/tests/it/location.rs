//! Run on through AccessKit (ticket 15): the location chip's
//! words for this device, another device, Noura Cloud, a runner and a
//! move under way; the menu of places with the current one checked and
//! the unavailable ones marked; See plans opening Settings > Account;
//! the one-line confirm before something stays behind; and the lines
//! that say why a run stays on this computer.

use crate::support;

use app_core::{MoveFacts, Platform, RunLocation, RunRef, StuckReason, TestPlace, account::Id};
use egui::{
    Key,
    accesskit::{AriaCurrent, Role},
};
use egui_kittest::kittest::{NodeT, Queryable};
use support::orbs::{self, DEFAULT_ORB, Setup, app, opened, record, texts};
use support::{press, settle, wait_until};

fn chat() -> String {
    "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned()
}

fn seeded(id: &str, place: Option<&str>) -> (String, String) {
    let (path, mut text) = record(
        id,
        "Tidy the garden",
        "succeeded",
        false,
        &orbs::days_ago(1),
    );
    if let Some(place) = place {
        text = text.replace("quiet: false\n", &format!("quiet: false\nplace: {place}\n"));
    }
    (
        path,
        text.replace("chat_01jd8x3k9q2m7v4c6b1n0p5r8c", &chat()),
    )
}

fn open(harness: &mut support::kit::Ui, run: &str) {
    app(harness).open_ai_run(
        DEFAULT_ORB,
        Some(&RunRef {
            run: run.to_owned(),
            chat: chat(),
            title: "Tidy the garden".to_owned(),
        }),
        false,
    );
    settle(harness);
}

fn has_text(harness: &support::kit::Ui, text: &str) -> bool {
    texts(harness).iter().any(|shown| shown == text)
}

fn device() -> String {
    Id([0xab; 16]).to_hex()
}

fn sentence_name(platform: Platform) -> String {
    let name = app_core::copy::this_device(platform);
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_lowercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[test]
fn chip_words() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81";
    for platform in [Platform::MacOs, Platform::Windows, Platform::Linux] {
        let Some(mut opened) = opened(Setup {
            provider: true,
            platform: Some(platform),
            files: vec![seeded(run, None)],
            ..Setup::default()
        }) else {
            return;
        };
        let harness = &mut opened.harness;
        open(harness, run);
        let name = app_core::copy::this_device(platform);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Button, &format!("Run on: {name}"))
                .is_some()
        });
        assert_eq!(
            app(harness)
                .run_move_menu(run)
                .unwrap()
                .chip(platform, app_core::i18n::Lang::En),
            name
        );
    }

    // Another device by its sync name, Noura Cloud, a runner by its name,
    // and Moving… while a move is under way.
    let places = SupportPlaces::new();
    let Some(mut opened) = opened(Setup {
        provider: true,
        platform: Some(Platform::MacOs),
        files: vec![
            seeded(run, Some(&places.device)),
            seeded("orb-run_01jd8x3k9q2m7v4c6b1n0p5r82", Some("noura-cloud")),
            seeded(
                "orb-run_01jd8x3k9q2m7v4c6b1n0p5r83",
                Some("runner:homeserver"),
            ),
        ],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_orb_places(places.places.clone());
    settle(harness);
    let cloud = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r82";
    let runner = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r83";
    for (id, name) in [
        (run, "Work Mac"),
        (cloud, "Noura Cloud"),
        (runner, "Home server"),
    ] {
        open(harness, id);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Button, &format!("Run on: {name}"))
                .is_some()
        });
    }
    app(harness).set_run_moving(run, Some(RunLocation::NouraCloud));
    open(harness, run);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Run on: Moving…")
            .is_some()
    });
    let menu = app(harness).run_move_menu(run).unwrap();
    assert!(menu.moving());
    assert_eq!(
        menu.chip(Platform::MacOs, app_core::i18n::Lang::En),
        "Moving…"
    );
}

struct SupportPlaces {
    device: String,
    places: Vec<TestPlace>,
}

impl SupportPlaces {
    fn new() -> Self {
        let device = device();
        Self {
            places: vec![
                TestPlace {
                    location: RunLocation::Device {
                        id: device.clone(),
                        name: "Work Mac".into(),
                    },
                    destination: None,
                    unavailable: None,
                },
                TestPlace {
                    location: RunLocation::Device {
                        id: Id([0xcd; 16]).to_hex(),
                        name: "Study PC".into(),
                    },
                    destination: None,
                    unavailable: Some(app_core::PlaceUnavailable::Off),
                },
                TestPlace {
                    location: RunLocation::Runner {
                        id: "homeserver".into(),
                        name: "Home server".into(),
                    },
                    destination: None,
                    unavailable: None,
                },
                TestPlace {
                    location: RunLocation::Runner {
                        id: "sleeping".into(),
                        name: "Sleeping server".into(),
                    },
                    destination: None,
                    unavailable: Some(app_core::PlaceUnavailable::Asleep),
                },
            ],
            device,
        }
    }
}

#[test]
fn menu_places() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81";
    let Some(mut opened) = opened(Setup {
        provider: true,
        platform: Some(Platform::MacOs),
        files: vec![seeded(run, None)],
        ..Setup::default()
    }) else {
        return;
    };
    let places = SupportPlaces::new();
    let harness = &mut opened.harness;
    app(harness).set_orb_places(places.places.clone());
    app(harness).set_runs_orbs_on_servers(true);
    settle(harness);
    open(harness, run);

    let chip = |harness: &support::kit::Ui| {
        harness
            .query_by_role_and_label(Role::Button, "Run on: This Mac")
            .is_some()
    };
    wait_until(harness, chip);
    harness
        .get_by_role_and_label(Role::Button, "Run on: This Mac")
        .click();
    settle(harness);

    let current = harness.get_by_role_and_label(Role::MenuItem, "This Mac");
    assert_eq!(current.accesskit_node().is_selected(), Some(true));
    let work = harness.get_by_role_and_label(Role::MenuItem, "Work Mac");
    assert!(!work.accesskit_node().is_disabled());
    let off = harness.get_by_role_and_label(Role::MenuItem, "Study PC");
    assert!(off.accesskit_node().is_disabled());
    assert_eq!(off.accesskit_node().description().as_deref(), Some("Off"));
    let asleep = harness.get_by_role_and_label(Role::MenuItem, "Sleeping server");
    assert!(asleep.accesskit_node().is_disabled());
    assert_eq!(
        asleep.accesskit_node().description().as_deref(),
        Some("Asleep")
    );
    let cloud = harness.get_by_role_and_label(Role::MenuItem, "Noura Cloud");
    assert!(!cloud.accesskit_node().is_disabled());
    assert_eq!(
        cloud.accesskit_node().description().as_deref(),
        Some("See plans")
    );

    // Without the paid plan, See plans opens Settings > Account.
    cloud.click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    });
    let account = harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Account");
    assert_eq!(
        account.accesskit_node().aria_current(),
        Some(AriaCurrent::Page)
    );
    press(harness, Key::Escape);

    // Picking an available device moves the run at once; the chip follows.
    wait_until(harness, chip);
    harness
        .get_by_role_and_label(Role::Button, "Run on: This Mac")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Work Mac")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Run on: Work Mac")
            .is_some()
    });
}

#[test]
fn confirm_names_what_stays() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81";
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![seeded(run, None)],
        ..Setup::default()
    }) else {
        return;
    };
    let harness = &mut opened.harness;
    app(harness).set_orb_places(vec![TestPlace {
        location: RunLocation::Runner {
            id: "homeserver".into(),
            name: "Home server".into(),
        },
        destination: None,
        unavailable: None,
    }]);
    app(harness).set_run_move_facts(
        run,
        MoveFacts {
            command: Some("python3 prices.py".into()),
            sign_in_host: Some("github.com".into()),
            stuck: None,
        },
    );
    settle(harness);
    open(harness, run);
    let here = format!(
        "Run on: {}",
        app_core::copy::this_device(Platform::current())
    );
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, &here)
            .is_some()
    });

    harness.get_by_role_and_label(Role::Button, &here).click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Home server")
        .click();
    settle(harness);
    let line = "Stops `python3 prices.py`. Signs out of github.com.";
    wait_until(harness, |harness| has_text(harness, line));
    harness.get_by_role_and_label(Role::Button, "Cancel");
    harness.get_by_role_and_label(Role::Button, "Move");

    // Cancel sends nothing.
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    settle(harness);
    assert_eq!(
        app(harness)
            .run_move_menu(run)
            .unwrap()
            .chip(Platform::current(), app_core::i18n::Lang::En),
        app_core::copy::this_device(Platform::current())
    );
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, &here)
            .is_some()
    });

    // Move sends it, and the Thread gains the line.
    harness.get_by_role_and_label(Role::Button, &here).click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Home server")
        .click();
    settle(harness);
    wait_until(harness, |harness| has_text(harness, line));
    harness.get_by_role_and_label(Role::Button, "Move").click();
    settle(harness);
    let moved = "Moved to Home server. `python3 prices.py` stopped. Signs out of github.com.";
    wait_until(harness, |harness| has_text(harness, moved));
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Run on: Home server")
            .is_some()
    });
}

#[test]
fn stuck_runs_say_why() {
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r81";
    let Some(mut opened) = opened(Setup {
        provider: true,
        files: vec![seeded(run, None)],
        platform: Some(Platform::MacOs),
        ..Setup::default()
    }) else {
        return;
    };
    let places = SupportPlaces::new();
    let harness = &mut opened.harness;
    app(harness).set_orb_places(places.places.clone());
    settle(harness);
    open(harness, run);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Run on: This Mac")
            .is_some()
    });
    let here = sentence_name(Platform::MacOs);
    let cases = [
        (
            StuckReason::UsesApp("Keynote".into()),
            format!("Stays on {here} while it uses Keynote."),
        ),
        (
            StuckReason::FilesOutside,
            format!("Stays on {here} while it uses files outside the workspace."),
        ),
        (
            StuckReason::OwnBrowser,
            format!("Stays on {here} while it uses your browser."),
        ),
    ];
    for (reason, line) in cases {
        app(harness).set_run_move_facts(
            run,
            MoveFacts {
                command: None,
                sign_in_host: None,
                stuck: Some(reason),
            },
        );
        settle(harness);
        harness
            .get_by_role_and_label(Role::Button, "Run on: This Mac")
            .click();
        settle(harness);
        wait_until(harness, |harness| has_text(harness, &line));
        let work = harness.get_by_role_and_label(Role::MenuItem, "Work Mac");
        assert!(
            work.accesskit_node().is_disabled(),
            "places grey out when a run is stuck"
        );
        press(harness, Key::Escape);
        settle(harness);
    }
}
