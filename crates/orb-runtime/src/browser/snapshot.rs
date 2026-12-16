//! A page as the model reads it: Chrome's accessibility tree, with a
//! short reference such as `e12` on each element the model can act on.
//!
//! Adapted from Vercel's agent-browser at `8e9f220d` (Apache-2.0),
//! `cli/src/native/snapshot.rs` and the reference map in
//! `cli/src/native/element.rs`; `docs/provenance/agent-browser.md` lists
//! what came from where and what changed. Noura keeps agent-browser's
//! roles, its tree building (runs of static text joined, a lone text that
//! repeats its parent's name dropped), its line format and its references
//! that stay the same for the same element of the same document. It adds
//! what an Orb's kernel needs: fields whose values stay hidden, a cap on
//! the snapshot's length that says what it left out, and references bound
//! to the tab and the document they came from, with the role and name the
//! model saw.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use super::types::TabId;

/// Roles the model can act on. From agent-browser.
pub(crate) const INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "link",
    "textbox",
    "checkbox",
    "radio",
    "combobox",
    "listbox",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "treeitem",
    "DisclosureTriangle",
    "ColorWell",
    "Iframe",
];

/// Table cells get references so the model can point at a value. From
/// agent-browser.
const TABLE_CELL_ROLES: &[&str] = &["cell", "gridcell", "columnheader", "rowheader"];

/// Named content gets references too. From agent-browser.
const CONTENT_ROLES: &[&str] = &[
    "heading",
    "listitem",
    "article",
    "region",
    "main",
    "navigation",
];

const ZERO_WIDTH_CHARS: &[char] = &['\u{FEFF}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}'];

/// Deeper trees than this stop: a page can nest without end.
const MAX_TREE_DEPTH: usize = 512;

/// About 20,000 tokens of text.
pub const MAX_SNAPSHOT_CHARS: usize = 80_000;

fn normalize_name(name: &str) -> String {
    name.chars()
        .filter_map(|ch| match ch {
            '\u{00A0}' => Some(' '),
            ch if ZERO_WIDTH_CHARS.contains(&ch) => None,
            ch => Some(ch),
        })
        .collect()
}

/// Whether a role is one the model acts on, for `interactive_only`.
pub(crate) fn actionable(role: &str) -> bool {
    INTERACTIVE_ROLES.contains(&role) && role != "Iframe"
}

// ---- Sensitive fields --------------------------------------------------

/// A field whose value the model never sees and never fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sensitive {
    /// A password.
    Password,
    /// A one-time code, as a sign-in sends by text or an app shows.
    OneTimeCode,
    /// A payment card's number, security code, expiry or holder.
    Card,
    /// A field the page marks as private.
    Marked,
}

impl Sensitive {
    /// The word the snapshot shows for the field.
    pub fn word(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::OneTimeCode => "one-time code",
            Self::Card => "payment card",
            Self::Marked => "private",
        }
    }

    /// Whether you finish it to pay, rather than to sign in.
    pub fn pays(self) -> bool {
        self == Self::Card
    }
}

/// The parts of a DOM element that decide whether it's sensitive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Element {
    /// The tag, lowercase.
    pub tag: String,
    pub attributes: HashMap<String, String>,
}

