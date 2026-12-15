//! The words Orbs show that Noura, not the AI plugin, decides: how a run
//! stands, what it does now, where it runs, why an Orb waits for review
//! and what changed in what it may do. Every client takes them from here,
//! so a phone and the desktop say the same thing. They follow the Strings
//! table of the Orbs interface design.

mod triggers;

use jiff::{Timestamp, tz::TimeZone};
use serde_json::Value;
use workspace_format::orb::{ApprovalMode, Capabilities, EVERYTHING, RunStatus};

use crate::{Platform, grants::PauseReason};

pub use triggers::words as trigger_words;

/// The ID of the place that is this device.
pub const THIS_DEVICE: &str = "this-device";

/// This device's name as a place a run runs: `This Mac`, `This PC` or
/// `This computer`.
pub fn this_device(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs => "This Mac",
        Platform::Windows => "This PC",
        Platform::Linux => "This computer",
        Platform::Ios | Platform::Android => "This device",
    }
}

/// `This Mac`, `This PC` or `This computer` in the middle of a sentence:
/// `this Mac`.
fn this_device_in_a_sentence(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs => "this Mac",
        Platform::Windows => "this PC",
        Platform::Linux => "this computer",
        Platform::Ios | Platform::Android => "this device",
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A day as a sentence names it: `3 December`, with its year when it
/// isn't the year of `now`, in `zone`.
fn day(at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let date = at.to_zoned(zone.clone()).date();
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or(0)];
    if date.year() == now.to_zoned(zone.clone()).date().year() {
        format!("{} {month}", date.day())
    } else {
        format!("{} {month} {}", date.day(), date.year())
    }
}

/// Why an Orb waits for review, in one sentence, as its review sheet and
/// Waiting for you say it on `platform`, with days in `zone`.
pub fn pause_reason(
    reason: &PauseReason,
    platform: Platform,
    now: Timestamp,
    zone: &TimeZone,
) -> String {
    match reason {
        PauseReason::ChangedBy(name) => format!("{name} changed what it can do."),
        PauseReason::ChangedByItself => "It changed what it can do.".to_owned(),
        PauseReason::ChangedBySomeone => "Someone changed what it can do.".to_owned(),
        PauseReason::Ended(until) => {
            format!("Your approval ended on {}.", day(*until, now, zone))
        }
        PauseReason::NotHere => format!(
            "It isn't set to run on {}.",
            this_device_in_a_sentence(platform)
        ),
        PauseReason::NotApproved => "Not approved yet.".to_owned(),
        PauseReason::Other(pause) => pause.reason().to_owned(),
    }
}

/// A folder or an object a capability names, as a line names it: its
/// last part without `.md` or a trailing slash, as `Finance` for
/// `Work/Finance/`.
fn place_name(target: &str) -> &str {
    let target = target.trim_end_matches('/');
    let last = target.rsplit('/').next().unwrap_or(target);
    last.strip_suffix(".md").unwrap_or(last)
}

/// What `capabilities` allow, one line each, in the order ADR 0009 lists
/// the fields, as the review sheet words them. `provider` names each
/// provider, and `plugin_name` each plugin.
pub fn capability_lines(
    capabilities: &Capabilities,
    provider: &dyn Fn(&str) -> String,
    plugin_name: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut lines = Vec::new();
    for tool in &capabilities.tools {
        if let Some((plugin, name)) = tool.split_once("__") {
            let plugin = plugin_name(plugin);
            lines.push(if name == "*" {
                format!("Use {plugin}")
            } else {
                format!("Use {plugin}: {name}")
            });
        }
    }
    if capabilities.reads.is_empty() {
        lines.push("Read the whole workspace".to_owned());
    }
    for read in &capabilities.reads {
        lines.push(format!("Read {}", place_name(read)));
    }
    for write in &capabilities.writes {
        lines.push(if write == EVERYTHING {
            "Change files in the whole workspace".to_owned()
        } else {
            format!("Change files in {}", place_name(write))
        });
    }
    for trigger in &capabilities.triggers {
        let words = trigger_words(trigger);
        lines.push(if trigger.trim_start().starts_with("schedule ") {
            format!("Run on a schedule: {words}")
        } else {
            // `When a meeting ends` reads `Run when a meeting ends`.
            let mut letters = words.chars();
            let words: String = letters
                .next()
                .map(|first| first.to_lowercase().chain(letters).collect())
                .unwrap_or_default();
            format!("Run {words}")
        });
    }
    for host in &capabilities.network {
        lines.push(format!("Reach {host}"));
    }
    for connector in &capabilities.connectors {
        lines.push(format!("Use {connector}"));
    }
    if capabilities.code {
        lines.push("Run code".to_owned());
    }
    if capabilities.browser {
        lines.push("Use a browser".to_owned());
    }
    if capabilities.full_access {
        lines.push("Full access".to_owned());
    }
    if capabilities.approval == ApprovalMode::Auto {
        lines.push("Stop asking before changes".to_owned());
    }
    if let Some(id) = &capabilities.provider {
        lines.push(format!("Use {}", provider(id)));
    }
    lines
}

