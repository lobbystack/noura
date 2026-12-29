//! What the footer under a finished answer says, through the shipped Chat
//! plugin: the model, how long the run worked and when it finished. One
//! footer ends each turn, a relaunch says the same, and a chat that draws
//! again doesn't read the run's record again.

use crate::support;
use std::{path::PathBuf, sync::Arc, time::Duration};

use app_core::{App, LanguageChoice, ViewKind, ViewNode};
use local_core::AiToolCall;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
};

const MODEL: &str = "claude-opus-5-5";

struct Chatting {
    app: App,
    provider: Arc<FakeProvider>,
    id: String,
    system: Arc<FakeSystem>,
    _plugin: support::plugins::PluginFolder,
    fixture: Fixture,
}

/// A chat with Claude at 14:04:18 in Toronto.
fn chatting() -> Option<Chatting> {
    chatting_with(&[])
}

/// The same in a workspace that holds `more` files.
fn chatting_with(more: &[(&str, &[u8])]) -> Option<Chatting> {
    let mut files: Vec<(&str, &[u8])> = vec![("Garden.md", b"Beds 1 and 2.\n")];
    files.extend_from_slice(more);
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-12-22T19:04:18Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.set_language(LanguageChoice::En);
    let provider = FakeProvider::new();
    let plugin = ai::with_ai(&mut app, &provider)?;
    let claude = ai::provider("Claude", "anthropic", MODEL, Some("sk-ant-test"));
    let id = app.save_ai_provider(claude).unwrap();
    support::settle(&mut app);
    Some(Chatting {
        app,
        provider,
        id,
        system,
        _plugin: plugin,
        fixture,
    })
}

/// Each message on the page that ends in a footer: its text and the
/// footer's details.
fn footers(app: &App) -> Vec<(String, String)> {
    fn under(node: &ViewNode, found: &mut Vec<(String, String)>) {
        if let ViewKind::Message { text, .. } = &node.kind
            && let Some(ViewKind::Text(details)) = node.children.last().map(|last| &last.kind)
        {
            found.push((text.clone(), details.clone()));
        }
        for child in &node.children {
            under(child, found);
        }
    }
    let mut found = Vec::new();
    under(ai::page(app).root(), &mut found);
    found
}

fn footer(text: &str, details: &str) -> (String, String) {
    (text.to_owned(), details.to_owned())
}

/// The file of the workspace's only run record.
fn record(fixture: &Fixture) -> PathBuf {
    fn under(folder: &std::path::Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                under(&path, found);
            } else if std::fs::read_to_string(&path).is_ok_and(|text| text.contains("\nseconds: "))
            {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    under(&fixture.root, &mut found);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

impl Chatting {
    fn wait(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        ai::wait_until(&mut self.app, what, done);
    }

    /// Ask, and have the answer `text` finish 42 seconds later.
    fn answered(&mut self, text: &str) {
        let before = self.provider.requests().len();
        ai::send(&mut self.app, "What grows here?", &self.id.clone());
        let provider = self.provider.clone();
        self.wait("the request leaves", |_| provider.requests().len() > before);
        self.system.advance(Duration::from_secs(42));
        self.provider.say(before, text);
        self.provider.finish(before);
        self.wait("the answer ends", |app| {
            footers(app).iter().any(|(shown, _)| shown == text)
        });
    }
}

#[test]
fn a_turn_with_tools_ends_in_one_footer_once_its_run_does() {
    let Some(mut chat) = chatting() else {
        return;
    };
    let provider = chat.provider.clone();
    let id = chat.id.clone();
    ai::send(&mut chat.app, "What grows here?", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 1);
    provider.say(0, "I'll look.");
    chat.wait("its words show", |app| {
        ai::lines(app).contains(&"md: I'll look.".to_owned())
    });
    assert!(footers(&chat.app).is_empty(), "the run still works");
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".to_owned(),
            name: "read".to_owned(),
            arguments: serde_json::json!({ "path": "Garden.md" }),
        }],
    );
    chat.wait("the next request leaves", |_| {
        provider.requests().len() == 2
    });
    provider.say(1, "Beds 1 **and** 2.");
    chat.wait("its words show", |app| {
        ai::lines(app).contains(&"md: Beds 1 **and** 2.".to_owned())
    });
    assert!(footers(&chat.app).is_empty(), "the run still works");
    chat.system.advance(Duration::from_secs(42));
    provider.finish(1);
    chat.wait("the footer shows", |app| !footers(app).is_empty());
    assert_eq!(
        footers(&chat.app),
        [footer(
            "Beds 1 **and** 2.",
            "Claude Opus 5.5 \u{b7} 42 s \u{b7} 2:05 PM"
        )]
    );
}