impl Element {
    /// From `DOM.describeNode`'s or `DOM.getDocument`'s node.
    pub(crate) fn of(node: &Value) -> Self {
        let mut attributes = HashMap::new();
        if let Some(list) = node["attributes"].as_array() {
            for pair in list.chunks(2) {
                if let [name, value] = pair {
                    attributes.insert(
                        name.as_str().unwrap_or_default().to_ascii_lowercase(),
                        value.as_str().unwrap_or_default().to_owned(),
                    );
                }
            }
        }
        Self {
            tag: node["localName"]
                .as_str()
                .or_else(|| node["nodeName"].as_str())
                .unwrap_or_default()
                .to_ascii_lowercase(),
            attributes,
        }
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    /// Whether the model must never see or fill this element's value.
    pub(crate) fn sensitive(&self) -> Option<Sensitive> {
        if !matches!(self.tag.as_str(), "input" | "textarea" | "select")
            && self.attribute("contenteditable").is_none()
            && self.attribute("role").is_none()
        {
            return None;
        }
        let kind = self
            .attribute("type")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            kind.as_str(),
            "hidden" | "submit" | "button" | "reset" | "image" | "checkbox" | "radio" | "file"
        ) {
            return None;
        }
        if self.tag == "input" && kind == "password" {
            return Some(Sensitive::Password);
        }
        let autocomplete = self
            .attribute("autocomplete")
            .unwrap_or_default()
            .to_ascii_lowercase();
        for token in autocomplete.split_whitespace() {
            match token {
                "current-password" | "new-password" => return Some(Sensitive::Password),
                "one-time-code" => return Some(Sensitive::OneTimeCode),
                token if token.starts_with("cc-") => return Some(Sensitive::Card),
                _ => {}
            }
        }
        for marker in ["data-sensitive", "data-private"] {
            if self.attribute(marker).is_some_and(|value| value != "false") {
                return Some(Sensitive::Marked);
            }
        }
        // Names pages give these fields when they leave out `autocomplete`.
        let words: String = ["name", "id", "aria-label", "placeholder"]
            .iter()
            .filter_map(|attribute| self.attribute(attribute))
            .collect::<Vec<_>>()
            .join(" ");
        named_sensitive(&words)
    }
}

/// What a field's name, ID, label or placeholder says it holds.
fn named_sensitive(words: &str) -> Option<Sensitive> {
    let joined: String = words
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    // Split on anything but letters and digits, and between a lowercase
    // letter and an uppercase one, as `cardCvc` names its parts.
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut last_lower = false;
    for ch in words.chars() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            last_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && last_lower && !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
        last_lower = ch.is_ascii_lowercase();
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    let has = |word: &str| tokens.iter().any(|token| token == word);
    if [
        "cardnumber",
        "ccnumber",
        "creditcard",
        "securitycode",
        "cardcode",
    ]
    .iter()
    .any(|word| joined.contains(word))
        || ["cvc", "cvv", "cvv2", "csc"].iter().any(|word| has(word))
    {
        return Some(Sensitive::Card);
    }
    if ["onetimecode", "onetimepassword", "verificationcode"]
        .iter()
        .any(|word| joined.contains(word))
        || ["otp", "totp", "2fa", "mfa"].iter().any(|word| has(word))
    {
        return Some(Sensitive::OneTimeCode);
    }
    if ["password", "passwd", "passcode"]
        .iter()
        .any(|word| joined.contains(word))
    {
        return Some(Sensitive::Password);
    }
    None
}

/// The elements of a document by their backend node IDs, from
/// `DOM.getDocument` with `depth: -1` and `pierce: true`.
pub(crate) fn elements(document: &Value) -> HashMap<i64, Element> {
    let mut found = HashMap::new();
    let mut pending = vec![&document["root"]];
    while let Some(node) = pending.pop() {
        if node["nodeType"].as_i64() == Some(1)
            && let Some(id) = node["backendNodeId"].as_i64()
        {
            found.insert(id, Element::of(node));
        }
        for key in ["children", "shadowRoots"] {
            if let Some(children) = node[key].as_array() {
                pending.extend(children.iter());
            }
        }
        // A same-site frame's document comes with the page's; its
        // elements are the page's for this purpose.
        if node["contentDocument"].is_object() {
            pending.push(&node["contentDocument"]);
        }
    }
    found
}

// ---- The accessibility tree --------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AxNode {
    node_id: String,
    #[serde(default)]
    ignored: bool,
    #[serde(default)]
    role: Option<AxValue>,
    #[serde(default)]
    name: Option<AxValue>,
    #[serde(default)]
    value: Option<AxValue>,
    #[serde(default)]
    properties: Vec<AxProperty>,
    #[serde(default)]
    child_ids: Vec<String>,
    #[serde(default, rename = "backendDOMNodeId")]
    backend_dom_node_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct AxValue {
    #[serde(default)]
    value: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct AxProperty {
    name: String,
    value: AxValue,
}

fn ax_string(value: &Option<AxValue>) -> String {
    match value.as_ref().and_then(|value| value.value.as_ref()) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    }
}

