//! A stand-in for a model: it speaks Ollama's protocol on this computer and
//! answers from a script, so a journey never waits for a real model, needs no
//! account and gets the same words every time.

use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    thread,
};

use serde_json::{Value, json};

use crate::noura::Result;

/// The model's name.
pub const NAME: &str = "stand-in";

/// What the model does with a message: the words to look for in it, the tool
/// it calls first, and its answer once every tool it called has a result.
type Line = (
    &'static str,
    Option<(&'static str, fn() -> Value)>,
    &'static str,
);

const SCRIPT: &[Line] = &[
    ("How many rows", None, "Two rows by the wall."),
    (
        "Add a note about compost",
        Some((
            "write",
            || json!({ "path": "Compost.md", "content": "Turn it every week.\n" }),
        )),
        "That is settled.",
    ),
    (
        "Write down the watering plan",
        Some((
            "write",
            || json!({ "path": "Watering plan.md", "content": "Water the beans at dusk.\n" }),
        )),
        "The watering plan is written down.",
    ),
    (
        "every morning",
        Some(("suggest_routine", || {
            json!({
                "title": "Morning check",
                "when": "every day at 8:00",
                "task": "List the plants that need water."
            })
        })),
        "I look every morning from now on.",
    ),
];

/// Start the model. Returns the address to connect to. It ends with the tests.
pub fn start() -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let address = listener.local_addr().map_err(|error| error.to_string())?;
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer(stream));
        }
    });
    Ok(format!("http://{address}/"))
}

/// Answer one request, then close the connection.
fn answer(mut stream: TcpStream) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let Some((name, value)) = header.split_once(':') else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (status, reply) = match first.split(' ').nth(1)? {
        "/api/tags" => (
            "200 OK",
            json!({ "models": [{ "name": NAME, "model": NAME }] }).to_string(),
        ),
        "/api/chat" => ("200 OK", chat(&serde_json::from_slice(&body).ok()?)),
        _ => ("404 Not Found", json!({ "error": "not found" }).to_string()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{reply}",
        reply.len()
    )
    .ok()
}

/// The answer to the last message, one JSON value a line.
fn chat(request: &Value) -> String {
    let none = Vec::new();
    let messages = request["messages"].as_array().unwrap_or(&none);
    let role = |role: &'static str| move |message: &Value| message["role"] == role;
    let asked = messages.iter().rposition(role("user")).unwrap_or(0);
    let text = messages
        .get(asked)
        .and_then(|message| message["content"].as_str())
        .unwrap_or_default();
    let has_result = messages.iter().skip(asked).any(role("tool"));
    let line = SCRIPT.iter().find(|(words, ..)| text.contains(words));
    let message = match line {
        Some((_, Some((tool, arguments)), _)) if !has_result => json!({
            "role": "assistant",
            "content": "",
            "tool_calls": [{ "function": { "name": tool, "arguments": arguments() } }],
        }),
        Some((.., answer)) => json!({ "role": "assistant", "content": answer }),
        // Noura also asks for a chat's title.
        None => json!({ "role": "assistant", "content": "Garden" }),
    };
    let lines = [
        json!({ "model": NAME, "message": message, "done": false }),
        json!({
            "model": NAME,
            "message": { "role": "assistant", "content": "" },
            "done": true,
            "done_reason": "stop",
            "prompt_eval_count": 100,
            "eval_count": 20,
        }),
    ];
    lines.iter().map(|line| format!("{line}\n")).collect()
}
