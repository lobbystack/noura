//! What two people type, move and delete at the same time, over a
//! connection as homes and trains have it. Nothing anyone wrote may go
//! missing, and both computers end with the same bytes.

use std::path::Path;
use std::time::Duration;

use egui::{Event, Key, Modifiers};

use super::Computer;
use super::link::Quality;
use super::smooth::{Room, Who};

/// A usual connection abroad: 100 ms, and one packet in a hundred lost.
fn usual() -> Quality {
    Quality {
        lost_per_mille: 10,
        ..Quality::round_trip(100)
    }
}

const SOON: Duration = Duration::from_secs(60);

/// How many of `letters` `text` holds, in all.
fn count(text: &str, letters: &str) -> usize {
    text.chars().filter(|c| letters.contains(*c)).count()
}

/// Every file of a workspace by its path, without Noura's own.
fn files(computer: &Computer) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, at: &Path, found: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, found);
            } else if let Ok(bytes) = std::fs::read(&path) {
                let relative = path.strip_prefix(root).unwrap();
                found.insert(relative.to_string_lossy().into_owned(), bytes);
            }
        }
    }
    let mut found = std::collections::BTreeMap::new();
    walk(&computer.folder, &computer.folder, &mut found);
    found
}

/// What a computer holds: its files, and what it asks you to look at.
fn held(computer: &Computer) -> String {
    use app_core::folder_sync::FolderSyncBackend;
    let files: std::collections::BTreeMap<_, _> = files(computer)
        .into_iter()
        .map(|(path, bytes)| (path, String::from_utf8_lossy(&bytes).into_owned()))
        .collect();
    let screen = FolderSyncBackend::screen(&*computer.account);
    format!(
        "{files:?}, conflicts {:?}, skipped {:?}, pending {}, attention {:?}, error {:?}",
        screen.conflicts, screen.skipped, screen.pending, screen.attention, screen.last_error
    )
}

/// Draws both windows until `done`, and says what each holds if it never is.
fn wait_for(
    room: &mut Room,
    what: &str,
    limit: Duration,
    done: impl Fn(&Computer, &Computer) -> bool,
) {
    let limit = app_core::patience(limit);
    let end = std::time::Instant::now() + limit;
    while !done(&room.a, &room.b) {
        assert!(
            std::time::Instant::now() < end,
            "{what}: not after {limit:?}\nA {}\nB {}",
            held(&room.a),
            held(&room.b)
        );
        room.turn();
    }
}

fn undo(computer: &mut Computer) {
    // The windows run as on Windows, so Ctrl is the command key.
    computer
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::Z);
    computer.harness.run_steps(3);
}

#[test]
fn both_typing_in_one_word_lose_no_letter() {
    let mut room = Room::live(Who::TwoPeople, usual());
    for _ in 0..40 {
        room.type_a("à");
        room.rest(Duration::from_millis(45));
        room.type_b("ß");
        room.rest(Duration::from_millis(45));
    }
    room.within("every letter arrives", SOON, |a, b| {
        [a, b].iter().all(|c| {
            let text = c.file("Plan.md");
            count(&text, "à") == 40 && count(&text, "ß") == 40
        })
    });
    room.same(SOON);
}

#[test]
fn a_long_paste_lands_beside_what_the_other_types() {
    let mut room = Room::live(Who::TwoPeople, usual());
    let pasted: String = (0..600)
        .map(|line| format!("Pasted line {line}, with a few words more.\n"))
        .collect();
    room.a.harness.event(Event::Paste(pasted.clone()));
    room.a.harness.run_steps(2);
    for _ in 0..30 {
        room.type_b("ß");
        room.rest(Duration::from_millis(60));
    }
    room.within("the paste and the letters arrive", SOON, |a, b| {
        [a, b].iter().all(|c| {
            let text = c.file("Plan.md");
            count(&text, "ß") == 30 && text.contains("Pasted line 599,")
        })
    });
    let text = room.same(SOON);
    let lines = (0..600)
        .filter(|line| text.contains(&format!("Pasted line {line}, ")))
        .count();
    assert!(lines >= 599, "{lines} of 600 lines whole");
}