fn ax_value(value: &Option<AxValue>) -> Option<String> {
    match value.as_ref().and_then(|value| value.value.as_ref()) {
        Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

/// Chrome names an iframe's node two ways.
fn normalize_role(role: String) -> String {
    if role == "IframePresentational" {
        "Iframe".to_owned()
    } else {
        role
    }
}

/// The nodes of `Accessibility.getFullAXTree`'s result.
pub(crate) fn ax_nodes(result: &Value) -> Vec<AxNode> {
    result["nodes"]
        .as_array()
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(|node| serde_json::from_value(node.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// The role and name of the first node of `Accessibility.getPartialAXTree`.
pub(crate) fn first_role_and_name(result: &Value) -> Option<(String, String)> {
    let nodes = ax_nodes(result);
    let node = nodes.iter().find(|node| !node.ignored).or(nodes.first())?;
    Some((normalize_role(ax_string(&node.role)), ax_string(&node.name)))
}

#[derive(Default)]
struct TreeNode {
    role: String,
    name: String,
    level: Option<i64>,
    checked: Option<String>,
    expanded: Option<bool>,
    selected: Option<bool>,
    disabled: Option<bool>,
    required: Option<bool>,
    value: Option<String>,
    backend: Option<i64>,
    children: Vec<usize>,
    has_ref: bool,
    ref_id: Option<String>,
    /// What a page made clickable without a role.
    clickable: Option<String>,
    sensitive: Option<Sensitive>,
    href: Option<String>,
}

impl TreeNode {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn label(&self) -> &str {
        match &self.clickable {
            Some(text) if self.name.is_empty() => text,
            _ => &self.name,
        }
    }
}

/// Builds the tree: one node per accessibility node, ignored ones empty,
/// runs of static text joined into the first, and a lone static text
/// that repeats its parent's name dropped. From agent-browser's
/// `build_tree_with_index`.
fn build_tree(nodes: &[AxNode]) -> (Vec<TreeNode>, Vec<usize>) {
    let index: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(position, node)| (node.node_id.as_str(), position))
        .collect();
    let mut tree: Vec<TreeNode> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let role = normalize_role(ax_string(&node.role));
        if (node.ignored && role != "RootWebArea") || role == "InlineTextBox" {
            tree.push(TreeNode::default());
            continue;
        }
        let mut entry = TreeNode {
            role,
            name: ax_string(&node.name),
            value: ax_value(&node.value),
            backend: node.backend_dom_node_id,
            ..TreeNode::default()
        };
        for property in &node.properties {
            let value = property.value.value.as_ref();
            match property.name.as_str() {
                "level" => entry.level = value.and_then(Value::as_i64),
                "checked" => {
                    entry.checked = value.map(|value| match value {
                        Value::String(text) => text.clone(),
                        Value::Bool(flag) => flag.to_string(),
                        _ => "false".to_owned(),
                    });
                }
                "expanded" => entry.expanded = value.and_then(Value::as_bool),
                "selected" => entry.selected = value.and_then(Value::as_bool),
                "disabled" => entry.disabled = value.and_then(Value::as_bool),
                "required" => entry.required = value.and_then(Value::as_bool),
                _ => {}
            }
        }
        tree.push(entry);
    }
    let mut is_child = vec![false; tree.len()];
    for (position, node) in nodes.iter().enumerate() {
        for child in &node.child_ids {
            if let Some(&child) = index.get(child.as_str()) {
                tree[position].children.push(child);
                is_child[child] = true;
            }
        }
    }
    for position in 0..tree.len() {
        if tree[position].role.is_empty() || tree[position].children.is_empty() {
            continue;
        }
        let children = tree[position].children.clone();
        let mut start = 0;
        while start < children.len() {
            if tree[children[start]].role != "StaticText" {
                start += 1;
                continue;
            }
            let mut end = start + 1;
            while end < children.len() && tree[children[end]].role == "StaticText" {
                end += 1;
            }
            if end > start + 1 {
                let joined: String = (start..end)
                    .map(|at| tree[children[at]].name.clone())
                    .collect();
                tree[children[start]].name = joined;
                for &child in &children[start + 1..end] {
                    tree[child].clear();
                }
            }
            start = end;
        }
        if children.len() == 1
            && tree[children[0]].role == "StaticText"
            && tree[position].name == tree[children[0]].name
        {
            tree[children[0]].clear();
        }
    }
    let roots = (0..tree.len()).filter(|&at| !is_child[at]).collect();
    (tree, roots)
}

// ---- References --------------------------------------------------------

/// What a reference stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RefEntry {
    pub tab: TabId,
    /// The loader of the document it came from.
    pub loader: String,
    pub backend: i64,
    pub role: String,
    pub name: String,
    pub sensitive: Option<Sensitive>,
}

/// Every reference the browser's snapshots handed out. A reference
/// names one element of one document of one tab; the same element keeps
/// its reference in later snapshots of that document, and a new document
/// gets new ones. From agent-browser's `RefMap`, without its back-forward
/// cache, frames and fallbacks by role and name.
#[derive(Default)]
pub(crate) struct RefMap {
    next: usize,
    map: HashMap<String, RefEntry>,
    /// Each element's reference, by tab, document and backend node.
    durable: HashMap<(TabId, String, i64), String>,
    /// References of documents a tab left, so a call that names one hears
    /// that it's stale rather than unknown.
    retired: HashSet<String>,
}

/// Why a reference doesn't name an element now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RefProblem {
    /// No snapshot handed it out.
    Unknown,
    /// Its page or element changed since.
    Stale,
}

const MAX_RETIRED: usize = 20_000;

impl RefMap {
    /// Takes in a new snapshot of `tab`'s document `loader`: references of
    /// the tab's earlier documents retire.
    fn observe(&mut self, tab: TabId, loader: &str) {
        let old: Vec<String> = self
            .map
            .iter()
            .filter(|(_, entry)| entry.tab == tab && entry.loader != loader)
            .map(|(id, _)| id.clone())
            .collect();
        for id in old {
            self.map.remove(&id);
            if self.retired.len() < MAX_RETIRED {
                self.retired.insert(id);
            }
        }
        self.durable
            .retain(|(entry_tab, entry_loader, _), _| *entry_tab != tab || entry_loader == loader);
    }

    fn assign(
        &mut self,
        tab: TabId,
        loader: &str,
        backend: i64,
        role: &str,
        name: &str,
        sensitive: Option<Sensitive>,
    ) -> String {
        let key = (tab, loader.to_owned(), backend);
        let id = match self.durable.get(&key) {
            Some(id) => id.clone(),
            None => {
                self.next += 1;
                let id = format!("e{}", self.next);
                self.durable.insert(key, id.clone());
                id
            }
        };
        self.map.insert(
            id.clone(),
            RefEntry {
                tab,
                loader: loader.to_owned(),
                backend,
                role: role.to_owned(),
                name: name.to_owned(),
                sensitive,
            },
        );
        id
    }

    /// What `id` stands for.
    pub(crate) fn get(&self, id: &str) -> Result<&RefEntry, RefProblem> {
        let id = parse_ref(id).ok_or(RefProblem::Unknown)?;
        match self.map.get(&id) {
            Some(entry) => Ok(entry),
            None if self.retired.contains(&id) => Err(RefProblem::Stale),
            None => Err(RefProblem::Unknown),
        }
    }

    /// The tab closed: its references retire.
    pub(crate) fn forget_tab(&mut self, tab: TabId) {
        self.observe(tab, "");
    }
}

/// `e12`, `@e12` or `ref=e12` as `e12`. From agent-browser's `parse_ref`.
pub(crate) fn parse_ref(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let bare = trimmed
        .strip_prefix('@')
        .or_else(|| trimmed.strip_prefix("ref="))
        .unwrap_or(trimmed);
    let digits = bare.strip_prefix('e')?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| bare.to_owned())
}