/// How a run stands or ended, in a word or two. `quiet` says it found
/// nothing to report.
pub fn run_status(status: RunStatus, quiet: bool) -> &'static str {
    match status {
        RunStatus::Running => "Running",
        RunStatus::Waiting => "Waiting for you",
        RunStatus::Succeeded if quiet => "Nothing new",
        RunStatus::Succeeded => "Done",
        RunStatus::Interrupted | RunStatus::Cancelled => "Stopped",
        RunStatus::Failed => "Failed",
    }
}

/// What a run does while a call to `tool` with `arguments`, JSON text,
/// runs: `Searching the web`, `Reading twilio.com/pricing`. None for a
/// call that shows no step, as `noura__plan`'s, whose plan shows itself.
pub fn doing(tool: &str, arguments: &str) -> Option<String> {
    // Following a command keeps the step its command showed.
    if matches!(tool, "noura__plan" | "noura__run_poll") {
        return None;
    }
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    Some(match tool {
        "noura__web_search" | "web_search" => "Searching the web".to_owned(),
        "noura__web_fetch" | "web_fetch" => match field("url") {
            Some(url) => format!("Reading {}", page(&url)),
            None => "Reading a page".to_owned(),
        },
        "noura__read" => match field("path") {
            Some(path) => format!("Reading {path}"),
            None => "Reading a note".to_owned(),
        },
        "noura__write" => match field("path") {
            Some(path) => format!("Writing {path}"),
            None => "Writing a file".to_owned(),
        },
        "noura__edit" => match field("path") {
            Some(path) => format!("Editing {path}"),
            None => "Editing a file".to_owned(),
        },
        "noura__search_notes" => "Searching notes".to_owned(),
        "noura__list_notes" => "Listing notes".to_owned(),
        "noura__remember" => "Remembering".to_owned(),
        "noura__ask" => "Waiting for you".to_owned(),
        "noura__run" => match field("command") {
            Some(command) => format!("Running {command}"),
            None => "Running a command".to_owned(),
        },
        _ => format!("Using {}", plugin_tool(tool)),
    })
}

/// What a run did once a call to `tool` with `arguments` ended:
/// `Searched the web for "query"`, `Opened twilio.com/pricing`. None for a
/// call that shows no step.
pub fn done(tool: &str, arguments: &str) -> Option<String> {
    if matches!(tool, "noura__plan" | "noura__run_poll") {
        return None;
    }
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    Some(match tool {
        "noura__web_search" | "web_search" => match field("query") {
            Some(query) => format!("Searched the web for \u{201c}{query}\u{201d}"),
            None => "Searched the web".to_owned(),
        },
        "noura__web_fetch" | "web_fetch" => match field("url") {
            Some(url) => format!("Opened {}", page(&url)),
            None => "Opened a page".to_owned(),
        },
        "noura__read" => match field("path") {
            Some(path) => format!("Read {path}"),
            None => "Read a note".to_owned(),
        },
        "noura__write" => match field("path") {
            Some(path) => format!("Wrote {path}"),
            None => "Wrote a file".to_owned(),
        },
        "noura__edit" => match field("path") {
            Some(path) => format!("Edited {path}"),
            None => "Edited a file".to_owned(),
        },
        "noura__search_notes" => "Searched notes".to_owned(),
        "noura__list_notes" => "Listed notes".to_owned(),
        "noura__remember" => "Remembered".to_owned(),
        "noura__ask" => "Asked you".to_owned(),
        "noura__run" => match field("command") {
            Some(command) => format!("Ran {command}"),
            None => "Ran a command".to_owned(),
        },
        _ => format!("Used {}", plugin_tool(tool)),
    })
}

/// What a run does while a call to the browser tool `tool` with
/// `arguments` runs, naming the element by `element`, its name as the
/// snapshot showed it: `Clicking "Subscribe"`, `Typing in "Email"`. Never
/// the text typed. None for a tool that isn't the browser's.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn browser_doing(tool: &str, arguments: &str, element: Option<&str>) -> Option<String> {
    browser_words(tool, arguments, element, false)
}