#[test]
fn undo_takes_back_only_your_own() {
    let mut room = Room::live(Who::TwoPeople, usual());
    room.type_a("mistake ");
    room.type_b("keep ");
    room.within("both arrive", SOON, |a, b| {
        [a, b]
            .iter()
            .all(|c| c.file("Plan.md").contains("mistake ") && c.file("Plan.md").contains("keep "))
    });
    undo(&mut room.a);
    room.within("the undo arrives", SOON, |a, b| {
        [a, b]
            .iter()
            .all(|c| !c.file("Plan.md").contains("mistake"))
    });
    let text = room.same(SOON);
    assert!(text.contains("keep "), "{text:?}");
}

#[test]
fn what_both_wrote_offline_meets_again() {
    let mut room = Room::live(Who::TwoPeople, usual());
    room.link_a.cut();
    room.link_b.cut();
    room.type_a("from the train ");
    room.type_b("from the plane ");
    std::fs::write(room.a.folder.join("Ideas.md"), "# Ana's ideas\n").unwrap();
    std::fs::write(room.b.folder.join("Ideas.md"), "# Ben's ideas\n").unwrap();
    room.rest(Duration::from_secs(12));
    let tries = room.link_a.take_refused();
    println!("{tries} tries in 12 s without a connection");
    assert!(tries <= 12, "{tries} tries in 12 s");
    room.link_a.restore();
    room.link_b.restore();
    let text = room.same_after(Duration::from_secs(90), "from the plane ");
    assert!(text.contains("from the train "), "{text:?}");
    // Both notes named Ideas are still there, on both computers.
    wait_for(
        &mut room,
        "both ideas stay",
        Duration::from_secs(90),
        |a, b| {
            [a, b].iter().all(|c| {
                let all = files(c);
                let holds = |words: &str| {
                    all.values()
                        .any(|bytes| String::from_utf8_lossy(bytes).contains(words))
                };
                holds("Ana's ideas") && holds("Ben's ideas")
            }) || conflicts(a) + conflicts(b) > 0
        },
    );
    println!(
        "A {:?}, {} to review",
        files(&room.a).keys(),
        conflicts(&room.a)
    );
    println!(
        "B {:?}, {} to review",
        files(&room.b).keys(),
        conflicts(&room.b)
    );
}

/// The conflicts the Sync section lists.
pub fn conflicts(computer: &Computer) -> usize {
    use app_core::folder_sync::FolderSyncBackend;
    FolderSyncBackend::screen(&*computer.account)
        .conflicts
        .len()
}

#[test]
fn a_note_renamed_under_someone_keeps_what_they_type() {
    let mut room = Room::live(Who::TwoPeople, usual());
    room.type_b("before ");
    std::fs::rename(
        room.a.folder.join("Plan.md"),
        room.a.folder.join("Garden.md"),
    )
    .unwrap();
    for letter in "while it moves ".chars() {
        room.type_b(&letter.to_string());
        room.rest(Duration::from_millis(80));
    }
    wait_for(&mut room, "both hold the renamed note", SOON, |a, b| {
        let (left, right) = (files(a), files(b));
        left == right
            && left.get("Garden.md").is_some_and(|bytes| {
                let text = String::from_utf8_lossy(bytes);
                text.contains("before ") && text.contains("while it moves ")
            })
            && !left.contains_key("Plan.md")
    });
}

