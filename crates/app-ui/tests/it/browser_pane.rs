//! The browser pane through AccessKit and egui_kittest (ticket 14): the
//! newest screencast frame as an image with the page's address, the Orb's
//! cursor with its name, Take over and Done with input reaching the
//! page, sign-in and payment waits, Open larger, and the waiting list's
//! Sign in and Pay.

use std::sync::Arc;

use crate::support::{
    FakePicker, FakeSystem, create_workspace, harness_on, kit,
    pane::{FakePane, PANE_RUN, is_key, is_press, is_wheel},
    plugins, settle, wait_until,
};
use app_core::{AiBrowserWait, App, BrowserControl, Platform, WaitingAction, WaitingKind};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};

struct Opened {
    harness: kit::Ui,
    fake: FakePane,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

fn opened() -> Option<Opened> {
    let kit = plugins::built("kit_plugin")?;
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let folder = plugins::folder(parent.path(), &plugins::kit_manifest(), "plugin.wasm", &kit);
    plugins::install_and_enable(app_data.path(), &folder, "kit");
    let fake = FakePane::for_run();
    let installed = fake.clone();
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
        move |app| {
            app.set_browser_pane_controller(Arc::new(installed));
        },
    );
    settle(&mut harness);
    kit::open_page(&mut harness, "Host");
    Some(Opened {
        harness,
        fake,
        _folders: (app_data, parent),
    })
}

fn app(harness: &mut kit::Ui) -> &mut App {
    harness.state_mut().app_mut()
}

#[test]
fn shows_frames() {
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    fake.send_frame("https://shop.example/a", [255, 0, 0]);
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/a")
            .is_some()
    });
    assert_eq!(
        app(&mut harness)
            .browser_pane(PANE_RUN)
            .unwrap()
            .frame
            .unwrap()
            .seq,
        1
    );
    // The address shows above the frame.
    assert!(harness.query_by_label("https://shop.example/a").is_some());
    // A newer frame replaces it.
    fake.send_frame("https://shop.example/b", [0, 255, 0]);
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/b")
            .is_some()
    });
    assert_eq!(
        app(&mut harness)
            .browser_pane(PANE_RUN)
            .unwrap()
            .frame
            .unwrap()
            .seq,
        2
    );
    assert!(harness.query_by_label("https://shop.example/b").is_some());
}

#[test]
fn the_cursor_names_the_orb() {
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    fake.send_frame("https://shop.example/a", [255, 0, 0]);
    fake.set_cursor(Some((640.0, 400.0)));
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Label, "Noura").is_some()
    });
    let pane = app(&mut harness).browser_pane(PANE_RUN).unwrap();
    assert_eq!(pane.cursor, Some((640.0, 400.0)));
    assert_eq!(pane.orb_name, "Noura");
}

#[test]
fn take_over_and_hand_back() {
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    fake.send_frame("https://shop.example/a", [255, 0, 0]);
    settle(&mut harness);
    // Take over.
    harness
        .get_by_role_and_label(Role::Button, "Take over")
        .click();
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Button, "Done").is_some()
    });
    assert_eq!(fake.take_overs(), 1);
    assert_eq!(fake.control(), BrowserControl::You);
    // Click the page: the press and release reach the browser.
    let image = harness
        .get_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/a")
        .rect();
    let center = image.center();
    harness.event(egui::Event::PointerMoved(center));
    harness.run_steps(2);
    harness.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(3);
    // A scroll over the pane reaches the page too.
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -40.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(3);
    // A key reaches the page while the pane has the focus from the click.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let inputs = fake.inputs();
    assert!(inputs.iter().any(is_press), "{inputs:?}");
    assert!(inputs.iter().any(is_wheel), "{inputs:?}");
    assert!(inputs.iter().any(is_key), "{inputs:?}");
    // Done hands control back.
    harness.get_by_role_and_label(Role::Button, "Done").click();
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Button, "Take over")
            .is_some()
    });
    assert_eq!(fake.dones(), 1);
    assert_eq!(fake.control(), BrowserControl::Orb);
}

