//! Who waits for the answer of a call that a command makes through its
//! bridge. Such a call can ask you first, and you can take hours. It starts
//! only while the program that made it still waits: once the command ended,
//! or the program let go of its connection, nothing starts the call. What
//! the command left behind, its result tells the model: the calls that
//! never ran, and those that ran but whose answer nobody received.

use std::collections::{BTreeMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use parking_lot::Mutex;
use plugin_host::AiToolCall;
use serde_json::{Value, json};

use super::Target;

/// The most characters of a call's name that a result shows.
const NAME_SHOWN: usize = 100;

/// The most characters of a call's arguments that a result shows.
const ARGUMENTS_SHOWN: usize = 200;

/// The most calls that one list of a result names.
const CALLS_SHOWN: usize = 20;

/// The most calls in one list whose words Noura keeps. It counts the others.
const CALLS_KEPT: usize = 100;

/// The calls that one command makes.
#[derive(Default)]
pub(crate) struct CommandCalls {
    /// The command's own call and what it runs, which the approvals of the
    /// calls it makes show. The run forgets both once the model answers
    /// again, while the command goes on.
    command: Option<(AiToolCall, Target)>,
    /// The Orb's secrets that the command gets, by variable. A result goes
    /// into the chat's file, which can sync, so none of it holds them.
    secrets: Vec<(String, String)>,
    calls: Mutex<Calls>,
}

/// Calls by their number, with the words of the first [`CALLS_KEPT`].
type Listed = BTreeMap<u64, Option<Named>>;

#[derive(Default)]
struct Calls {
    /// The command ended, so none of its calls starts anymore.
    ended: bool,
    next: u64,
    /// The calls that haven't started.
    unstarted: Listed,
    /// The calls that started and whose answer hasn't reached the program.
    unanswered: Listed,
    /// Every call that started, by [`Named::same`].
    ran: HashSet<u64>,
}

/// A call, as a result names it.
#[derive(Clone)]
struct Named {
    /// Its server and tool, shortened and without secrets.
    name: String,
    /// Its arguments, shortened and without secrets.
    arguments: String,
    /// The same number for each call to one tool with the same arguments.
    same: u64,
}

impl Named {
    fn new(name: &str, arguments: &Value, secrets: &[(String, String)]) -> Self {
        let mut hasher = DefaultHasher::new();
        (name, arguments.to_string()).hash(&mut hasher);
        let arguments = without_secrets_in(arguments, secrets).to_string();
        Self {
            name: cut(&without_secrets(name, secrets), NAME_SHOWN),
            arguments: cut(&arguments, ARGUMENTS_SHOWN),
            same: hasher.finish(),
        }
    }
}

/// The first `most` characters of `text`.
fn cut(text: &str, most: usize) -> String {
    let mut shown: String = text.chars().take(most).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    shown
}

/// How many times JSON that holds a secret can be a string in other JSON
/// and still hide it.
const JSON_LAYERS: usize = 3;

/// The first character of `text`, which stands inside a string of `layers`
/// layers of JSON, and the rest. Each writer escapes as it likes: `é` can
/// also be `\u00e9` or `\u00E9`, and `/` can be `\/`.
fn first_letter(text: &str, layers: usize) -> Option<(char, &str)> {
    let Some(outer) = layers.checked_sub(1) else {
        let letter = text.chars().next()?;
        return Some((letter, &text[letter.len_utf8()..]));
    };
    let (letter, rest) = first_letter(text, outer)?;
    if letter != '\\' {
        return Some((letter, rest));
    }
    let (escape, rest) = first_letter(rest, outer)?;
    let letter = match escape {
        '"' | '\\' | '/' => escape,
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => {
            let (first, rest) = code_unit(rest, outer)?;
            if let Some(letter) = char::from_u32(first) {
                return Some((letter, rest));
            }
            // A character beyond 16 bits takes two escapes.
            let rest = ['\\', 'u'].into_iter().try_fold(rest, |rest, wanted| {
                let (letter, rest) = first_letter(rest, outer)?;
                (letter == wanted).then_some(rest)
            })?;
            let (second, rest) = code_unit(rest, outer)?;
            let units = [first, second].map(|unit| unit as u16);
            let letter = char::decode_utf16(units).next()?.ok()?;
            return Some((letter, rest));
        }
        _ => return None,
    };
    Some((letter, rest))
}

/// The four hexadecimal digits at the start of `text`, and the rest.
fn code_unit(text: &str, layers: usize) -> Option<(u32, &str)> {
    (0..4).try_fold((0, text), |(unit, text), _| {
        let (digit, rest) = first_letter(text, layers)?;
        Some((unit * 16 + digit.to_digit(16)?, rest))
    })
}

/// How many times over the search for one secret reads a text. A secret
/// that is mostly one repeated character almost starts anywhere in a text
/// full of it.
const READS: usize = 64;

/// How many bytes at the start of `text` say `secret`, as it is or inside
/// JSON. What it reads goes off `left`.
fn says(text: &str, secret: &str, left: &mut usize) -> Option<usize> {
    let mut longest = None;
    for layers in 0..=JSON_LAYERS {
        let mut rest = text;
        let whole = secret
            .chars()
            .all(|wanted| match first_letter(rest, layers) {
                Some((letter, after)) if letter == wanted => {
                    rest = after;
                    true
                }
                _ => false,
            });
        let read = text.len() - rest.len();
        *left = left.saturating_sub(read);
        if whole {
            longest = longest.max(Some(read));
        }
    }
    longest
}

/// `text` with the name of its variable, as in `$KEY`, for each of the
/// `secrets`. A text that takes too long to search shows as `…`.
fn without_secrets(text: &str, secrets: &[(String, String)]) -> String {
    let mut secrets: Vec<(&str, &str)> = secrets
        .iter()
        // A shell drops the line break at the end of a value.
        .map(|(name, value)| (name.as_str(), value.trim()))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    // One secret can hold another.
    secrets.sort_by_key(|(_, value)| std::cmp::Reverse(value.len()));
    secrets
        .into_iter()
        .fold(text.to_owned(), |text, (name, value)| {
            let (mut shown, mut rest) = (String::with_capacity(text.len()), text.as_str());
            let mut left = text.len().saturating_mul(READS);
            while let Some(letter) = rest.chars().next() {
                let said = says(rest, value, &mut left);
                if left == 0 {
                    return "…".to_owned();
                }
                let length = if let Some(length) = said {
                    shown.push('$');
                    shown.push_str(name);
                    length
                } else {
                    shown.push(letter);
                    letter.len_utf8()
                };
                rest = &rest[length..];
            }
            shown
        })
}

/// `value` without the `secrets`, before JSON escapes any of their
/// characters.
fn without_secrets_in(value: &Value, secrets: &[(String, String)]) -> Value {
    match value {
        Value::String(text) => Value::String(without_secrets(text, secrets)),
        Value::Number(number) => {
            let number = number.to_string();
            let hidden = without_secrets(&number, secrets);
            if hidden == number {
                value.clone()
            } else {
                Value::String(hidden)
            }
        }
        Value::Array(items) => items
            .iter()
            .map(|item| without_secrets_in(item, secrets))
            .collect(),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, field)| {
                (
                    without_secrets(name, secrets),
                    without_secrets_in(field, secrets),
                )
            })
            .collect(),
        Value::Null | Value::Bool(_) => value.clone(),
    }
}