/// What a run did once a call to the browser tool `tool` ended:
/// `Clicked "Subscribe"`, `Typed in "Email"`, `Opened twilio.com/pricing`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn browser_done(tool: &str, arguments: &str, element: Option<&str>) -> Option<String> {
    browser_words(tool, arguments, element, true)
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn browser_words(tool: &str, arguments: &str, element: Option<&str>, done: bool) -> Option<String> {
    let tool = tool.strip_prefix("noura__browser_")?;
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    let field = |name: &str| arguments[name].as_str().map(one_line);
    let quoted = |text: &str| format!("\u{201c}{}\u{201d}", one_line(text));
    let named = element.map(quoted);
    let (doing, did) = match tool {
        "open" => {
            let url = field("url").map_or_else(|| "a page".to_owned(), |url| page(&url));
            return Some(if done {
                format!("Opened {url}")
            } else {
                format!("Reading {url}")
            });
        }
        "snapshot" => ("Reading the page".to_owned(), "Read the page".to_owned()),
        "click" => {
            let what = named.unwrap_or_else(|| "on the page".to_owned());
            (format!("Clicking {what}"), format!("Clicked {what}"))
        }
        "type" => {
            let what = named.unwrap_or_else(|| "a field".to_owned());
            (format!("Typing in {what}"), format!("Typed in {what}"))
        }
        "select" => {
            let what =
                field("value").map_or_else(|| "an option".to_owned(), |value| quoted(&value));
            (format!("Picking {what}"), format!("Picked {what}"))
        }
        "press" => {
            let key = field("key").unwrap_or_else(|| "a key".to_owned());
            (format!("Pressing {key}"), format!("Pressed {key}"))
        }
        "scroll" => ("Scrolling".to_owned(), "Scrolled".to_owned()),
        "back" => ("Going back".to_owned(), "Went back".to_owned()),
        "tabs" => ("Looking at tabs".to_owned(), "Looked at tabs".to_owned()),
        "screenshot" => (
            "Taking a screenshot".to_owned(),
            "Took a screenshot".to_owned(),
        ),
        "upload" => {
            let file = field("path")
                .and_then(|path| {
                    std::path::Path::new(&path)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "a file".to_owned());
            (format!("Uploading {file}"), format!("Uploaded {file}"))
        }
        _ => return None,
    };
    Some(if done { did } else { doing })
}

/// The longest a step's words run, in characters, so a long address or
/// query can't fill a row.
const STEP_CHARS: usize = 80;

/// `text` on one line, cut to fit a step.
fn one_line(text: &str) -> String {
    let line: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    if line.chars().count() <= STEP_CHARS {
        return line;
    }
    let mut cut: String = line.chars().take(STEP_CHARS - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// How Home says a run ended once Undo run took it back.
pub const UNDONE: &str = "Undone";

/// `text` on one line, whole when `fits` takes it, or else cut after the
/// last whole word that leaves room for the ellipsis that ends it. A
/// first word too long to fit is cut inside. Every place a run's or a
/// chat's title is cut uses this, so they all cut alike.
pub fn shorten(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let line: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    if fits(&line) {
        return line;
    }
    let ended = |start: &str| {
        let mut cut = start
            .trim_end_matches([',', ';', ':', '.', '-', '\u{2013}', '\u{2014}', ' '])
            .to_owned();
        cut.push('\u{2026}');
        cut
    };
    let words: Vec<&str> = line.split(' ').collect();
    let mut best = None;
    for count in 1..words.len() {
        let cut = ended(&words[..count].join(" "));
        if fits(&cut) {
            best = Some(cut);
        } else {
            break;
        }
    }
    if let Some(best) = best {
        return best;
    }
    let chars: Vec<char> = line.chars().collect();
    let mut kept = chars.len();
    while kept > 0 {
        kept -= 1;
        let cut = ended(&chars[..kept].iter().collect::<String>());
        if fits(&cut) {
            return cut;
        }
    }
    "\u{2026}".to_owned()
}

/// `text` cut by [`shorten`] to at most `chars` characters.
pub fn short_title(text: &str, chars: usize) -> String {
    shorten(text, |cut| cut.chars().count() <= chars)
}

/// A page's address without its scheme, `www.`, query or trailing slash:
/// `twilio.com/pricing`.
fn page(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .trim_start_matches("www.");
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    rest.trim_end_matches('/').to_owned()
}

/// A plugin tool's name as `Plugin: tool`, such as `Tasks: create` for
/// `tasks__create`, or the name itself when it names no plugin.
fn plugin_tool(name: &str) -> String {
    match name.split_once("__") {
        Some((plugin, tool)) if !plugin.is_empty() && !tool.is_empty() => {
            let mut letters = plugin.chars();
            let plugin: String = letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or_default();
            format!("{plugin}: {tool}")
        }
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cut_between_words_with_an_ellipsis() {
        let title = "Plan the vegetable garden for spring, with beds for tomatoes and beans";
        let short = short_title(title, 40);
        assert_eq!(short, "Plan the vegetable garden for spring\u{2026}");
        assert!(short.chars().count() <= 40);
        assert_eq!(short_title("Plan the garden", 40), "Plan the garden");
        // A first word too long is cut inside it.
        assert_eq!(short_title(&"a".repeat(10), 5), "aaaa\u{2026}");
        // Line breaks and tabs read as spaces.
        assert_eq!(short_title("Plan\nthe\tgarden", 40), "Plan the garden");
    }

    fn doing_(tool: &str, arguments: &str) -> String {
        doing(tool, arguments).unwrap()
    }

    fn done_(tool: &str, arguments: &str) -> String {
        done(tool, arguments).unwrap()
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    #[test]
    fn browser_steps_name_the_element_and_never_the_text() {
        let typed = r#"{"ref":"e3","text":"hunter2"}"#;
        assert_eq!(
            browser_doing("noura__browser_type", typed, Some("Password")).unwrap(),
            "Typing in \u{201c}Password\u{201d}"
        );
        let done = browser_done("noura__browser_type", typed, Some("Password")).unwrap();
        assert_eq!(done, "Typed in \u{201c}Password\u{201d}");
        assert!(!done.contains("hunter2"));
        assert_eq!(
            browser_done("noura__browser_click", r#"{"ref":"e2"}"#, Some("Subscribe")).unwrap(),
            "Clicked \u{201c}Subscribe\u{201d}"
        );
        assert_eq!(
            browser_done(
                "noura__browser_open",
                r#"{"url":"https://www.twilio.com/pricing"}"#,
                None
            )
            .unwrap(),
            "Opened twilio.com/pricing"
        );
        assert_eq!(browser_doing("noura__read", "{}", None), None);
    }

    #[test]
    fn steps_read_from_the_tool_and_its_arguments() {
        let fetch = r#"{"url":"https://www.twilio.com/pricing/?ref=x"}"#;
        assert_eq!(
            doing_("noura__web_fetch", fetch),
            "Reading twilio.com/pricing"
        );
        assert_eq!(
            done_("noura__web_fetch", fetch),
            "Opened twilio.com/pricing"
        );
        let search = r#"{"query":"Italian\nnumbers"}"#;
        assert_eq!(doing_("noura__web_search", search), "Searching the web");
        assert_eq!(
            done_("noura__web_search", search),
            "Searched the web for \u{201c}Italian numbers\u{201d}"
        );
        let read = r#"{"path":"Clients/Acme.md"}"#;
        assert_eq!(doing_("noura__read", read), "Reading Clients/Acme.md");
        assert_eq!(done_("noura__read", read), "Read Clients/Acme.md");
        let edit = r#"{"path":"Clients/Acme.md","edits":[]}"#;
        assert_eq!(doing_("noura__edit", edit), "Editing Clients/Acme.md");
        assert_eq!(done_("noura__edit", edit), "Edited Clients/Acme.md");
        assert_eq!(doing("noura__plan", "{}"), None);
        assert_eq!(doing_("tasks__create", "{}"), "Using Tasks: create");
        assert_eq!(done_("tasks__create", "not json"), "Used Tasks: create");
    }

    #[test]
    fn a_long_step_is_cut_to_one_short_line() {
        let long = format!(r#"{{"path":"{}"}}"#, "a/".repeat(100));
        let words = doing_("noura__read", &long);
        assert_eq!(words.chars().count(), "Reading ".len() + STEP_CHARS);
        assert!(words.ends_with('\u{2026}'));
    }

    #[test]
    fn this_device_has_its_platforms_name() {
        assert_eq!(this_device(Platform::MacOs), "This Mac");
        assert_eq!(this_device(Platform::Windows), "This PC");
        assert_eq!(this_device(Platform::Linux), "This computer");
    }
}