#[test]
fn a_stopped_and_a_failed_answer_keep_their_line_and_get_a_footer() {
    let Some(mut chat) = chatting() else {
        return;
    };
    let provider = chat.provider.clone();
    let id = chat.id.clone();
    ai::send(&mut chat.app, "Count to ten", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 1);
    provider.say(0, "One, two,");
    chat.wait("its words show", |app| {
        ai::lines(app).contains(&"md: One, two,".to_owned())
    });
    ai::stop(&mut chat.app);
    chat.wait("the footer shows", |app| !footers(app).is_empty());
    assert!(ai::lines(&chat.app).contains(&"Stopped.".to_owned()));

    ai::send(&mut chat.app, "Try again", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 2);
    assert_eq!(footers(&chat.app).len(), 1, "the older footer stays");
    provider.say(1, "One,");
    provider.fail(1);
    chat.wait("the next footer shows", |app| footers(app).len() == 2);
    let texts: Vec<String> = footers(&chat.app)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(texts, ["One, two,", "One,"]);
    assert!(
        ai::lines(&chat.app)
            .contains(&"Claude couldn't answer, so send a message to continue.".to_owned())
    );

    // With no text, there's nothing to copy.
    ai::send(&mut chat.app, "Once more", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 3);
    provider.fail(2);
    chat.wait("the failure shows", |app| {
        ai::buttons(app).iter().all(|button| button != "Stop")
    });
    assert_eq!(footers(&chat.app).len(), 2);
}

#[test]
fn a_chat_that_stays_here_says_so_once() {
    let Some(mut chat) = chatting_with(&[
        ("Pay/.noura-domain", b"domain: EREREREREREREREREREREQ\n"),
        ("Pay/Raise.md", b"Ten.\n"),
    ]) else {
        return;
    };
    chat.answered("Tomatoes.");
    let time = "Claude Opus 5.5 \u{b7} 42 s \u{b7} 2:05 PM";
    assert_eq!(footers(&chat.app), [footer("Tomatoes.", time)]);
    let provider = chat.provider.clone();
    let id = chat.id.clone();
    ai::send(&mut chat.app, "What does [[Raise]] say?", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 2);
    provider.say(1, "Ten.");
    provider.finish(1);
    chat.wait("the footer shows", |app| footers(app).len() == 2);
    for (language, line) in [
        (LanguageChoice::En, "Only on this computer"),
        (LanguageChoice::Fr, "Seulement sur cet ordinateur"),
        (LanguageChoice::Es, "Solo en este equipo"),
    ] {
        chat.app.set_language(language);
        support::settle(&mut chat.app);
        let shown = footers(&chat.app);
        assert!(
            shown[0]
                .1
                .starts_with("Claude Opus 5.5 \u{b7} 42 s \u{b7} ")
        );
        assert!(
            shown[1].1.ends_with(&format!(" \u{b7} {line}")),
            "{shown:?}"
        );
    }
}

#[test]
fn the_details_read_in_each_language_and_come_back_after_a_relaunch() {
    let Some(mut chat) = chatting() else {
        return;
    };
    chat.answered("Tomatoes.");
    let said = [
        (LanguageChoice::En, "Dec 22, 2:05 PM"),
        (LanguageChoice::Fr, "22 déc., 14:05"),
        (LanguageChoice::Es, "22 dic, 14:05"),
    ];
    for (language, finished) in &said {
        chat.app.set_language(*language);
        support::settle(&mut chat.app);
        let time = finished.rsplit(", ").next().unwrap();
        let details = format!("Claude Opus 5.5 \u{b7} 42 s \u{b7} {time}");
        assert_eq!(
            footers(&chat.app),
            [footer("Tomatoes.", &details)],
            "today it's only the time"
        );
    }

    let Chatting {
        app,
        system,
        fixture,
        _plugin,
        ..
    } = chat;
    drop(app);
    system.advance(Duration::from_secs(24 * 60 * 60));
    let mut app = fixture.app_with(system);
    app.set_ai_client(FakeProvider::new());
    ai::wait_until(&mut app, "the chat is listed", |app| {
        app.plugin_frame().page(ai::PAGE).is_some() && ai::chat_ids(app).len() == 1
    });
    let id = ai::chat_ids(&app)[0].clone();
    ai::open_chat(&mut app, &id);
    for (language, finished) in said {
        app.set_language(language);
        let details = format!("Claude Opus 5.5 \u{b7} 42 s \u{b7} {finished}");
        ai::wait_until(&mut app, &details, |app| {
            footers(app) == [footer("Tomatoes.", &details)]
        });
    }
}

