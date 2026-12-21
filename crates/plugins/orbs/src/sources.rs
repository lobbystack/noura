//! What a web search or a page read shows in a conversation.

use serde_json::Value;

pub(crate) const TOOLS: [&str; 4] = ["web_search", "web_fetch", "web_search", "web_fetch"];

pub(crate) enum Shown {
    Sources(Vec<(String, String)>),
    Page,
    Failed(String),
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