/// List the call `id`, with its words while there's room for them.
fn list(calls: &mut Listed, id: u64, named: &Named) {
    let words = (calls.len() < CALLS_KEPT).then(|| named.clone());
    calls.insert(id, words);
}

/// The calls that a command left behind as it ended.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct LeftBehind {
    /// The calls that never ran, as their caller went first.
    pub(crate) never_ran: Vec<Value>,
    /// The calls that started, and whose answer nobody received.
    pub(crate) unanswered: Vec<Value>,
}

impl CommandCalls {
    /// The calls of the command that `call` runs in `target` and that gets
    /// the `secrets`, each with its variable.
    pub(super) fn of(
        call: AiToolCall,
        target: Option<Target>,
        secrets: Vec<(String, String)>,
    ) -> Self {
        Self {
            command: target.map(|target| (call, target)),
            secrets,
            calls: Mutex::default(),
        }
    }

    /// The caller of `name` with `arguments`, whose connection sets `gone`
    /// as it closes.
    pub(crate) fn caller(
        self: &Arc<Self>,
        name: &str,
        arguments: &Value,
        gone: Arc<AtomicBool>,
    ) -> Arc<Caller> {
        let named = Named::new(name, arguments, &self.secrets);
        let mut calls = self.calls.lock();
        let id = calls.next;
        calls.next += 1;
        list(&mut calls.unstarted, id, &named);
        Arc::new(Caller {
            calls: self.clone(),
            id,
            named,
            gone,
            allowed: AtomicBool::new(false),
            started: AtomicBool::new(false),
        })
    }

