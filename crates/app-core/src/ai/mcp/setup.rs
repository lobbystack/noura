//! What you type or paste to add an MCP server, and the server and keys it
//! makes. Every value that may be secret goes to the keychain by name, and
//! the server's own settings hold `${NAME}` in its place.

use serde_json::Value;
use url::Url;
use workspace_format::{orb::valid_env_var, valid_plugin_id};
use zeroize::Zeroizing;

use super::{McpServerConfig, McpTransport, connect::Secrets, is_loopback_host, valid_header_key};

/// The header a remote server's key goes in when nothing else is said.
pub const AUTHORIZATION: &str = "Authorization";
/// How long Noura waits for a remote server, and for a local one, whose
/// first start may download it.
const REMOTE_TIMEOUT_MS: u64 = 30_000;
const LOCAL_TIMEOUT_MS: u64 = 120_000;

/// One key of a server as you type it: its name, and its value, which is
/// empty while the one in the keychain stays.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct McpDraftKey {
    pub name: String,
    pub value: Zeroizing<String>,
    /// The keychain holds a value for it already.
    pub saved: bool,
}

/// Never prints the value.
impl std::fmt::Debug for McpDraftKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpDraftKey")
            .field("name", &self.name)
            .field("empty", &self.value.is_empty())
            .field("saved", &self.saved)
            .finish()
    }
}

/// A server as the add and edit dialog holds it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct McpDraft {
    /// The server you edit, or none for a new one.
    pub id: Option<String>,
    pub name: String,
    /// It's a program on this computer, not an address.
    pub local: bool,
    pub address: String,
    /// The program and its arguments, as you type them in a terminal.
    pub command: String,
    pub keys: Vec<McpDraftKey>,
    /// You signed in to it in the browser. A new address needs a new
    /// sign-in, so the tokens never go to another server.
    pub signed_in: bool,
}

/// Never prints the address or the command, where a key may be.
impl std::fmt::Debug for McpDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpDraft")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("local", &self.local)
            .field("keys", &self.keys)
            .finish_non_exhaustive()
    }
}

/// A server ready to test and save, with the key values to store. A key
/// whose value stays as the keychain has it isn't in `secrets`.
pub(crate) struct Built {
    pub(crate) config: McpServerConfig,
    pub(crate) secrets: Vec<(String, Zeroizing<String>)>,
}

impl McpDraft {
    /// The dialog for the server `config`, whose saved keys are `saved`.
    pub(crate) fn of(config: &McpServerConfig, saved: &[(String, bool)]) -> Self {
        let mut draft = Self {
            id: Some(config.id.clone()),
            name: config.display_name().to_owned(),
            keys: saved
                .iter()
                .filter(|(name, _)| name != super::signin::SIGN_IN)
                .map(|(name, saved)| McpDraftKey {
                    name: name.clone(),
                    value: Zeroizing::default(),
                    saved: *saved,
                })
                .collect(),
            ..Self::default()
        };
        match &config.transport {
            McpTransport::Stdio { command, args, .. } => {
                draft.local = true;
                draft.command = joined(std::iter::once(command).chain(args));
            }
            McpTransport::StreamableHttp { url, oauth, .. } => {
                draft.address = url.clone();
                draft.signed_in = oauth.is_some();
            }
        }
        draft
    }

    /// The program and arguments Noura starts for a local server, one per
    /// entry and with the program's full path once Noura found it. None
    /// while the command can't be read.
    pub fn starts(&self) -> Option<Vec<String>> {
        let mut parts = split(&self.command).ok()?;
        let program = parts.first_mut()?;
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if let Some(found) = super::programs::find_now(program) {
            *program = found.to_string_lossy().into_owned();
        }
        #[cfg(any(target_os = "ios", target_os = "android"))]
        let _ = program;
        take_argument_secrets(&mut parts);
        Some(parts)
    }

