//! What a web search or a page read shows in a conversation: the query
//! or address it asked for, the sources a search found, or why it failed.
//! Noura runs the calls; the plugin only draws them.

use serde_json::Value;

/// The web tools' names: Noura's own, and the plugin's before Noura ran
/// every call, which older chats hold.
pub(crate) const TOOLS: [&str; 4] = ["web_search", "web_fetch", "web_search", "web_fetch"];

/// Whether `message` is a web search or a page read, or the result of one.
pub(crate) fn is_web_call(message: &plugin_sdk::ai::Message) -> bool {
    message
        .tool_name
        .as_deref()
        .is_some_and(|name| TOOLS.contains(&name))
}

/// What a web tool call's arguments or result show on the page.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "plain thread tests read old call args")
)]
pub(crate) enum Shown {
    Searched(String),
    Read(String),
    Sources(Vec<(String, String)>),
    Page,
    Failed(String),
}

#[cfg(test)]
pub(crate) fn shown_call(content: &str) -> Option<Shown> {
    let arguments: Value = serde_json::from_str(content).ok()?;
    if let Some(query) = arguments.get("query").and_then(Value::as_str) {
        return Some(Shown::Searched(query.to_owned()));
    }
    let url = arguments.get("url").and_then(Value::as_str)?;
    Some(Shown::Read(url.to_owned()))
}

pub(crate) fn shown_result(content: &str) -> Option<Shown> {
    let result: Value = serde_json::from_str(content).ok()?;
    if let Some(message) = result.pointer("/error/message").and_then(Value::as_str) {
        return Some(Shown::Failed(message.to_owned()));
    }
    if let Some(results) = result.get("results").and_then(Value::as_array) {
        let sources = results
            .iter()
            .filter_map(|found| {
                let url = found.get("url").and_then(Value::as_str)?;
                let title = found
                    .get("title")
                    .and_then(Value::as_str)
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or(url);
                Some((title.to_owned(), url.to_owned()))
            })
            .collect();
        return Some(Shown::Sources(sources));
    }
    (result.get("text").is_some() && result.get("url").is_some()).then_some(Shown::Page)
}

pub(crate) fn domain(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host.split(':').next().unwrap_or_default();
    host.strip_prefix("www.")
        .unwrap_or(host)
        .to_ascii_lowercase()
}

pub(crate) fn sources_markdown(sources: &[(String, String)], answer: &str) -> Option<String> {
    let mut unique: Vec<&(String, String)> = Vec::new();
    for source in sources {
        let key = source.1.trim_end_matches('/');
        if !unique
            .iter()
            .any(|known| known.1.trim_end_matches('/') == key)
        {
            unique.push(source);
        }
    }
    let cited: Vec<&(String, String)> = unique
        .iter()
        .copied()
        .filter(|(_, url)| answer.contains(url.trim_end_matches('/')))
        .collect();
    let shown = if cited.is_empty() { unique } else { cited };
    if shown.is_empty() {
        return None;
    }
    let lines: Vec<String> = shown
        .iter()
        .map(|(title, url)| {
            let domain = domain(url);
            let title = if title.trim().is_empty() || title == url {
                domain.as_str()
            } else {
                title.trim()
            };
            format!("- [{}]({}) · {domain}", escape(title), link(url))
        })
        .collect();
    let heading = plugin_sdk::locale::lang().pick("Sources", "Sources", "Fuentes");
    Some(format!("{heading}\n\n{}", lines.join("\n")))
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(
            character,
            '[' | ']' | '(' | ')' | '*' | '_' | '`' | '<' | '>' | '\\'
        ) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn link(url: &str) -> String {
    url.replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('<', "%3C")
        .replace('>', "%3E")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_call_shows_its_query_or_address_and_a_search_its_sources() {
        assert!(matches!(
            shown_call(r#"{"query":"tomato care"}"#),
            Some(Shown::Searched(query)) if query == "tomato care"
        ));
        assert!(matches!(
            shown_call(r#"{"url":"https://garden.example.com/"}"#),
            Some(Shown::Read(url)) if url == "https://garden.example.com/"
        ));
        assert!(shown_call("not json").is_none());
    }

    #[test]
    fn a_source_shows_its_real_domain() {
        assert_eq!(domain("https://www.Example.com/a?b#c"), "example.com");
        assert_eq!(domain("https://docs.rs:443/tokio"), "docs.rs");
        assert_eq!(
            domain("https://user@garden.example.com/"),
            "garden.example.com"
        );
    }

    #[test]
    fn an_answer_shows_each_source_once_and_only_those_it_links_when_it_links_some() {
        let sources = vec![
            ("Tokio [docs]".to_owned(), "https://tokio.rs/".to_owned()),
            ("Again".to_owned(), "https://tokio.rs".to_owned()),
            (String::new(), "https://www.docs.rs/tokio (1)".to_owned()),
        ];
        assert_eq!(
            sources_markdown(&sources, "Tokio is a runtime.").unwrap(),
            "Sources\n\n\
             - [Tokio \\[docs\\]](https://tokio.rs/) · tokio.rs\n\
             - [docs.rs](https://www.docs.rs/tokio%20%281%29) · docs.rs"
        );
        assert_eq!(
            sources_markdown(&sources, "See [Tokio](https://tokio.rs).").unwrap(),
            "Sources\n\n- [Tokio \\[docs\\]](https://tokio.rs/) · tokio.rs"
        );
        assert_eq!(sources_markdown(&[], "Hi."), None);
    }
}