// ---- Rendering ---------------------------------------------------------

/// What a snapshot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SnapshotOptions {
    /// Only elements the model can act on.
    pub interactive_only: bool,
    /// The longest text, in characters; [`MAX_SNAPSHOT_CHARS`] by default.
    pub max_chars: Option<usize>,
}

/// One reference a snapshot shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRef {
    pub id: String,
    pub role: String,
    pub name: String,
    pub sensitive: Option<Sensitive>,
    /// Where a link goes, when the element has an `href`.
    pub href: Option<String>,
}

/// The text the model reads and the references it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rendered {
    pub text: String,
    pub refs: Vec<SnapshotRef>,
    /// Lines the cap left out.
    pub left_out: usize,
}

/// An element a page made clickable or editable without a role: from
/// agent-browser's cursor scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clickable {
    pub backend: i64,
    /// `clickable`, `editable` or `focusable`.
    pub kind: String,
    pub text: String,
}

struct Line {
    indent: usize,
    text: String,
    role: String,
    reference: Option<SnapshotRef>,
}

/// Builds the snapshot of `tab`'s document `loader` from its accessibility
/// nodes, its elements and what the cursor scan found, and records its
/// references in `refs`.
pub(crate) fn render(
    nodes: &[AxNode],
    elements: &HashMap<i64, Element>,
    clickables: &[Clickable],
    refs: &mut RefMap,
    tab: TabId,
    loader: &str,
    options: SnapshotOptions,
) -> Rendered {
    let (mut tree, roots) = build_tree(nodes);
    let clickable: HashMap<i64, &Clickable> = clickables
        .iter()
        .map(|found| (found.backend, found))
        .collect();
    refs.observe(tab, loader);
    for node in &mut tree {
        if node.role.is_empty() {
            continue;
        }
        let role = node.role.as_str();
        let mut should_ref = INTERACTIVE_ROLES.contains(&role)
            || TABLE_CELL_ROLES.contains(&role)
            || (CONTENT_ROLES.contains(&role) && !node.name.is_empty());
        if let Some(found) = node.backend.and_then(|backend| clickable.get(&backend))
            && !actionable(role)
        {
            should_ref = true;
            node.clickable = Some(found.text.clone());
        }
        node.sensitive = node
            .backend
            .and_then(|backend| elements.get(&backend))
            .and_then(Element::sensitive);
        node.href = node
            .backend
            .and_then(|backend| elements.get(&backend))
            .and_then(|element| element.attribute("href"))
            .map(str::to_owned);
        if node.sensitive.is_some() {
            // A field's value is the secret; its label isn't.
            node.value = None;
        }
        let Some(backend) = node.backend.filter(|_| should_ref) else {
            continue;
        };
        let id = refs.assign(tab, loader, backend, role, &node.name, node.sensitive);
        node.has_ref = true;
        node.ref_id = Some(id);
    }
    let mut lines = Vec::new();
    let mut visited = vec![false; tree.len()];
    for &root in &roots {
        render_tree(&tree, root, &mut visited, &mut lines, options);
    }
    finish(lines, options)
}