#[test]
fn a_note_deleted_under_someone_keeps_what_they_type() {
    let mut room = Room::live(Who::TwoPeople, usual());
    std::fs::remove_file(room.a.folder.join("Plan.md")).unwrap();
    for letter in "still writing ".chars() {
        room.type_b(&letter.to_string());
        room.rest(Duration::from_millis(80));
    }
    room.rest(Duration::from_secs(15));
    let kept = files(&room.b)
        .values()
        .any(|bytes| String::from_utf8_lossy(bytes).contains("still writing "));
    println!(
        "deleted:\nA {}\nB {}\nB's window: {:?}",
        held(&room.a),
        held(&room.b),
        room.b.labels()
    );
    assert!(kept, "what Ben typed is in none of his files");
}

#[test]
fn another_app_writing_the_open_note_merges() {
    let mut room = Room::live(Who::TwoPeople, usual());
    for round in 0..5 {
        room.type_a("typed ");
        room.type_b("also ");
        room.rest(Duration::from_millis(700));
        let path = room.a.folder.join("Plan.md");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}Agent line {round}.\n")).unwrap();
        println!("{round}: the agent read {text:?}");
        room.rest(Duration::from_millis(900));
    }
    room.within("everything arrives", SOON, |a, b| {
        [a, b].iter().all(|c| {
            let text = c.file("Plan.md");
            text.matches("typed ").count() == 5
                && text.matches("also ").count() == 5
                && (0..5).all(|round| text.contains(&format!("Agent line {round}.")))
        })
    });
    room.same(SOON);
}

#[test]
fn every_script_survives() {
    let mut room = Room::live(Who::TwoPeople, usual());
    let words = [
        "déjà vu, œuvre, ñandú ",
        "e\u{301}te\u{301} ",
        "👩‍👩‍👧‍👦🇨🇦👍🏽 ",
        "日本語の入力 ",
        "שלום עולם ",
        "مرحبا بالعالم ",
        "𝒜𝓃𝒶 ",
    ];
    for (index, word) in words.iter().enumerate() {
        if index % 2 == 0 {
            room.type_a(word);
        } else {
            room.type_b(word);
        }
        room.rest(Duration::from_millis(150));
    }
    let all = |text: &str| words.iter().all(|word| text.contains(word));
    room.within("every word arrives whole", SOON, |a, b| {
        all(&a.file("Plan.md")) && all(&b.file("Plan.md"))
    });
    room.same(SOON);
}

/// A note with Windows line ends stays as it is on both sides.
#[test]
fn windows_line_ends_stay() {
    let mut room = Room::new(Who::TwoPeople, usual());
    let bytes = "# Notes\r\n\r\nOne.\r\nTwo.\r\n";
    std::fs::write(room.a.folder.join("Windows.md"), bytes).unwrap();
    room.within("it arrives", SOON, |_, b| {
        files(b).get("Windows.md").map(Vec::as_slice) == Some(bytes.as_bytes())
    });
    room.rest(Duration::from_secs(3));
    room.a.open("Windows");
    room.b.open("Windows");
    room.type_b("Ben ");
    room.within("Ben's word arrives", SOON, |a, b| {
        a.file("Windows.md") == b.file("Windows.md") && a.file("Windows.md").contains("Ben ")
    });
    let text = room.a.file("Windows.md");
    assert_eq!(text.replace("Ben ", ""), bytes);
}

/// Files another app wrote while there was no connection go out once it's
/// back, without a wait for the next look through the whole folder.
#[test]
fn files_written_offline_go_out_when_the_connection_is_back() {
    let mut room = Room::live(Who::TwoPeople, usual());
    room.link_a.cut();
    room.rest(Duration::from_secs(3));
    room.link_a.take_requests();
    room.link_a.take_refused();
    std::fs::write(room.a.folder.join("Offline.md"), "# Offline\n").unwrap();
    room.rest(Duration::from_secs(12));
    room.link_a.restore();
    let started = tokio::time::Instant::now();
    wait_for(&mut room, "the file", Duration::from_secs(150), |_, b| {
        files(b).contains_key("Offline.md")
    });
    for (at, request) in room.link_a.take_requests() {
        match at.checked_duration_since(started) {
            Some(after) => println!("  +{after:.1?} {request}"),
            None => println!("  -{:.1?} {request}", started - at),
        }
    }
    println!(
        "the file written offline arrived after {:?}",
        started.elapsed()
    );
    assert!(started.elapsed() < Duration::from_secs(40));
}