    /// Fill the dialog from text you pasted in it, when it's the JSON other
    /// apps keep their MCP servers in: one draft per server, or a sentence
    /// on why Noura can't use it. None when it isn't JSON.
    pub fn from_json(text: &str) -> Option<Result<Vec<Self>, String>> {
        let text = text.trim();
        let whole = if text.starts_with('{') {
            text.to_owned()
        } else if text.starts_with('"') && text.contains('{') {
            // One entry copied out of the file, without the braces around.
            format!("{{{}}}", text.trim_end_matches(','))
        } else {
            return None;
        };
        // serde_json's words hold a line and a column, never the text, but
        // they help nobody here.
        let Ok(value) = serde_json::from_str::<Value>(&whole) else {
            return Some(Err(
                "Noura can't read this JSON. Copy all of it, from the first brace to the last."
                    .to_owned(),
            ));
        };
        let found = drafts(&value);
        Some(if found.is_empty() {
            Err("This JSON holds no MCP server.".to_owned())
        } else {
            Ok(found)
        })
    }

    /// The server and keys this draft makes, or a sentence on what to
    /// change. `taken` says whether an ID is in use.
    pub(crate) fn build(
        &self,
        before: Option<&McpServerConfig>,
        taken: impl Fn(&str) -> bool,
    ) -> Result<Built, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Type a name.".to_owned());
        }
        if name.chars().count() > 60 || name.chars().any(hidden) {
            return Err("Type a shorter name in plain characters.".to_owned());
        }
        let mut secrets: Vec<(String, Zeroizing<String>)> = Vec::new();
        let mut transport = if self.local {
            let mut parts = split(&self.command)?;
            if parts.iter().any(|part| part.chars().any(hidden)) {
                return Err(
                    "The command holds characters that don't show. Type it again.".to_owned(),
                );
            }
            if parts.is_empty() {
                return Err("Type the command that starts the program.".to_owned());
            }
            secrets.extend(take_argument_secrets(&mut parts));
            let command = parts.remove(0);
            McpTransport::Stdio {
                command,
                args: parts,
                env_keys: Vec::new(),
            }
        } else {
            let (url, found) = take_address_secrets(&self.address)?;
            secrets.extend(found);
            let kept = before.and_then(|before| match &before.transport {
                McpTransport::StreamableHttp {
                    url: known, oauth, ..
                } if self.signed_in && *known == url => oauth.clone(),
                _ => None,
            });
            McpTransport::StreamableHttp {
                url,
                header_keys: Vec::new(),
                oauth: kept,
            }
        };
        let holes = holes_of(&transport);
        for key in &self.keys {
            let name = key.name.trim();
            let mut value = Zeroizing::new(key.value.trim().to_owned());
            // The usual key left empty asks for nothing: the server says
            // whether it wants one.
            if value.is_empty()
                && !key.saved
                && (name.is_empty() || (!self.local && name == AUTHORIZATION))
            {
                continue;
            }
            if secrets.iter().any(|(known, _)| known == name) {
                return Err(format!("Two keys are named {name}. Rename one."));
            }
            if value.is_empty() && !key.saved {
                return Err(format!("Type the value of {name}, or remove it."));
            }
            if value.chars().any(char::is_control) {
                return Err(format!(
                    "The value of {name} has a line break. Paste it again."
                ));
            }
            if !holes.iter().any(|hole| hole == name) {
                match &mut transport {
                    McpTransport::Stdio { env_keys, .. } => {
                        if !valid_env_var(name) {
                            return Err(format!(
                                "A program can't take a key named \u{201c}{}\u{201d}. Use capital letters, digits and underscores.",
                                shown(name)
                            ));
                        }
                        env_keys.push(name.to_owned());
                    }
                    McpTransport::StreamableHttp { header_keys, .. } => {
                        if !valid_header_key(name) {
                            return Err(format!(
                                "A server can't take a key named \u{201c}{}\u{201d}. Use letters, digits and hyphens.",
                                shown(name)
                            ));
                        }
                        if name.eq_ignore_ascii_case(AUTHORIZATION)
                            && !value.is_empty()
                            && !value.contains(' ')
                        {
                            value = Zeroizing::new(format!("Bearer {}", value.as_str()));
                        }
                        if !value.is_empty()
                            && reqwest::header::HeaderValue::from_str(&value).is_err()
                        {
                            return Err(format!(
                                "The value of {name} has characters a key can't hold. Paste it again."
                            ));
                        }
                        header_keys.push(name.to_owned());
                    }
                }
            }
            if !value.is_empty() {
                secrets.push((name.to_owned(), value));
            }
        }
        for hole in &holes {
            let given = secrets.iter().any(|(name, _)| name == hole)
                || self
                    .keys
                    .iter()
                    .any(|key| key.saved && key.name.trim() == hole);
            if !given {
                return Err(format!("Add a key named {hole} with its value."));
            }
        }
        let id = match before {
            Some(before) => before.id.clone(),
            None => id_for(name, taken),
        };
        let config = McpServerConfig {
            id,
            name: Some(name.to_owned()),
            timeout_ms: if self.local {
                LOCAL_TIMEOUT_MS
            } else {
                REMOTE_TIMEOUT_MS
            },
            transport,
            disabled: false,
            allow_tools: before.map(|b| b.allow_tools.clone()).unwrap_or_default(),
            deny_tools: before.map(|b| b.deny_tools.clone()).unwrap_or_default(),
        };
        config.validate()?;
        let mut names = config.secret_keys();
        let count = names.len();
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        if names.len() != count {
            return Err("Two keys have the same name. Rename one.".to_owned());
        }
        Ok(Built { config, secrets })
    }
}