    /// Note that the command ended, and give the calls it left behind.
    /// None of its calls can start after this.
    pub(crate) fn end(&self) -> LeftBehind {
        let mut calls = self.calls.lock();
        calls.ended = true;
        let ran = std::mem::take(&mut calls.ran);
        let shown = |left: Listed, never_ran: bool| {
            let all = left.len();
            let mut shown: Vec<Value> = left
                .into_values()
                .flatten()
                .take(CALLS_SHOWN)
                .map(|named| {
                    let mut call = json!({ "call": named.name, "arguments": named.arguments });
                    if never_ran && ran.contains(&named.same) {
                        call["same_call_ran"] = json!(true);
                    }
                    call
                })
                .collect();
            let more = all - shown.len();
            if more > 0 {
                shown.push(json!({ "more": more }));
            }
            shown
        };
        LeftBehind {
            never_ran: shown(std::mem::take(&mut calls.unstarted), true),
            unanswered: shown(std::mem::take(&mut calls.unanswered), false),
        }
    }
}

/// The program that waits for one call's answer.
pub(crate) struct Caller {
    calls: Arc<CommandCalls>,
    id: u64,
    named: Named,
    gone: Arc<AtomicBool>,
    /// You allowed the call.
    allowed: AtomicBool,
    started: AtomicBool,
}

impl Caller {
    /// Whether the program still waits.
    pub(crate) fn waits(&self) -> bool {
        !self.gone.load(Ordering::SeqCst) && !self.calls.calls.lock().ended
    }

    /// Whether the call may start, asked right before it does. The command
    /// can't end between the look and the start: [`CommandCalls::end`] then
    /// counts the call as started.
    pub(crate) fn start(&self) -> bool {
        let mut calls = self.calls.calls.lock();
        if calls.ended || self.gone.load(Ordering::SeqCst) {
            return false;
        }
        calls.unstarted.remove(&self.id);
        list(&mut calls.unanswered, self.id, &self.named);
        calls.ran.insert(self.named.same);
        self.started.store(true, Ordering::SeqCst);
        true
    }

    /// Note that the program gets its answer now, whether the call ran or
    /// not. A program that is gone gets none, so its call stays among those
    /// the command left behind.
    pub(crate) fn answered(&self) {
        let mut calls = self.calls.calls.lock();
        if !self.gone.load(Ordering::SeqCst) {
            calls.unstarted.remove(&self.id);
            calls.unanswered.remove(&self.id);
        }
    }

    /// Note that the answer didn't reach the program after all.
    pub(crate) fn unheard(&self) {
        if self.started.load(Ordering::SeqCst) {
            let mut calls = self.calls.calls.lock();
            list(&mut calls.unanswered, self.id, &self.named);
        }
    }

    /// Note that you allowed the call.
    pub(crate) fn allow(&self) {
        self.allowed.store(true, Ordering::SeqCst);
    }

    /// Whether you allowed the call and it didn't start.
    pub(crate) fn allowed_in_vain(&self) -> bool {
        self.allowed.load(Ordering::SeqCst) && !self.started.load(Ordering::SeqCst)
    }