/// A task as Noura writes it, with `line` in its properties.
pub fn task(line: &str) -> String {
    format!(
        "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8k\ntype: task\ntitle: Water\n{line}\n---\n\nWater the garden.\n"
    )
}

/// Two people change one task, each without the other's change: both
/// changes stay, in the file or as a version to choose.
#[test]
fn a_task_both_changed_offline_keeps_both_changes() {
    let mut room = Room::new(Who::TwoPeople, usual());
    std::fs::write(room.a.folder.join("Water.md"), task("status: todo")).unwrap();
    wait_for(&mut room, "the task arrives", SOON, |_, b| {
        files(b).contains_key("Water.md")
    });
    room.rest(Duration::from_secs(3));
    room.link_a.cut();
    room.link_b.cut();
    room.rest(Duration::from_secs(1));
    let mine = task("status: done");
    let theirs = task("status: todo\ndue: 2027-01-05");
    std::fs::write(room.a.folder.join("Water.md"), &mine).unwrap();
    std::fs::write(room.b.folder.join("Water.md"), &theirs).unwrap();
    room.rest(Duration::from_secs(5));
    room.link_a.restore();
    room.link_b.restore();
    wait_for(&mut room, "both changes stay", SOON, |a, b| {
        let one_file = files(a) == files(b)
            && String::from_utf8_lossy(&files(a)["Water.md"]).contains("due: 2027-01-05")
            && String::from_utf8_lossy(&files(a)["Water.md"]).contains("status: done");
        one_file || (conflicts(a) == 1 && conflicts(b) == 1)
    });
    println!("A {}\nB {}", held(&room.a), held(&room.b));
    // The choice says what each version holds that the other doesn't.
    use app_core::folder_sync::FolderSyncBackend;
    let screen = FolderSyncBackend::screen(&*room.b.account);
    for conflict in screen.conflicts {
        let mut only: Vec<_> = conflict.branches.iter().map(|b| b.only.clone()).collect();
        only.sort();
        assert_eq!(
            only,
            [
                vec!["status: done".to_owned()],
                vec!["status: todo".to_owned(), "due: 2027-01-05".to_owned()]
            ]
        );
    }
}

/// The other member, once Ana's window lists them.
pub fn other_member(room: &mut Room) -> app_core::members::Id {
    use app_core::members::{MembersAction, MembersBackend};
    MembersBackend::act(&*room.a.account, MembersAction::Refresh);
    let limit = std::time::Instant::now() + SOON;
    loop {
        let screen = MembersBackend::screen(&*room.a.account);
        if let Some(member) = screen.members.iter().find(|member| member.removable) {
            return member.account;
        }
        assert!(std::time::Instant::now() < limit, "{screen:?}");
        room.rest(Duration::from_millis(200));
    }
}

/// Ben types on while Ana takes his right to write. Every word stays in his
/// file, and he learns why nothing goes out.
fn keeps_typing_through(
    change: impl FnOnce(app_core::members::Id) -> app_core::members::MembersAction,
) -> Room {
    use app_core::folder_sync::FolderSyncBackend;
    use app_core::members::MembersBackend;
    let mut room = Room::live(Who::TwoPeople, usual());
    let ben = other_member(&mut room);
    MembersBackend::act(&*room.a.account, change(ben));
    let mut typed = String::new();
    for number in 0..60 {
        let word = format!("w{number} ");
        room.type_b(&word);
        typed += &word;
        room.rest(Duration::from_millis(150));
    }
    let shown = room.b.shown();
    let screen = FolderSyncBackend::screen(&*room.b.account);
    println!(
        "Ben sees {:?}, phase {:?}, attention {:?}, error {:?}",
        shown, screen.phase, screen.attention, screen.last_error,
    );
    wait_for(&mut room, "Ben's words reach his file", SOON / 3, |_, b| {
        b.file("Plan.md").contains(&typed)
    });
    room.rest(Duration::from_secs(5));
    assert!(room.b.file("Plan.md").contains(&typed));
    assert!(room.b.shown().contains(&typed));
    println!(
        "Ben's sync: {:?}",
        FolderSyncBackend::screen(&*room.b.account)
    );
    room
}

