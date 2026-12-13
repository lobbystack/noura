//! A small client for one MCP tool call over HTTP, as the keyless search
//! services take a search: a JSON-RPC `tools/call` POSTed through the
//! host request boundary to the service's one host, answered with JSON or
//! with server-sent events. A server may send notifications and requests
//! ahead of the answer on the same stream, so only a message with an ID
//! and no method answers the call. A service that refuses a call for its
//! quota says so with a successful answer whose result is an error.

use std::time::Duration;

use serde_json::{Value, json};

use super::{
    HostRequest, HostRequests, WebMethod,
    search_services::{ServiceFailure, refused_for_status, unreadable},
};

/// How long a service that answered a call with an error rests, as when
/// its free quota is used up.
pub(crate) const QUOTA_REST: Duration = Duration::from_secs(15 * 60);

/// Call the tool `tool` with `arguments` at the MCP endpoint `url`, on
/// `host` alone, and return the call's result.
pub(crate) async fn call_tool(
    requests: &HostRequests,
    url: &str,
    host: &str,
    tool: &str,
    arguments: Value,
    headers: Vec<(String, String)>,
) -> Result<Value, ServiceFailure> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    });
    let mut all_headers = vec![
        ("content-type".to_owned(), "application/json".to_owned()),
        (
            "accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("user-agent".to_owned(), "Noura".to_owned()),
    ];
    all_headers.extend(headers);
    let response = requests
        .send(
            HostRequest {
                method: WebMethod::Post,
                url: url.to_owned(),
                headers: all_headers,
                body: body.to_string().into_bytes(),
            },
            &[host.to_owned()],
        )
        .await
        .map_err(ServiceFailure::from)?;
    if !(200..300).contains(&response.status) {
        return Err(refused_for_status(response.status, &response.headers));
    }
    let text = String::from_utf8_lossy(&response.body);
    match answer(&text) {
        Some(Answer::Result(result)) => {
            if result.get("isError").and_then(Value::as_bool) == Some(true) {
                return Err(ServiceFailure::quota());
            }
            Ok(result)
        }
        Some(Answer::Error) => Err(unreadable()),
        None => Err(unreadable()),
    }
}

/// What answered the call.
#[derive(Debug, PartialEq)]
enum Answer {
    Result(Value),
    Error,
}

/// The message in `body` that answers the call: the body itself when it
/// is JSON, or the first such message among its events.
fn answer(body: &str) -> Option<Answer> {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        return message(trimmed);
    }
    let normalized = body.replace("\r\n", "\n");
    normalized.split("\n\n").find_map(|event| {
        let data: Vec<&str> = event
            .lines()
            .filter_map(|line| {
                line.strip_prefix("data:")
                    .map(|data| data.strip_prefix(' ').unwrap_or(data))
            })
            .collect();
        (!data.is_empty())
            .then(|| data.join("\n"))
            .and_then(|data| message(&data))
    })
}

/// `text` as the message that answers the call, if it is one: it has an
/// ID and no method.
fn message(text: &str) -> Option<Answer> {
    let message: Value = serde_json::from_str(text.trim()).ok()?;
    let object = message.as_object()?;
    if !object.contains_key("id") || object.contains_key("method") {
        return None;
    }
    if object.get("error").is_some_and(Value::is_object) {
        return Some(Answer::Error);
    }
    object.get("result").cloned().map(Answer::Result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_json_answer_is_read() {
        assert_eq!(
            answer(r#"{"jsonrpc":"2.0","id":1,"result":{"content":[]}}"#),
            Some(Answer::Result(json!({ "content": [] })))
        );
        assert_eq!(
            answer(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"no"}}"#),
            Some(Answer::Error)
        );
    }

    #[test]
    fn an_event_stream_answer_skips_notifications_and_joins_data_lines() {
        let body = "event: message\r\n\
                    data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\r\n\r\n\
                    event: message\n\
                    data: {\"jsonrpc\":\"2.0\",\"id\":1,\n\
                    data: \"result\":{\"isError\":false}}\n\n";
        assert_eq!(
            answer(body),
            Some(Answer::Result(json!({ "isError": false })))
        );
        assert_eq!(answer("event: ping\n\n"), None);
        assert_eq!(answer("not json"), None);
    }
}