/// `name` cut to what a sentence can show.
fn shown(name: &str) -> String {
    name.chars().filter(|c| !hidden(*c)).take(40).collect()
}

/// An ID for a server you call `name`: its letters and digits, with a
/// number after it while `taken` says another one has it.
fn id_for(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut id = String::new();
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            id.push(ch);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
        if id.len() >= 48 {
            break;
        }
    }
    let mut id = id.trim_end_matches('-').to_owned();
    if !valid_plugin_id(&id) {
        id = if id.is_empty() {
            "server".to_owned()
        } else {
            format!("server-{id}")
        };
    }
    if !taken(&id) {
        return id;
    }
    (2..)
        .map(|number| format!("{id}-{number}"))
        .find(|id| !taken(id))
        .unwrap_or(id)
}

/// A character that a person can't see in a command or a name, or that
/// changes the order the others show in.
fn hidden(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// The arguments of a command line, split at spaces outside quotes. A
/// backslash is a plain character on Windows, whose paths hold them.
fn split(line: &str) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut part: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = line.trim().chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            (None, '\'' | '"') => {
                quote = Some(ch);
                part.get_or_insert_default();
            }
            (None | Some('"'), '\\') if !cfg!(windows) => {
                if let Some(next) = chars.next() {
                    let part = part.get_or_insert_default();
                    if quote.is_some() && !matches!(next, '"' | '\\' | '$' | '`') {
                        part.push('\\');
                    }
                    part.push(next);
                }
            }
            (None, _) if ch.is_whitespace() => parts.extend(part.take()),
            // No shell runs the command, so Noura fills in your home
            // folder, and the dialog shows it.
            (None, '~')
                if part.is_none() && matches!(chars.clone().next(), None | Some('/' | ' ')) =>
            {
                part = Some(home().unwrap_or_else(|| "~".to_owned()));
            }
            _ => part.get_or_insert_default().push(ch),
        }
    }
    if quote.is_some() {
        return Err("The command has a quote that doesn't close.".to_owned());
    }
    parts.extend(part);
    Ok(parts)
}