/// A member made a viewer keeps their words, which go out once they may
/// write again.
#[test]
fn someone_made_viewer_while_typing_keeps_their_words() {
    use app_core::members::{MembersAction, MembersBackend, Role};
    let typed: String = (0..60).map(|number| format!("w{number} ")).collect();
    let set = |role| move |account| MembersAction::SetRole { account, role };
    let mut room = keeps_typing_through(set(Role::Viewer));
    room.type_a("meanwhile ");
    room.rest(Duration::from_secs(5));
    let ben = other_member(&mut room);
    MembersBackend::act(&*room.a.account, set(Role::Editor)(ben));
    wait_for(&mut room, "both changes stay", SOON, |a, b| {
        let one_file = files(a) == files(b)
            && a.file("Plan.md").contains(&typed)
            && a.file("Plan.md").contains("meanwhile ");
        one_file || (conflicts(a) == 1 && conflicts(b) == 1)
    });
    println!("A {}\nB {}", held(&room.a), held(&room.b));
}

/// Sync paused, then off, while Ben types: the words stay in his file, and
/// go out once it's on again.
#[test]
fn words_typed_while_sync_is_paused_stay_and_go_out_later() {
    use app_core::folder_sync::{FolderSyncAction, FolderSyncBackend};
    let mut room = Room::live(Who::OnePerson, usual());
    for (number, stop, start) in [
        (1, FolderSyncAction::Pause, FolderSyncAction::Resume),
        (2, FolderSyncAction::TurnOff, FolderSyncAction::TurnOn),
    ] {
        room.type_b("before");
        FolderSyncBackend::act(&*room.b.account, stop);
        for word in 0..20 {
            room.type_b(&format!(" p{number}x{word}"));
            room.rest(Duration::from_millis(100));
        }
        room.type_b(" ");
        room.type_a(&format!("other{number} "));
        let end: String = (0..20).map(|word| format!(" p{number}x{word}")).collect();
        wait_for(&mut room, "the words reach the file", SOON / 3, |_, b| {
            b.file("Plan.md").contains(&end)
        });
        FolderSyncBackend::act(&*room.b.account, start);
        let other = format!("other{number} ");
        wait_for(&mut room, "both hold both", SOON, |a, b| {
            let text = a.file("Plan.md");
            // Each word once.
            let first = format!("p{number}x0 ");
            text == b.file("Plan.md")
                && text.contains(&end)
                && text.contains(&other)
                && text.matches(&first).count() == 1
        });
        println!("round {number}: {}", held(&room.b));
    }
}

/// A person removes their other computer while typing on it: the words stay
/// in that computer's file.
#[test]
fn a_computer_removed_while_typing_keeps_its_words() {
    use app_core::account::{AccountAction, AccountBackend, AccountPhase};
    use app_core::folder_sync::FolderSyncBackend;
    let mut room = Room::live(Who::OnePerson, usual());
    let other = loop {
        if let AccountPhase::SignedIn(view) = AccountBackend::screen(&*room.a.account).phase
            && let Some(other) = view.devices.iter().find(|device| !device.this_device)
        {
            break other.device;
        }
        room.rest(Duration::from_millis(200));
    };
    AccountBackend::act(&*room.a.account, AccountAction::Remove(other));
    room.rest(Duration::from_millis(300));
    AccountBackend::act(&*room.a.account, AccountAction::ConfirmRemove);
    let mut typed = String::new();
    for number in 0..60 {
        let word = format!("w{number} ");
        room.type_b(&word);
        typed += &word;
        room.rest(Duration::from_millis(150));
    }
    wait_for(&mut room, "the words reach the file", SOON / 3, |_, b| {
        b.file("Plan.md").contains(&typed)
    });
    room.rest(Duration::from_secs(10));
    println!(
        "B's account {:?}\nB's sync {:?}",
        AccountBackend::screen(&*room.b.account),
        FolderSyncBackend::screen(&*room.b.account)
    );
    assert!(room.b.file("Plan.md").contains(&typed));
    assert!(room.b.shown().contains(&typed));
}