    /// The command that makes the call, and what it runs.
    pub(super) fn command(&self) -> Option<&(AiToolCall, Target)> {
        self.calls.command.as_ref()
    }

    /// Whether a command with `calls` makes the call.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn is_of(&self, calls: &Arc<CommandCalls>) -> bool {
        Arc::ptr_eq(&self.calls, calls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caller(calls: &Arc<CommandCalls>, name: &str) -> (Arc<Caller>, Arc<AtomicBool>) {
        let gone = Arc::new(AtomicBool::new(false));
        (calls.caller(name, &json!({ "n": 1 }), gone.clone()), gone)
    }

    fn named(name: &str) -> Value {
        json!({ "call": name, "arguments": "{\"n\":1}" })
    }

    #[test]
    fn nothing_starts_once_its_caller_went() {
        let calls = Arc::new(CommandCalls::default());
        let (left, gone) = caller(&calls, "left");
        let (stays, _stays) = caller(&calls, "stays");
        left.allow();
        gone.store(true, Ordering::SeqCst);
        assert!(!left.waits() && !left.start());
        assert!(left.allowed_in_vain());
        assert!(stays.waits() && stays.start());
        assert!(!stays.allowed_in_vain());
        left.answered();
        stays.answered();
        let behind = calls.end();
        assert_eq!(behind.never_ran, [named("left")]);
        assert!(behind.unanswered.is_empty());
    }

    #[test]
    fn nothing_starts_once_its_command_ended() {
        let calls = Arc::new(CommandCalls::default());
        let (started, _started) = caller(&calls, "started");
        let (denied, _denied) = caller(&calls, "denied");
        let (waits, _waits) = caller(&calls, "waits");
        assert!(started.start());
        denied.answered();
        let behind = calls.end();
        assert_eq!(behind.never_ran, [named("waits")]);
        assert_eq!(behind.unanswered, [named("started")]);
        assert!(!waits.start());
        let (late, _late) = caller(&calls, "late");
        assert!(!late.start());
    }

    #[test]
    fn a_call_that_ran_without_its_caller_is_left_behind() {
        let calls = Arc::new(CommandCalls::default());
        let (killed, gone) = caller(&calls, "killed");
        assert!(killed.start());
        gone.store(true, Ordering::SeqCst);
        killed.answered();
        let (unheard, _unheard) = caller(&calls, "unheard");
        assert!(unheard.start());
        unheard.answered();
        unheard.unheard();
        let behind = calls.end();
        assert_eq!(behind.unanswered, [named("killed"), named("unheard")]);
        assert!(behind.never_ran.is_empty());
    }

    #[test]
    fn a_call_made_again_says_that_it_ran() {
        let calls = Arc::new(CommandCalls::default());
        let (first, gone) = caller(&calls, "make");
        let (other, other_gone) = caller(&calls, "other");
        gone.store(true, Ordering::SeqCst);
        other_gone.store(true, Ordering::SeqCst);
        let (again, _again) = caller(&calls, "make");
        assert!(again.start());
        again.answered();
        drop((first, other));
        let mut ran = named("make");
        ran["same_call_ran"] = json!(true);
        assert_eq!(calls.end().never_ran, [ran, named("other")]);
    }

    #[test]
    fn long_names_arguments_and_lists_are_cut() {
        let calls = Arc::new(CommandCalls::default());
        for start in [false, true] {
            for _ in 0..CALLS_KEPT + 3 {
                let gone = Arc::new(AtomicBool::new(false));
                let (name, arguments) = ("x".repeat(200_000), json!("é".repeat(200_000)));
                let caller = calls.caller(&name, &arguments, gone);
                assert!(!start || caller.start());
            }
        }
        assert_eq!(calls.calls.lock().unstarted.values().flatten().count(), 100);
        let behind = calls.end();
        for list in [behind.never_ran, behind.unanswered] {
            assert_eq!(list.len(), CALLS_SHOWN + 1);
            for (key, most) in [("call", NAME_SHOWN), ("arguments", ARGUMENTS_SHOWN)] {
                let shown = list[0][key].as_str().unwrap();
                assert_eq!(shown.chars().count(), most + 1);
            }
            assert_eq!(
                list[CALLS_SHOWN],
                json!({ "more": CALLS_KEPT + 3 - CALLS_SHOWN })
            );
        }
    }

    /// A command often passes JSON as a string, such as a request's body.
    #[test]
    fn secrets_in_json_inside_a_string_are_hidden() {
        for value in [
            "pa\"ss\\word",
            "-----BEGIN-----\nAAAA\n-----END-----\n",
            "clé\t🔑",
            "pa/ss&wo+rd<é>",
        ] {
            let body = json!({ "token": value }).to_string();
            let twice = json!({ "body": body }).to_string();
            // As others write it: Python escapes what isn't ASCII, .NET in
            // uppercase and with more characters, and PHP each slash.
            let mut escaped = [String::new(), String::new()];
            for unit in value.encode_utf16() {
                escaped[0].push_str(&format!("\\u{unit:04x}"));
                escaped[1].push_str(&format!("\\u{unit:04X}"));
            }
            let [lower, upper] = escaped.map(|token| format!(r#"{{"token": "{token}"}}"#));
            let slashes = body.replace('/', "\\/");
            let again = json!({ "body": upper }).to_string();
            for body in [body, twice, lower, upper, slashes, again] {
                let calls = Arc::new(CommandCalls {
                    secrets: vec![("KEY".to_owned(), value.to_owned())],
                    ..CommandCalls::default()
                });
                let arguments = json!({ "send": format!("curl -d '{body}'") });
                calls.caller("t", &arguments, Arc::default());
                let shown = calls.end().never_ran[0]["arguments"].to_string();
                assert!(shown.contains("$KEY"), "{shown}");
                for part in [
                    "pa", "word", "AAAA", "cl", "🔑", "ud83d", "u0026", "u00e9", "u00E9", "rd",
                    "ss",
                ] {
                    assert!(!shown.contains(part), "{shown}");
                }
            }
        }
    }

    #[test]
    fn secrets_show_as_their_variables() {
        let secret = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let calls = Arc::new(CommandCalls {
            secrets: vec![
                secret("SHORT", "abc"),
                secret("LONG", "abc\"def\n"),
                secret("PIN", "4711"),
                secret("EMPTY", ""),
            ],
            ..CommandCalls::default()
        });
        let arguments = json!({
            "token": "Bearer abc\"def",
            "abc": [4711, 12],
            // The cut must not leave a part of a secret.
            "long": format!("{}abc\"def", "x".repeat(120)),
        });
        calls.caller("demo/abc", &arguments, Arc::default());
        let behind = calls.end().never_ran;
        assert_eq!(behind[0]["call"], "demo/$SHORT");
        let shown = behind[0]["arguments"].as_str().unwrap();
        let start = r#"{"token":"Bearer $LONG","$SHORT":["$PIN",12],"long":"xx"#;
        assert!(shown.starts_with(start), "{shown}");
        assert!(!shown.contains("abc"), "{shown}");
    }

    /// A secret of one repeated character would keep the search busy for
    /// minutes. The search gives up, and shows nothing of the text.
    #[test]
    fn a_search_that_takes_too_long_shows_nothing() {
        let hide = |text: &str, secret: &str| {
            without_secrets(text, &[("KEY".to_owned(), secret.to_owned())])
        };
        let secret = "a".repeat(3000) + "b";
        let near = "a".repeat(20_000);
        assert_eq!(hide(&near, &secret), "…");
        assert_eq!(hide(&(near + &secret), &secret), "…");
        // A key file that is there many times but for its last letter.
        let key = (0..60_u128).fold("-----BEGIN KEY-----\n".to_owned(), |key, line| {
            key + &format!(
                "{:032x}\n",
                (line + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15_f39c_c060)
            )
        }) + "-----END KEY-----";
        let near = format!("{} ", &key[..key.len() - 1]).repeat(20);
        let shown = hide(&format!("{near}{key}"), &key);
        assert!(shown == format!("{near}$KEY"), "{} bytes", shown.len());
    }
}