fn render_tree(
    tree: &[TreeNode],
    root: usize,
    visited: &mut [bool],
    lines: &mut Vec<Line>,
    options: SnapshotOptions,
) {
    let mut stack = vec![(root, 0usize)];
    while let Some((at, indent)) = stack.pop() {
        if at >= tree.len() || visited[at] || indent > MAX_TREE_DEPTH {
            continue;
        }
        visited[at] = true;
        let node = &tree[at];
        let pass_through = node.role.is_empty()
            || (node.role == "generic" && !node.has_ref && node.children.len() <= 1)
            || (node.role == "StaticText" && normalize_name(&node.name).trim().is_empty())
            || node.role == "RootWebArea"
            || node.role == "WebArea"
            || (options.interactive_only
                && !(node.has_ref && (actionable(&node.role) || node.clickable.is_some())));
        if pass_through {
            for &child in node.children.iter().rev() {
                stack.push((child, indent));
            }
            continue;
        }
        let mut line = format!("- {}", node.role);
        let name = if node.name.is_empty() {
            node.label()
        } else {
            &node.name
        };
        if !name.is_empty()
            && let Ok(quoted) = serde_json::to_string(&normalize_name(name))
        {
            line.push(' ');
            line.push_str(&quoted);
        }
        let mut attributes = Vec::new();
        if let Some(level) = node.level {
            attributes.push(format!("level={level}"));
        }
        if let Some(checked) = &node.checked {
            attributes.push(format!("checked={checked}"));
        }
        if let Some(expanded) = node.expanded {
            attributes.push(format!("expanded={expanded}"));
        }
        if node.selected == Some(true) {
            attributes.push("selected".to_owned());
        }
        if node.disabled == Some(true) {
            attributes.push("disabled".to_owned());
        }
        if node.required == Some(true) {
            attributes.push("required".to_owned());
        }
        if let Some(sensitive) = node.sensitive {
            attributes.push(format!("{} field, hidden", sensitive.word()));
        }
        if let Some(id) = &node.ref_id {
            attributes.push(format!("ref={id}"));
        }
        if !attributes.is_empty() {
            line.push_str(&format!(" [{}]", attributes.join(", ")));
        }
        if node.clickable.is_some() && node.name.is_empty() {
            line.push_str(" clickable");
        }
        if let Some(value) = &node.value
            && !value.is_empty()
            && *value != node.name
        {
            line.push_str(&format!(": {value}"));
        }
        lines.push(Line {
            indent,
            text: line,
            role: node.role.clone(),
            reference: node.ref_id.as_ref().map(|id| SnapshotRef {
                id: id.clone(),
                role: node.role.clone(),
                name: name.to_owned(),
                sensitive: node.sensitive,
                href: node.href.clone(),
            }),
        });
        // A sensitive field's own children hold its value.
        if node.sensitive.is_some() {
            continue;
        }
        for &child in node.children.iter().rev() {
            stack.push((child, indent + 1));
        }
    }
}