/// Both drop for a while and type on: the connection comes back by itself.
fn drops_for(time: Duration) {
    let mut room = Room::live(Who::TwoPeople, usual());
    room.link_a.silence();
    room.link_b.cut();
    let end = std::time::Instant::now() + time;
    let (mut a, mut b) = (0, 0);
    while std::time::Instant::now() < end {
        room.type_a("à");
        a += 1;
        room.rest(Duration::from_millis(400).min(time / 12));
        room.type_b("ß");
        b += 1;
        room.rest(Duration::from_millis(400).min(time / 12));
    }
    room.link_a.take_requests();
    room.link_b.take_requests();
    room.link_a.restore();
    room.link_b.restore();
    if std::env::var("TRACE").is_ok() {
        let t0 = std::time::Instant::now();
        let mut last = (0, 0, 0, 0);
        while t0.elapsed() < Duration::from_secs(60) {
            room.rest(Duration::from_millis(200));
            let of = |c: &Computer, l: &str| count(&c.file("Plan.md"), l);
            let now = (
                of(&room.a, "à"),
                of(&room.a, "ß"),
                of(&room.b, "à"),
                of(&room.b, "ß"),
            );
            if now != last {
                println!(
                    "{:.1?} A has {} own {} B's; B has {} A's {} own",
                    t0.elapsed(),
                    now.0,
                    now.1,
                    now.2,
                    now.3
                );
                last = now;
            }
            for (who, link) in [("A", &room.link_a), ("B", &room.link_b)] {
                for (at, line) in link.take_requests() {
                    println!(
                        "   {who} {:.2?} {}",
                        at.into_std().saturating_duration_since(t0),
                        &line[..line.len().min(90)]
                    );
                }
            }
        }
    }
    let back = room.within("every letter arrives", SOON, |one, two| {
        [one, two].iter().all(|c| {
            let text = c.file("Plan.md");
            count(&text, "à") == a && count(&text, "ß") == b
        })
    });
    println!("after {time:?} apart, {a} and {b} letters met in {back:?}");
    room.same(SOON);
}

#[test]
fn a_drop_of_five_seconds_loses_nothing() {
    drops_for(Duration::from_secs(5));
}

#[test]
#[ignore = "takes ten minutes"]
fn a_drop_of_ten_minutes_loses_nothing() {
    drops_for(Duration::from_secs(
        std::env::var("SECONDS").map_or(600, |s| s.parse().unwrap()),
    ));
}

/// Ben, removed while he writes, keeps every word and learns that his
/// access ended.
#[test]
fn someone_removed_while_typing_keeps_their_words() {
    use app_core::folder_sync::FolderSyncBackend;
    let room = keeps_typing_through(app_core::members::MembersAction::Remove);
    assert!(
        FolderSyncBackend::screen(&*room.b.account).ended.is_some(),
        "Ben isn't told"
    );
}