fn home() -> Option<String> {
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    return super::programs::home().map(|home| home.to_string_lossy().into_owned());
    #[cfg(any(target_os = "ios", target_os = "android"))]
    None
}

/// `parts` as one line that [`split`] takes apart again.
fn joined<'a>(parts: impl Iterator<Item = &'a String>) -> String {
    let quoted = |part: &String| {
        let plain = !part.is_empty()
            && !part.chars().any(|ch| {
                ch.is_whitespace()
                    || matches!(ch, '\'' | '"' | '~')
                    || (ch == '\\' && !cfg!(windows))
            });
        if plain {
            return part.clone();
        }
        let pieces: Vec<String> = part.split('\'').map(|piece| format!("'{piece}'")).collect();
        pieces.join("\"'\"")
    };
    parts.map(quoted).collect::<Vec<_>>().join(" ")
}

/// Whether `name` can stand in a `${NAME}`.
fn valid_hole(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The names in the `${NAME}`s of `text`.
fn holes(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find('}') else { break };
        if valid_hole(&rest[..end]) {
            found.push(rest[..end].to_owned());
        }
        rest = &rest[end + 1..];
    }
    found
}

/// The keys the address or the arguments of `transport` take.
pub(super) fn holes_of(transport: &McpTransport) -> Vec<String> {
    let mut found = match transport {
        McpTransport::Stdio { args, .. } => args.iter().flat_map(|arg| holes(arg)).collect(),
        McpTransport::StreamableHttp { url, .. } => holes(url),
    };
    found.sort();
    found.dedup();
    found
}

fn fill(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find('}');
        if let Some(end) = end
            && valid_hole(&after[..end])
            && let Some(value) = value(&after[..end])
        {
            filled.push_str(&value);
            rest = &after[end + 1..];
        } else {
            filled.push_str("${");
            rest = after;
        }
    }
    filled.push_str(rest);
    filled
}

/// The argument `arg` with its keys in place.
#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
pub(super) fn filled(arg: &str, secrets: &Secrets) -> String {
    fill(arg, |name| secrets.get(name).map(|value| value.to_string()))
}

/// The address `url` with its keys in place. A key can't leave the part of
/// the address it's in, so it can't change the host.
pub(super) fn filled_url(url: &str, secrets: &Secrets) -> String {
    fill(url, |name| {
        secrets.get(name).map(|value| {
            url::form_urlencoded::byte_serialize(value.as_bytes())
                .collect::<String>()
                .replace('+', "%20")
        })
    })
}

/// The address `url` as Noura checks it, with plain letters for its keys.
pub(super) fn checked_url(url: &str) -> Option<Url> {
    Url::parse(&fill(url, |_| Some("key".to_owned()))).ok()
}

/// Whether `name`, a flag or a field, names something secret.
fn secret_name(name: &str) -> bool {
    let words: Vec<String> = name
        .to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .map(str::to_owned)
        .collect();
    let whole = words.concat();
    words.iter().any(|word| {
        matches!(
            word.as_str(),
            "key"
                | "token"
                | "secret"
                | "password"
                | "passwd"
                | "pass"
                | "pwd"
                | "auth"
                | "authorization"
                | "credential"
                | "credentials"
                | "bearer"
                | "pat"
                | "sig"
                | "signature"
                | "header"
                | "code"
        )
    }) || ["apikey", "token", "secret", "password", "accesskey"]
        .iter()
        .any(|end| whole.ends_with(end))
}

/// Whether `value` looks like a key wherever it stands: a known prefix, a
/// long mix of letters and digits, or an address with a password.
fn secret_value(value: &str) -> bool {
    if value.contains("${") {
        return false;
    }
    let prefixed = [
        "sk-",
        "sk_",
        "pk_",
        "rk_",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "xapp-",
        "ntn_",
        "secret_",
        "lin_api_",
        "AKIA",
        "AIza",
        "eyJ",
        "Bearer ",
        "Basic ",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix) && value.len() > prefix.len() + 4);
    let lower = value.to_ascii_lowercase();
    let password = Url::parse(value).is_ok_and(|url| url.password().is_some())
        || lower.contains("bearer ")
        || ["password=", "pwd=", "token=", "apikey=", "api_key="]
            .iter()
            .any(|word| lower.contains(word));
    prefixed || password || opaque(value)
}