/// The lines as text, cut at the cap with a line that says what it left
/// out, and the references the text shows.
fn finish(lines: Vec<Line>, options: SnapshotOptions) -> Rendered {
    let cap = options.max_chars.unwrap_or(MAX_SNAPSHOT_CHARS);
    let mut text = String::new();
    let mut refs = Vec::new();
    let mut kept = 0;
    for line in &lines {
        let length = line.indent * 2 + line.text.len() + 1;
        if text.len() + length > cap {
            break;
        }
        text.push_str(&"  ".repeat(line.indent));
        text.push_str(&line.text);
        text.push('\n');
        if let Some(reference) = &line.reference {
            refs.push(reference.clone());
        }
        kept += 1;
    }
    let left_out = lines.len() - kept;
    if left_out > 0 {
        let mut roles: HashMap<&str, usize> = HashMap::new();
        for line in &lines[kept..] {
            if line.reference.is_some() && actionable(&line.role) {
                *roles.entry(line.role.as_str()).or_default() += 1;
            }
        }
        let mut counted: Vec<(&str, usize)> = roles.into_iter().collect();
        counted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let among: Vec<String> = counted
            .iter()
            .take(4)
            .map(|(role, count)| format!("{count} {role}"))
            .collect();
        let among = if among.is_empty() {
            String::new()
        } else {
            format!(", among them {}", among.join(", "))
        };
        text.push_str(&format!(
            "[The snapshot stops here. It left out {left_out} more lines{among}. Take one with \
             interactive_only, or scroll and take another.]\n"
        ));
    }
    let text = text.trim_end().to_owned();
    let text = if text.is_empty() {
        if options.interactive_only {
            "(no elements to act on)".to_owned()
        } else {
            "(empty page)".to_owned()
        }
    } else {
        text
    };
    Rendered {
        text,
        refs,
        left_out,
    }
}