#[test]
fn a_runs_record_is_read_once_until_its_file_changes() {
    let Some(mut chat) = chatting() else {
        return;
    };
    chat.answered("Tomatoes.");
    // The run may still write its record after its footer shows, which
    // reads it once more.
    support::settle(&mut chat.app);
    let reads = chat.app.answer_record_reads();
    assert!(reads > 0);
    let provider = chat.provider.clone();
    let id = chat.id.clone();
    // The chat draws again for each piece of the next answer.
    ai::send(&mut chat.app, "And in the shade?", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 2);
    let mut text = String::new();
    for word in ["Mint", " and", " ferns", " do."] {
        provider.say(1, word);
        text.push_str(word);
        let line = format!("md: {text}");
        chat.wait("the word shows", |app| ai::lines(app).contains(&line));
    }
    assert_eq!(chat.app.answer_record_reads(), reads, "none read again");
    ai::stop(&mut chat.app);
    chat.wait("the footer shows", |app| footers(app).len() == 2);
}

#[test]
fn a_chat_that_draws_again_reads_its_files_once() {
    let Some(mut chat) = chatting() else {
        return;
    };
    let provider = chat.provider.clone();
    let id = chat.id.clone();
    ai::send(&mut chat.app, "Count to twenty", &id);
    chat.wait("the request leaves", |_| provider.requests().len() == 1);
    let (draws, reads) = chat.app.chat_draws();
    let mut text = String::new();
    for number in 1..=20 {
        let word = format!("{number}, ");
        provider.say(0, &word);
        text.push_str(&word);
        let line = format!("md: {}", text.trim_end());
        chat.wait("the number shows", |app| {
            ai::lines(app).iter().any(|shown| shown.trim_end() == line)
        });
    }
    let (now_drawn, now_read) = chat.app.chat_draws();
    let (draws, reads) = (now_drawn - draws, now_read - reads);
    assert!(draws >= 20, "{draws}");
    // A file that changes between two reads of one redraw, as the run's
    // record can, has it read again.
    assert!(
        reads >= draws && reads * 2 < draws * 3,
        "{reads} for {draws}"
    );
    provider.finish(0);
    chat.wait("the footer shows", |app| footers(app).len() == 1);
}

#[test]
fn what_isnt_known_is_left_out() {
    let Some(mut chat) = chatting() else {
        return;
    };
    chat.answered("Tomatoes.");
    // Another app changed the record.
    let file = record(&chat.fixture);
    let text = std::fs::read_to_string(&file).unwrap();
    let changed: String = text
        .lines()
        .map(|line| {
            if line.starts_with("seconds: ") {
                "seconds: 125\n".to_owned()
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    std::fs::write(&file, changed).unwrap();
    chat.app.set_language(LanguageChoice::Fr);
    chat.wait("the footer reads the record again", |app| {
        footers(app)
            == [footer(
                "Tomatoes.",
                "Claude Opus 5.5 \u{b7} 2 min \u{b7} 14:05",
            )]
    });
    // Without its record, how long it worked isn't known.
    std::fs::remove_file(&file).unwrap();
    chat.app.set_language(LanguageChoice::Es);
    chat.wait("the footer leaves it out", |app| {
        let footers = footers(app);
        let details: Vec<&str> = footers[0].1.split(" \u{b7} ").collect();
        // The message says when it ended, by this computer's own clock.
        details.len() == 2 && details[0] == "Claude Opus 5.5" && details[1].contains(':')
    });
}