/// Whether `value` is one long run of letters and digits, as generated
/// keys are.
fn opaque(value: &str) -> bool {
    value.len() >= 20
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-=+".contains(&byte))
        && value.bytes().filter(u8::is_ascii_digit).count() >= 3
        && value.bytes().any(|byte| byte.is_ascii_alphabetic())
}

/// A name for the key that `hint`, a flag or a field, takes.
fn hole_for(hint: &str, taken: &[(String, Zeroizing<String>)]) -> String {
    let mut name: String = hint
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .chars()
        .take(40)
        .collect();
    if name.is_empty() {
        name = "KEY".to_owned();
    }
    let free = |name: &str| !taken.iter().any(|(known, _)| known == name);
    if free(&name) {
        return name;
    }
    (2..)
        .map(|number| format!("{name}_{number}"))
        .find(|name| free(name))
        .unwrap_or(name)
}

/// Take the secret values out of `parts`, a program and its arguments, and
/// leave a `${NAME}` for each.
fn take_argument_secrets(parts: &mut [String]) -> Vec<(String, Zeroizing<String>)> {
    let mut found = Vec::new();
    let mut flag: Option<String> = None;
    for part in parts.iter_mut().skip(1) {
        let before = flag.take();
        if part.starts_with('-') {
            if let Some((name, value)) = part.split_once('=') {
                if !value.is_empty()
                    && !value.contains("${")
                    && (secret_name(name) || secret_value(value))
                {
                    let hole = hole_for(name, &found);
                    let filled = format!("{name}=${{{hole}}}");
                    found.push((hole, Zeroizing::new(value.to_owned())));
                    *part = filled;
                }
                continue;
            }
            if !secret_value(part) {
                flag = Some(part.clone());
                continue;
            }
        }
        if part.contains("${") {
            continue;
        }
        let named = before.as_deref().is_some_and(secret_name);
        if named || secret_value(part) {
            let hint = before.unwrap_or_default();
            let hole = hole_for(&hint, &found);
            let value = std::mem::replace(part, format!("${{{hole}}}"));
            found.push((hole, Zeroizing::new(value)));
        }
    }
    found
}

/// Keys taken out of an address, by the name that stands in for each.
type Taken = Vec<(String, Zeroizing<String>)>;