#[test]
fn the_orb_waits_while_you_drive() {
    // The controller already holds the Orb's calls while a takeover exists
    // (ticket 26); here the pane is in your hands and keeps the focus and
    // input until Done. The input before Take over is refused.
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    fake.send_frame("https://shop.example/a", [255, 0, 0]);
    settle(&mut harness);
    let image = harness
        .get_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/a")
        .rect();
    harness.event(egui::Event::PointerMoved(image.center()));
    harness.run_steps(2);
    harness.event(egui::Event::PointerButton {
        pos: image.center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: image.center(),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(3);
    assert!(
        fake.inputs().is_empty(),
        "input reached the page before Take over"
    );
}

fn wait_item(site: &str, pays: bool) -> AiBrowserWait {
    AiBrowserWait {
        run: PANE_RUN.to_owned(),
        call: "call_1".to_owned(),
        orb: "orb_00000000000000000000000000".to_owned(),
        orb_title: "Noura".to_owned(),
        run_title: "Trip".to_owned(),
        site: site.to_owned(),
        pays,
        since: jiff::Timestamp::now(),
    }
}

fn wait_for_you(pays: bool) {
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    let site = if pays {
        "shop.example"
    } else {
        "login.example"
    };
    fake.send_frame(&format!("https://{site}/"), [255, 0, 0]);
    app(&mut harness).add_browser_wait(wait_item(site, pays));
    settle(&mut harness);
    let title = if pays {
        format!("Pay on {site}")
    } else {
        format!("Sign in to {site}")
    };
    let action = if pays { "Pay" } else { "Sign in" };
    // The pane and Waiting for you both show the wait; the pane has its
    // button.
    wait_until(&mut harness, |h| {
        h.query_all(By::new().label(&title)).count() >= 2
            && h.query_all(By::new().role(Role::Button).label(action))
                .count()
                >= 1
    });
    // Waiting for you lists the same item on the Host test page.
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::List, "Waiting for you")
            .is_some_and(|list| {
                list.query_by_role_and_label(Role::Group, &format!("{title}, Noura"))
                    .is_some()
            })
    });
    let item = app(&mut harness)
        .waiting()
        .into_iter()
        .find(|item| item.line() == title)
        .expect("the wait in Waiting for you");
    assert!(matches!(
        item.kind,
        WaitingKind::BrowserWait { ref host, pays: p } if host == site && p == pays
    ));
    // Its button takes over the browser, and the pane's Done ends the wait.
    assert_eq!(
        item.actions(),
        [if pays {
            WaitingAction::Pay
        } else {
            WaitingAction::SignIn
        }]
    );
    // The card's button is Take over.
    harness
        .get_by_role_and_label(Role::Group, &format!("{title}, Noura"))
        .get_by_role_and_label(Role::Button, action)
        .click();
    settle(&mut harness);
    assert_eq!(fake.take_overs(), 1);
    assert_eq!(fake.control(), BrowserControl::You);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Button, "Done").is_some()
    });
    harness.get_by_role_and_label(Role::Button, "Done").click();
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.state().app().ai_browser_waits().is_empty()
            && h.query_all(By::new().label(&title)).count() == 0
    });
    // The wait ended: the run goes on.
    assert!(app(&mut harness).ai_browser_waits().is_empty());
}

#[test]
fn sign_in_waits_for_you() {
    wait_for_you(false);
}

#[test]
fn payment_waits_for_you() {
    wait_for_you(true);
}

#[test]
fn open_larger_opens_its_own_tab() {
    let Some(opened) = opened() else {
        return;
    };
    let Opened {
        mut harness,
        fake,
        _folders,
    } = opened;
    fake.send_frame("https://shop.example/a", [255, 0, 0]);
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Button, "Expand").is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "Expand")
        .click();
    settle(&mut harness);
    let app = harness.state().app();
    assert_eq!(app.tabs().len(), 2);
    assert_eq!(app.active_tab().unwrap().title(), "Browser");
    // The same controls are there.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Take over")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Noura's browser, https://shop.example/a")
            .is_some()
    );
}

