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

/// The ways `value` reads in a text: as it is, and as JSON inside a string
/// writes it, with letters beyond ASCII kept or escaped.
fn forms(value: &str) -> Vec<String> {
    let mut forms = vec![value.to_owned()];
    for ascii in [false, true] {
        let mut form = value.to_owned();
        for _ in 0..JSON_LAYERS {
            form = in_json(&form, ascii);
            forms.push(form.clone());
        }
    }
    forms.sort_unstable();
    forms.dedup();
    forms
}

/// `text` as it stands between the quotes of a JSON string, where `ascii`
/// escapes every other character too, as Python does.
fn in_json(text: &str, ascii: bool) -> String {
    let quoted = Value::from(text).to_string();
    let inside = &quoted[1..quoted.len() - 1];
    let mut escaped = String::with_capacity(inside.len());
    for letter in inside.chars() {
        if ascii && !(' '..='~').contains(&letter) {
            for unit in letter.encode_utf16(&mut [0; 2]) {
                escaped.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            escaped.push(letter);
        }
    }
    escaped
}

/// `text` with the name of its variable, as in `$KEY`, for each of the
/// `secrets`.
fn without_secrets(text: &str, secrets: &[(String, String)]) -> String {
    let mut secrets: Vec<(&str, String)> = secrets
        .iter()
        // A shell drops the line break at the end of a value.
        .map(|(name, value)| (name.as_str(), value.trim()))
        .filter(|(_, value)| !value.is_empty())
        .flat_map(|(name, value)| forms(value).into_iter().map(move |form| (name, form)))
        .collect();
    // One secret can hold another.
    secrets.sort_by_key(|(_, value)| std::cmp::Reverse(value.len()));
    secrets
        .into_iter()
        .fold(text.to_owned(), |text, (name, value)| {
            text.replace(&value, &format!("${name}"))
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
        ] {
            let body = json!({ "token": value }).to_string();
            let twice = json!({ "body": body }).to_string();
            // As Python writes it.
            let ascii = format!(r#"{{"token": "{}"}}"#, in_json(value, true));
            assert!(ascii.is_ascii());
            for body in [body, twice, ascii] {
                let calls = Arc::new(CommandCalls {
                    secrets: vec![("KEY".to_owned(), value.to_owned())],
                    ..CommandCalls::default()
                });
                let arguments = json!({ "send": format!("curl -d '{body}'") });
                calls.caller("t", &arguments, Arc::default());
                let shown = calls.end().never_ran[0]["arguments"].to_string();
                assert!(shown.contains("$KEY"), "{shown}");
                for part in ["pa", "word", "AAAA", "cl", "🔑", "ud83d"] {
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
}