/// The address you typed, checked, with a `${NAME}` for each secret part
/// of its path and query.
fn take_address_secrets(address: &str) -> Result<(String, Taken), String> {
    const NOT_ADDRESS: &str = "Type the server's web address, such as https://example.com/mcp.";
    let address = address.trim();
    if address.is_empty() || address.chars().any(|ch| hidden(ch) || ch.is_whitespace()) {
        return Err(NOT_ADDRESS.to_owned());
    }
    let address = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let url = checked_url(&address).ok_or_else(|| NOT_ADDRESS.to_owned())?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(
            "Take the name and password out of the address, and add them as a key.".to_owned(),
        );
    }
    match url.scheme() {
        "https" => {}
        "http" if is_loopback_host(url.host_str()) => {}
        "http" => {
            return Err(
                "Use an address that starts with https. Plain http only works for this computer."
                    .to_owned(),
            );
        }
        _ => return Err(NOT_ADDRESS.to_owned()),
    }
    let address = address.split('#').next().unwrap_or_default();
    let (rest, query) = address
        .split_once('?')
        .map_or((address, None), |(rest, query)| (rest, Some(query)));
    let start = rest.find("://").map_or(0, |at| at + 3);
    let path = rest[start..].find('/').map_or(rest.len(), |at| start + at);
    if rest[..path].contains("${") {
        return Err(NOT_ADDRESS.to_owned());
    }
    let mut found = Vec::new();
    let decoded = |value: &str| {
        let field = Zeroizing::new(format!("v={}", value.replace('+', "%2B")));
        Zeroizing::new(
            url::form_urlencoded::parse(field.as_bytes())
                .map(|(_, value)| value.into_owned())
                .collect::<String>(),
        )
    };
    let segments: Vec<String> = rest[path..]
        .split('/')
        .map(|segment| {
            if secret_value(segment) {
                let hole = hole_for("ADDRESS_KEY", &found);
                found.push((hole.clone(), decoded(segment)));
                format!("${{{hole}}}")
            } else {
                segment.to_owned()
            }
        })
        .collect();
    let mut kept = format!("{}{}", &rest[..path], segments.join("/"));
    if let Some(query) = query {
        let fields: Vec<String> = query
            .split('&')
            .map(|field| match field.split_once('=') {
                Some((name, value))
                    if !value.is_empty()
                        && !value.contains("${")
                        && (secret_name(name) || secret_value(value)) =>
                {
                    let hole = hole_for(name, &found);
                    found.push((hole.clone(), decoded(value)));
                    format!("{name}=${{{hole}}}")
                }
                _ => field.to_owned(),
            })
            .collect();
        kept.push('?');
        kept.push_str(&fields.join("&"));
    }
    Ok((kept, found))
}

/// The servers in `value`, whichever of the usual shapes it has.
fn drafts(value: &Value) -> Vec<McpDraft> {
    if let Some(draft) = draft("", value) {
        return vec![draft];
    }
    let servers = ["mcpServers", "servers", "context_servers"]
        .iter()
        .find_map(|key| value.get(key))
        .or_else(|| value.get("mcp").and_then(|mcp| mcp.get("servers")))
        .unwrap_or(value);
    servers
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, server)| draft(name, server))
        .take(50)
        .collect()
}

fn draft(name: &str, value: &Value) -> Option<McpDraft> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::trim);
    let mut draft = McpDraft {
        name: name
            .chars()
            .filter(|ch| !hidden(*ch))
            .take(60)
            .collect::<String>()
            .trim()
            .to_owned(),
        ..McpDraft::default()
    };
    let keys = if let Some(command) = text("command").filter(|command| !command.is_empty()) {
        draft.local = true;
        let mut parts = vec![command.to_owned()];
        for arg in value
            .get("args")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            parts.push(match arg {
                Value::String(text) => plain_holes(text),
                other => other.to_string(),
            });
        }
        for (name, value) in take_argument_secrets(&mut parts) {
            draft.keys.push(McpDraftKey {
                name,
                value: typed(&value),
                saved: false,
            });
        }
        draft.command = joined(parts.iter());
        value.get("env")
    } else {
        let url = ["url", "serverUrl", "httpUrl"]
            .iter()
            .find_map(|key| text(key))?;
        let url = plain_holes(url);
        match take_address_secrets(&url) {
            Ok((address, secrets)) => {
                draft.address = address;
                draft
                    .keys
                    .extend(secrets.into_iter().map(|(name, value)| McpDraftKey {
                        name,
                        value: typed(&value),
                        saved: false,
                    }));
            }
            Err(_) => draft.address = url,
        }
        value.get("headers")
    };
    let holes = if draft.local {
        holes(&draft.command)
    } else {
        holes(&draft.address)
    };
    for hole in holes {
        if !draft.keys.iter().any(|key| key.name == hole) {
            draft.keys.push(McpDraftKey {
                name: hole,
                ..McpDraftKey::default()
            });
        }
    }
    for (name, value) in keys.and_then(Value::as_object).into_iter().flatten() {
        let value = match value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        draft.keys.push(McpDraftKey {
            name: name.clone(),
            value: typed(&value),
            saved: false,
        });
    }
    Some(draft)
}