/// The app starts without a connection, as on a train: what you type in a
/// shared note reaches its file, and the others once you're back.
#[test]
fn words_typed_after_starting_offline_stay() {
    let room = Room::live(Who::TwoPeople, usual());
    room.link_b.cut();
    let mut room = room.restart_b();
    room.rest(Duration::from_secs(3));
    room.b.open("Plan");
    for letter in "on the train ".chars() {
        room.type_b(&letter.to_string());
        room.rest(Duration::from_millis(80));
    }
    wait_for(&mut room, "the words reach the file", SOON / 3, |_, b| {
        b.file("Plan.md").contains("on the train ")
    });
    room.type_a("at home ");
    room.link_b.restore();
    wait_for(&mut room, "both hold both", SOON, |a, b| {
        let text = a.file("Plan.md");
        text == b.file("Plan.md") && text.contains("on the train ") && text.contains("at home ")
    });
}

/// A large attachment on a slow upload, with the connection lost twice on
/// the way, arrives whole.
#[test]
fn a_large_attachment_survives_a_connection_that_drops() {
    let quality = Quality {
        upload: 400_000,
        ..usual()
    };
    let mut room = Room::new(Who::TwoPeople, quality);
    let mut seed = 7u64;
    let bytes: Vec<u8> = std::iter::repeat_with(|| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as u8
    })
    .take(6_000_000)
    .collect();
    std::fs::write(room.a.folder.join("Plan of the garden.png"), &bytes).unwrap();
    let started = std::time::Instant::now();
    for _ in 0..2 {
        room.rest(Duration::from_secs(8));
        room.link_a.cut();
        room.rest(Duration::from_secs(5));
        room.link_a.restore();
    }
    room.link_a.take_traffic();
    // Typing goes on while the file is on its way.
    room.type_a("typed during the upload ");
    let typed = std::time::Instant::now();
    wait_for(
        &mut room,
        "the words arrive",
        Duration::from_secs(120),
        |_, b| b.file("Plan.md").contains("typed during the upload "),
    );
    println!(
        "words typed during an upload arrive after {:?}",
        typed.elapsed()
    );
    wait_for(
        &mut room,
        "the attachment",
        Duration::from_secs(240),
        |_, b| files(b).get("Plan of the garden.png") == Some(&bytes),
    );
    println!(
        "6 MB at 400 kB/s with two drops: {:?}, {} bytes sent after the last",
        started.elapsed(),
        room.link_a.take_traffic().0
    );
}

/// Typing on either side goes on while one computer downloads a large
/// file somebody shared.
#[test]
fn typing_goes_on_while_an_attachment_downloads() {
    let quality = Quality {
        download: 400_000,
        ..usual()
    };
    let mut room = Room::live(Who::TwoPeople, quality);
    let mut seed = 7u64;
    let bytes: Vec<u8> = std::iter::repeat_with(|| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as u8
    })
    .take(12_000_000)
    .collect();
    std::fs::write(room.a.folder.join("Garden.png"), &bytes).unwrap();
    room.link_b.take_traffic();
    let started = std::time::Instant::now();
    while room.link_b.take_traffic().1 < 60_000 {
        assert!(started.elapsed() < SOON, "the download never starts");
        room.rest(Duration::from_millis(500));
    }
    room.type_b("from the reader ");
    let mine = room.within("B's words arrive", Duration::from_secs(90), |a, _| {
        a.file("Plan.md").contains("from the reader ")
    });
    room.type_a("from the sender ");
    let theirs = room.within("A's words arrive", Duration::from_secs(90), |_, b| {
        b.file("Plan.md").contains("from the sender ")
    });
    let whole = files(&room.b).get("Garden.png") == Some(&bytes);
    println!("while a file downloads: own words {mine:?}, others' {theirs:?}, whole {whole}");
    wait_for(
        &mut room,
        "the attachment",
        Duration::from_secs(120),
        |_, b| files(b).get("Garden.png") == Some(&bytes),
    );
    assert!(mine < Duration::from_secs(10), "{mine:?}");
    assert!(theirs < Duration::from_secs(10), "{theirs:?}");
}