/// Finds elements a page made clickable or editable without giving them
/// a role, as agent-browser's cursor scan does: `cursor: pointer` not
/// inherited from a parent, an `onclick`, a `tabindex` or
/// `contenteditable`. It returns the elements in an array the caller
/// reads object IDs from, and their kinds and texts as `infos`.
pub(crate) const CLICKABLE_SCAN: &str = r#"(function() {
    var infos = [];
    var els = [];
    var result = { infos: infos, els: els };
    if (!document.body) return result;
    var interactiveRoles = {
        'button':1, 'link':1, 'textbox':1, 'checkbox':1, 'radio':1, 'combobox':1, 'listbox':1,
        'menuitem':1, 'menuitemcheckbox':1, 'menuitemradio':1, 'option':1, 'searchbox':1,
        'slider':1, 'spinbutton':1, 'switch':1, 'tab':1, 'treeitem':1
    };
    var nativeTags = { 'a':1, 'button':1, 'input':1, 'select':1, 'textarea':1, 'details':1, 'summary':1 };
    function scan(root) {
        var all = root.querySelectorAll('*');
        for (var i = 0; i < all.length && els.length < 500; i++) {
            var el = all[i];
            if (el.shadowRoot) scan(el.shadowRoot);
            if (el.closest('[hidden], [aria-hidden="true"]')) continue;
            var tag = el.tagName.toLowerCase();
            var role = (el.getAttribute('role') || '').trim().toLowerCase();
            if (role && interactiveRoles[role]) continue;
            if (nativeTags[tag]) continue;
            var style = getComputedStyle(el);
            var pointer = style.cursor === 'pointer';
            var onclick = el.hasAttribute('onclick') || el.onclick !== null;
            var tabindex = el.getAttribute('tabindex');
            var focusable = tabindex !== null && tabindex !== '-1';
            var ce = el.getAttribute('contenteditable');
            var editable = ce === '' || ce === 'true';
            if (!pointer && !onclick && !focusable && !editable) continue;
            if (pointer && !onclick && !focusable && !editable) {
                var parent = el.parentElement || (el.parentNode && el.parentNode.host);
                if (parent && getComputedStyle(parent).cursor === 'pointer') continue;
            }
            var rect = el.getBoundingClientRect();
            if (rect.width === 0 || rect.height === 0) continue;
            els.push(el);
            infos.push({
                kind: (pointer || onclick) ? 'clickable' : (editable ? 'editable' : 'focusable'),
                text: (el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 100)
            });
        }
    }
    scan(document.body);
    return result;
})()"#;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str, role: &str, name: &str, backend: i64, children: &[&str]) -> Value {
        json!({
            "nodeId": id,
            "role": {"type": "role", "value": role},
            "name": {"type": "computedString", "value": name},
            "backendDOMNodeId": backend,
            "childIds": children,
        })
    }

    fn input(backend: i64, attributes: &[(&str, &str)]) -> (i64, Element) {
        (
            backend,
            Element {
                tag: "input".into(),
                attributes: attributes
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
            },
        )
    }

    fn tree() -> Vec<AxNode> {
        let mut password = node("4", "textbox", "Password", 14, &["5"]);
        password["value"] = json!({"type": "string", "value": "hunter2"});
        let mut card = node("6", "textbox", "Card number", 16, &[]);
        card["value"] = json!({"type": "string", "value": "4242424242424242"});
        let mut email = node("7", "textbox", "Email", 17, &[]);
        email["value"] = json!({"type": "string", "value": "ada@example.com"});
        ax_nodes(&json!({"nodes": [
            node("1", "RootWebArea", "Shop", 11, &["2", "3", "4", "6", "7", "8"]),
            node("2", "heading", "Checkout", 12, &[]),
            node("3", "button", "Pay", 13, &[]),
            password,
            node("5", "StaticText", "hunter2", 15, &[]),
            card,
            email,
            node("8", "StaticText", "Thanks", 18, &[]),
        ]}))
    }

    #[test]
    fn sensitive_values_stay_out() {
        let elements: HashMap<i64, Element> = [
            input(14, &[("type", "password")]),
            input(16, &[("autocomplete", "cc-number")]),
            input(17, &[("type", "email")]),
        ]
        .into_iter()
        .collect();
        let mut refs = RefMap::default();
        let rendered = render(
            &tree(),
            &elements,
            &[],
            &mut refs,
            TabId(1),
            "L1",
            SnapshotOptions::default(),
        );
        assert!(!rendered.text.contains("hunter2"), "{}", rendered.text);
        assert!(!rendered.text.contains("4242"), "{}", rendered.text);
        assert!(rendered.text.contains("ada@example.com"));
        assert!(
            rendered
                .text
                .contains("- textbox \"Password\" [password field, hidden, ref=e3]"),
            "{}",
            rendered.text
        );
        let card = rendered
            .refs
            .iter()
            .find(|reference| reference.name == "Card number")
            .unwrap();
        assert_eq!(card.sensitive, Some(Sensitive::Card));
    }

    #[test]
    fn references_last_for_the_document() {
        let mut refs = RefMap::default();
        let elements = HashMap::new();
        let options = SnapshotOptions::default();
        let first = render(&tree(), &elements, &[], &mut refs, TabId(1), "L1", options);
        let again = render(&tree(), &elements, &[], &mut refs, TabId(1), "L1", options);
        assert_eq!(first.refs, again.refs);
        assert_eq!(refs.get("e2").unwrap().name, "Pay");
        let next = render(&tree(), &elements, &[], &mut refs, TabId(1), "L2", options);
        assert_ne!(first.refs[0].id, next.refs[0].id);
        assert_eq!(refs.get("e2"), Err(RefProblem::Stale));
        assert_eq!(refs.get("e999"), Err(RefProblem::Unknown));
        assert_eq!(refs.get("@e6").unwrap().name, "Checkout");
    }

    #[test]
    fn interactive_only_keeps_what_the_model_acts_on() {
        let mut refs = RefMap::default();
        let rendered = render(
            &tree(),
            &HashMap::new(),
            &[],
            &mut refs,
            TabId(1),
            "L1",
            SnapshotOptions {
                interactive_only: true,
                max_chars: None,
            },
        );
        assert!(!rendered.text.contains("heading"), "{}", rendered.text);
        assert!(!rendered.text.contains("Thanks"), "{}", rendered.text);
        assert!(rendered.text.contains("button \"Pay\""));
    }

    #[test]
    fn the_cap_says_what_it_left_out() {
        let mut nodes = vec![node(
            "root",
            "RootWebArea",
            "Long",
            1,
            &(0..3000)
                .map(|n| format!("n{n}"))
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        )];
        for n in 0..3000 {
            nodes.push(node(
                &format!("n{n}"),
                "link",
                &format!("Story {n}"),
                10 + n,
                &[],
            ));
        }
        let nodes = ax_nodes(&json!({ "nodes": nodes }));
        let mut refs = RefMap::default();
        let rendered = render(
            &nodes,
            &HashMap::new(),
            &[],
            &mut refs,
            TabId(1),
            "L1",
            SnapshotOptions {
                interactive_only: false,
                max_chars: Some(2_000),
            },
        );
        assert!(rendered.text.len() < 2_400, "{}", rendered.text.len());
        assert!(rendered.left_out > 2_900);
        assert!(rendered.text.contains("among them"), "{}", rendered.text);
        assert!(rendered.text.contains(" link"), "{}", rendered.text);
    }

    #[test]
    fn fields_named_for_secrets_count_as_sensitive() {
        let field = |attributes: &[(&str, &str)]| input(0, attributes).1.sensitive();
        assert_eq!(field(&[("name", "cardCvc")]), Some(Sensitive::Card));
        assert_eq!(field(&[("id", "card-number")]), Some(Sensitive::Card));
        assert_eq!(field(&[("name", "otp")]), Some(Sensitive::OneTimeCode));
        assert_eq!(
            field(&[("autocomplete", "one-time-code")]),
            Some(Sensitive::OneTimeCode)
        );
        assert_eq!(field(&[("data-sensitive", "")]), Some(Sensitive::Marked));
        assert_eq!(field(&[("name", "footprint")]), None);
        assert_eq!(field(&[("name", "email")]), None);
        assert_eq!(field(&[("type", "checkbox"), ("name", "password")]), None);
    }

    #[test]
    fn references_parse_in_each_form() {
        assert_eq!(parse_ref("e12").as_deref(), Some("e12"));
        assert_eq!(parse_ref("@e3").as_deref(), Some("e3"));
        assert_eq!(parse_ref("ref=e4").as_deref(), Some("e4"));
        assert_eq!(parse_ref("e"), None);
        assert_eq!(parse_ref("button"), None);
    }
}