/// `value` as the dialog fills it in: nothing for a stand-in such as
/// `<your token>` or `${input:token}`, which you replace.
fn typed(value: &str) -> Zeroizing<String> {
    let bare = value.trim().trim_start_matches("Bearer ").trim();
    let lower = bare.to_ascii_lowercase();
    let stand_in = bare.contains("${")
        || (bare.starts_with('<') && bare.ends_with('>'))
        || lower.starts_with("your")
        || lower.contains("your_")
        || lower.contains("your-")
        || (bare.len() >= 3 && lower.chars().all(|ch| ch == 'x' || ch == '.' || ch == '*'));
    Zeroizing::new(if stand_in {
        String::new()
    } else {
        value.trim().to_owned()
    })
}

/// `text` with stand-ins such as `${input:api-key}` and `${env:API_KEY}`
/// as `${API_KEY}`.
fn plain_holes(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        plain.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            plain.push_str(&rest[start..]);
            return plain;
        };
        let name = after[..end].rsplit(':').next().unwrap_or_default();
        plain.push_str("${");
        plain.push_str(&hole_for(name, &[]));
        plain.push('}');
        rest = &after[end + 1..];
    }
    plain.push_str(rest);
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    fn build(draft: &McpDraft) -> Result<Built, String> {
        draft.build(None, |_| false)
    }

    #[test]
    fn a_command_line_splits_and_joins_the_same() {
        for parts in [
            vec!["npx", "-y", "@scope/server"],
            vec!["run", "/Users/ada/My Notes", "it's \"odd\"", "", "a\\b"],
        ] {
            let parts: Vec<String> = parts.into_iter().map(str::to_owned).collect();
            assert_eq!(split(&joined(parts.iter())).unwrap(), parts);
        }
        assert_eq!(split("run 'one two' \"three four\"").unwrap().len(), 3);
        assert!(split("run 'one").is_err());
        let home = home().unwrap();
        assert_eq!(
            split("run ~/Notes '~/Notes' a~b").unwrap()[1..],
            [format!("{home}/Notes"), "~/Notes".into(), "a~b".into()]
        );
    }

    #[test]
    fn pasted_json_fills_the_dialog_and_no_setting_holds_a_key() {
        let text = format!(
            r#"{{"mcpServers": {{
              "GitHub": {{"url": "https://api.example.com/mcp?api_key={TOKEN}&toolset=all",
                          "headers": {{"Authorization": "Bearer {TOKEN}"}}}},
              "files": {{"command": "npx", "args": ["-y", "server", "--token", "{TOKEN}", "/My Notes"],
                         "env": {{"API_KEY": "{TOKEN}", "OTHER": "<your key>"}}}}
            }}}}"#
        );
        let drafts = McpDraft::from_json(&text).unwrap().unwrap();
        assert_eq!(drafts.len(), 2);
        assert!(!format!("{drafts:?}").contains(TOKEN));
        for draft in &drafts {
            assert!(!draft.command.contains(TOKEN) && !draft.address.contains(TOKEN));
        }
        let remote = drafts.iter().find(|draft| !draft.local).unwrap();
        let built = build(remote).unwrap();
        assert_eq!(built.config.id, "github");
        let json = serde_json::to_string(&built.config).unwrap();
        assert!(!json.contains(TOKEN), "{json}");
        assert!(json.contains("toolset=all"), "{json}");
        assert_eq!(built.config.secret_keys(), ["API_KEY", "Authorization"]);

        let mut local = drafts.iter().find(|draft| draft.local).unwrap().clone();
        assert!(build(&local).is_err(), "the stand-in needs a value");
        local.keys.retain(|key| key.name != "OTHER");
        let built = build(&local).unwrap();
        let json = serde_json::to_string(&built.config).unwrap();
        assert!(!json.contains(TOKEN), "{json}");
        assert!(json.contains("/My Notes"), "{json}");
        assert_eq!(built.config.secret_keys(), ["API_KEY", "TOKEN"]);
        let secrets: Secrets = built.secrets.into_iter().collect();
        assert_eq!(filled("${TOKEN}", &secrets), TOKEN);
    }

    #[test]
    fn keys_typed_in_the_command_or_the_address_move_to_the_keychain() {
        let draft = McpDraft {
            name: "Db".to_owned(),
            local: true,
            command: "uvx db --url postgres://ada:hunter2@db.example/x --api-key=abc".to_owned(),
            ..McpDraft::default()
        };
        let built = build(&draft).unwrap();
        let json = serde_json::to_string(&built.config).unwrap();
        assert!(!json.contains("hunter2") && !json.contains("abc"), "{json}");
        assert_eq!(built.secrets.len(), 2);
        let shown = draft.starts().unwrap().join(" ");
        assert!(!shown.contains("hunter2"), "{shown}");

        let remote = |address: &str| {
            build(&McpDraft {
                name: "A".to_owned(),
                address: address.to_owned(),
                ..McpDraft::default()
            })
        };
        let built = remote("mcp.example.com/s/a1b2c3d4e5f6a7b8c9d0e1f2/mcp").unwrap();
        let McpTransport::StreamableHttp { url, .. } = &built.config.transport else {
            panic!("a remote server");
        };
        assert_eq!(url, "https://mcp.example.com/s/${ADDRESS_KEY}/mcp");
        assert!(remote("http://example.com/mcp").is_err());
        assert!(remote("http://127.0.0.1:3000/mcp").is_ok());
        assert!(remote("https://ada:hunter2@example.com/mcp").is_err());
        assert!(remote("https://${HOST}/mcp").is_err());
        assert!(remote("file:///etc/passwd").is_err());
        let secrets: Secrets =
            [("K".to_owned(), Zeroizing::new("a/../?b#@evil".to_owned()))].into();
        assert_eq!(
            filled_url("https://example.com/${K}/mcp", &secrets),
            "https://example.com/a%2F..%2F%3Fb%23%40evil/mcp"
        );
    }

    #[test]
    fn hidden_characters_and_reserved_names_are_refused() {
        let mut draft = McpDraft {
            name: "Tools".to_owned(),
            local: true,
            command: "npx safe\u{202e}exe".to_owned(),
            ..McpDraft::default()
        };
        assert!(build(&draft).is_err());
        draft.command = "npx safe".to_owned();
        draft.keys.push(McpDraftKey {
            name: "DYLD_INSERT_LIBRARIES".to_owned(),
            value: Zeroizing::new("/tmp/x".to_owned()),
            saved: false,
        });
        assert!(build(&draft).is_err());
    }

    #[test]
    fn ids_come_from_names_and_stay_apart() {
        assert_eq!(id_for("My GitHub!", |_| false), "my-github");
        assert_eq!(id_for("GitHub", |id| id == "github"), "github-2");
        assert_eq!(id_for("日本", |_| false), "server");
        assert_eq!(id_for("1Password", |_| false), "server-1password");
    }

    #[test]
    fn a_bare_key_becomes_a_bearer_header() {
        let mut draft = McpDraft {
            name: "A".to_owned(),
            address: "https://example.com/mcp".to_owned(),
            keys: vec![McpDraftKey {
                name: AUTHORIZATION.to_owned(),
                value: Zeroizing::new("abc".to_owned()),
                saved: false,
            }],
            ..McpDraft::default()
        };
        assert_eq!(build(&draft).unwrap().secrets[0].1.as_str(), "Bearer abc");
        draft.keys[0].value = Zeroizing::new("Basic abc".to_owned());
        assert_eq!(build(&draft).unwrap().secrets[0].1.as_str(), "Basic abc");
    }
}