/// Many notes at once reach a computer that quits and starts again on the
/// way, each once and whole.
#[test]
fn many_notes_survive_a_restart_on_the_way() {
    let notes: usize = std::env::var("NOTES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(300);
    let mut room = Room::new(Who::TwoPeople, Quality::round_trip(30));
    for number in 0..notes {
        let folder = room.a.folder.join(format!("Folder {}", number % 20));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(format!("Note {number}.md")),
            format!("# Note {number}\n\nThe text of note {number}.\n"),
        )
        .unwrap();
    }
    let started = std::time::Instant::now();
    wait_for(
        &mut room,
        "some notes arrive",
        Duration::from_secs(600),
        |_, b| files(b).len() > notes / 4,
    );
    println!("a quarter arrived after {:?}", started.elapsed());
    let mut room = room.restart_b();
    wait_for(
        &mut room,
        "every note arrives",
        Duration::from_secs(900),
        |a, b| files(b).len() > notes && files(a) == files(b),
    );
    println!("{notes} notes arrived after {:?}", started.elapsed());
    room.rest(Duration::from_secs(5));
    assert_eq!(files(&room.a), files(&room.b));
    assert_eq!(files(&room.a).len(), notes + 1);
}

/// Both people make a note of the same name, one of them offline: nobody's
/// words go.
#[test]
fn one_name_made_on_both_sides_keeps_both_notes() {
    let mut room = Room::new(Who::TwoPeople, usual());
    room.link_a.cut();
    room.link_b.cut();
    room.rest(Duration::from_secs(1));
    std::fs::write(room.a.folder.join("Ideas.md"), "Ana's ideas\n").unwrap();
    std::fs::write(room.b.folder.join("Ideas.md"), "Ben's ideas\n").unwrap();
    room.rest(Duration::from_secs(4));
    room.link_a.restore();
    room.link_b.restore();
    wait_for(&mut room, "both notes on both sides", SOON, |a, b| {
        let mine = files(a);
        let has = |words: &str| {
            mine.iter()
                .any(|(name, bytes)| !name.starts_with('.') && bytes == words.as_bytes())
        };
        mine == files(b) && has("Ana's ideas\n") && has("Ben's ideas\n")
    });
    println!("{:?}", files(&room.a).keys().collect::<Vec<_>>());
}

/// Boards and events changed on both sides: a board's column on one, an
/// event moved on the other, and the same two files the other way round.
#[test]
fn boards_and_events_changed_on_both_sides_meet() {
    let mut room = Room::new(Who::OnePerson, usual());
    let event = |start: &str| {
        format!(
            "---\nid: event_01jd8x3k9q2m7v4c6b1n0p5r8k\ntype: event\ntitle: Dentist\nstart: {start}\n---\n"
        )
    };
    std::fs::write(room.a.folder.join("Water.md"), task("status: todo")).unwrap();
    std::fs::write(
        room.a.folder.join("Dentist.md"),
        event("2027-01-05T09:00:00"),
    )
    .unwrap();
    wait_for(&mut room, "both arrive", SOON, |a, b| {
        files(b).contains_key("Dentist.md") && files(a) == files(b)
    });
    for turn in 0..4 {
        let (task_side, event_side) = if turn % 2 == 0 {
            (&room.a, &room.b)
        } else {
            (&room.b, &room.a)
        };
        let status = ["doing", "done", "todo", "doing"][turn];
        let status = task(&format!("status: {status}"));
        let moved = event(&format!("2027-01-0{}T10:00:00", turn + 5));
        std::fs::write(task_side.folder.join("Water.md"), &status).unwrap();
        std::fs::write(event_side.folder.join("Dentist.md"), &moved).unwrap();
        wait_for(&mut room, "both meet", SOON, |a, b| {
            let mine = files(a);
            mine == files(b)
                && mine["Water.md"] == status.as_bytes()
                && mine["Dentist.md"] == moved.as_bytes()
        });
    }
    assert_eq!((conflicts(&room.a), conflicts(&room.b)), (0, 0));
}