#[test]
fn inline_orb_sign_in_wait_shows_inside_conversation_without_external_card() {
    use app_core::{
        CapabilityChoice,
        ai_client::{AiProviderEventStream, AiStreamer, ResolvedAiStreamRequest, Result},
    };
    use std::{future::Future, pin::Pin};

    struct HoldOpen;
    impl AiStreamer for HoldOpen {
        fn stream(
            &self,
            _request: ResolvedAiStreamRequest,
        ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
            Box::pin(async {
                let stream: AiProviderEventStream = Box::pin(futures::stream::pending());
                Ok(stream)
            })
        }
    }

    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(
        app_data.path(),
        parent.path(),
        &[plugins::CHAT, plugins::ORBS],
        true,
    )
    .is_none()
    {
        return;
    }
    crate::support::set_up_provider(app_data.path());
    let fake = FakePane::default();
    let installed = fake.clone();
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
        move |app| {
            app.set_ai_client(Arc::new(HoldOpen));
            app.set_browser_pane_controller(Arc::new(installed));
        },
    );
    settle(&mut harness);
    let orb = app(&mut harness).create_orb("Research").unwrap();
    app(&mut harness)
        .choose_orb_capability(&orb.id, &CapabilityChoice::Browser(true))
        .unwrap();
    let started = app(&mut harness)
        .send_to_orb(&orb.id, "Sign in at login.example")
        .unwrap();
    fake.send_frame("https://login.example/", [255, 0, 0]);
    app(&mut harness).add_browser_wait(AiBrowserWait {
        run: started.id.clone(),
        call: "call_1".to_owned(),
        orb: orb.id.clone(),
        orb_title: "Research".to_owned(),
        run_title: "Sign in at login.example".to_owned(),
        site: "login.example".to_owned(),
        pays: false,
        since: jiff::Timestamp::now(),
    });
    settle(&mut harness);

    // No external "Waiting for you" list outside conversations on Files.
    kit::open_page(&mut harness, "Files");
    assert!(
        harness
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_none()
    );

    // Open Orbs and select Research: both the inline Sign in card and the
    // live browser pane render inside the conversation, with no external list.
    kit::open_page(&mut harness, "Orbs");
    let option = harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .query_all(By::new().role(Role::ListBoxOption))
        .find_map(|row| {
            let label = row.accesskit_node().label()?;
            label.starts_with("Research").then(|| label.to_owned())
        })
        .expect("Research listed on Orbs");
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, &option)
        .click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_none()
    );
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Image, "Research's browser, https://login.example/")
            .is_some()
            && h.query_by_role(Role::Log).is_some_and(|log| {
                log.query_by_role_and_label(Role::Group, "Sign in to login.example, Research")
                    .is_some()
            })
    });

    // Clicking Sign in takes over the browser pane; Done hands it back and
    // clears the wait.
    harness
        .get_by_role(Role::Log)
        .get_by_role_and_label(Role::Group, "Sign in to login.example, Research")
        .get_by_role_and_label(Role::Button, "Sign in")
        .click();
    settle(&mut harness);
    assert_eq!(fake.take_overs(), 1);
    assert_eq!(fake.control(), BrowserControl::You);
    wait_until(&mut harness, |h| {
        h.query_by_role_and_label(Role::Button, "Done").is_some()
    });
    harness.get_by_role_and_label(Role::Button, "Done").click();
    settle(&mut harness);
    wait_until(&mut harness, |h| {
        h.state().app().ai_browser_waits().is_empty()
    });
    assert_eq!(fake.dones(), 1);
    assert_eq!(fake.control(), BrowserControl::Orb);
}
