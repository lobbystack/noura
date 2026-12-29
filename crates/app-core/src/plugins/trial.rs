//! Tries a plugin the AI built before it installs: Noura starts it on an
//! empty workspace in a temporary folder, does what the AI says a person
//! would do there, and says what each page shows, or what went wrong.
//!
//! The trial never sees the open workspace. It has no AI, speech, shortcuts or
//! paste, shows no notification, runs no other plugin's commands, and opens
//! nothing. The plugin reaches the hosts its manifest lists, so a trial runs
//! only once the install itself is allowed.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::HostRequests;
use plugin_host::{
    Candidate, Check, DeviceClock, DeviceLocale, Event, Field, Naming, Notification,
    NotificationService, ObjectTypes, PluginError, PluginHost, RunningPlugin, ServiceError,
    Services, Submission, Surface, Target, Value, View, ViewKind, ViewNode,
};
use serde::Deserialize;

use super::{
    Opening,
    built::approvable,
    config::PluginSettings,
    navigation::{Navigator, Openings},
    reader::WorkspaceReader,
    worker::NEEDS_NEWER_NOURA,
};
use crate::{Workspace, WorkspaceService, plugin_objects::ObjectStore, session::WindowKey};

/// The most things one trial does.
pub(crate) const MOST_ACTIONS: usize = 20;

/// The most characters of what the pages show that the AI reads.
const MOST_SHOWN: usize = 4_000;

/// How long a trial may take, waits for the network included.
const TIME: Duration = Duration::from_secs(90);

/// One thing a person would do on a page.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Action {
    #[serde(rename = "do")]
    kind: Kind,
    /// The label or the node ID of what to use.
    on: String,
    /// What to type or choose.
    #[serde(default)]
    text: Option<String>,
    /// What to fill in a form, by the label or ID of each input.
    #[serde(default)]
    fields: BTreeMap<String, serde_json::Value>,
    /// The page, when it isn't the first.
    #[serde(default)]
    page: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Type in a box or a field, then press Return.
    Type,
    /// Press a button or choose a menu item.
    Press,
    /// Check or uncheck an item.
    Check,
    /// Fill in and submit a form.
    Submit,
    /// Choose an option of a picker or a choice input.
    Choose,
    /// Open an item, a row, a card or an entry.
    Open,
}

/// What a trial runs a build with, taken from the plugins service.
pub(super) struct Bench {
    pub(super) host: Arc<PluginHost>,
    pub(super) network: Arc<HostRequests>,
    pub(super) clock: Option<Arc<dyn DeviceClock>>,
    pub(super) locale: Option<Arc<dyn DeviceLocale>>,
}

/// What the pages showed once everything was done.
pub(crate) struct Tried {
    pub(crate) shows: String,
    /// What did nothing that shows, which may be fine, as for Refresh.
    pub(crate) unchanged: Vec<String>,
    /// Whether the plugin sent a request, so `shows` may hold what a site
    /// answered.
    pub(crate) online: bool,
}

/// Why a trial failed, for the AI.
pub(crate) struct Failed {
    pub(crate) message: String,
    /// The page just before, or an empty text when none drew.
    pub(crate) showed: String,
    /// Whether the plugin sent a request, as in [`Tried::online`].
    pub(crate) online: bool,
}

impl Failed {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            showed: String::new(),
            online: false,
        }
    }
}

type Pages = BTreeMap<String, ViewNode>;

/// Takes a trial's notifications and shows none.
struct Unseen;

impl NotificationService for Unseen {
    fn notify(&self, _: Notification) -> Result<(), ServiceError> {
        Ok(())
    }

    fn notify_after(&self, _: Notification, _: Duration) -> Result<(), ServiceError> {
        Ok(())
    }

    fn withdraw(&self, _: &str) -> Result<(), ServiceError> {
        Ok(())
    }
}

struct Trial {
    plugin: RunningPlugin,
    surfaces: Vec<Surface>,
    titles: BTreeMap<String, String>,
    navigator: Arc<Navigator>,
    openings: Openings,
    workspace: Arc<Workspace>,
    started: Instant,
}

impl Bench {
    /// Try `candidate` in a new temporary workspace, doing `actions`. It
    /// ends before the next action once `refusal` gives a reason to.
    pub(super) fn run(
        &self,
        candidate: &Candidate,
        actions: &[Action],
        refusal: &dyn Fn() -> Option<String>,
    ) -> Result<Tried, Failed> {
        let folder = tempfile::Builder::new()
            .prefix("noura-plugin-trial-")
            .tempdir()
            .map_err(|error| {
                tracing::warn!(%error, "a plugin's trial has no folder");
                Failed::new("Noura couldn't make a folder to try the plugin in.")
            })?;
        let app_data = folder.path().join("app");
        let network = Arc::new(self.network.watched());
        let mut result = self
            .start(candidate, folder.path(), &app_data, network.clone())
            .and_then(|trial| trial.go(actions, refusal));
        match &mut result {
            Ok(tried) => tried.online = network.used(),
            Err(failed) => failed.online = network.used(),
        }
        if let Err(error) = folder.close() {
            tracing::warn!(%error, "a plugin's trial folder stayed");
        }
        result
    }

    fn start(
        &self,
        candidate: &Candidate,
        folder: &Path,
        app_data: &Path,
        network: Arc<HostRequests>,
    ) -> Result<Trial, Failed> {
        let id = &candidate.manifest().id;
        let workspace = WorkspaceService::new(app_data)
            .create(&folder.join("Trial"))
            .map(Arc::new)
            .map_err(|error| Failed::new(error.message))?;
        let types = ObjectTypes::new();
        let openings = Openings::default();
        let navigator = Arc::new(Navigator::new(id, openings.clone()));
        let services = Services {
            workspace: Some(Arc::new(WorkspaceReader(
                workspace.clone(),
                id.clone(),
                #[cfg(feature = "test-hooks")]
                Arc::default(),
            ))),
            objects: Some(Arc::new(ObjectStore::new(
                id,
                workspace.clone(),
                types.clone(),
            ))),
            types: types.clone(),
            network: Some(network),
            clock: self.clock.clone(),
            locale: self.locale.clone(),
            navigation: Some(navigator.clone()),
            notifications: Some(Arc::new(Unseen)),
            opens_own_hosts_only: true,
            config: Some(Arc::new(PluginSettings::new(
                id,
                workspace.clone(),
                app_data,
            ))),
            ..Services::default()
        };
        let approved = approvable(&candidate.manifest().capabilities);
        let plugin = self.host.trial(candidate, &approved, services);
        match plugin.register_object_types() {
            Ok(registered) => {
                if let Some((name, error)) = registered
                    .into_iter()
                    .find_map(|(name, result)| result.err().map(|error| (name, error)))
                {
                    return Err(Failed::new(format!(
                        "Noura didn't add the type {name}: {error}"
                    )));
                }
                workspace
                    .engine()
                    .remember_reference_types(&types.schemas());
            }
            Err(PluginError::CapabilityNotDeclared { .. } | PluginError::NotExported { .. }) => {}
            Err(error) => {
                return Err(Failed::new(format!(
                    "Listing its object types failed: {}",
                    said(&error)
                )));
            }
        }
        let mut surfaces = Vec::new();
        let mut titles = BTreeMap::new();
        for page in listed("pages", plugin.pages())? {
            titles.insert(page.id.clone(), page.title);
            surfaces.push(Surface::Page(page.id));
        }
        for section in listed("sections", plugin.inbox_sections())? {
            surfaces.push(Surface::InboxSection(section.id));
        }
        if listed(
            "page of settings",
            plugin
                .settings_page()
                .map(|page| page.into_iter().collect()),
        )?
        .first()
        .is_some_and(|title: &String| !title.is_empty())
        {
            surfaces.push(Surface::Settings);
        }
        Ok(Trial {
            plugin,
            surfaces,
            titles,
            navigator,
            openings,
            workspace,
            started: Instant::now(),
        })
    }
}

/// What the plugin listed, or nothing when it has none.
fn listed<T>(what: &str, result: Result<Vec<T>, PluginError>) -> Result<Vec<T>, Failed> {
    match result {
        Ok(items) => Ok(items),
        Err(PluginError::CapabilityNotDeclared { .. } | PluginError::NotExported { .. }) => {
            Ok(Vec::new())
        }
        Err(error) => Err(Failed::new(format!(
            "Listing its {what} failed: {}",
            said(&error)
        ))),
    }
}

/// An error in the plugin's own words, or the first line of the host's.
fn said(error: &PluginError) -> String {
    match error {
        PluginError::Reported(message) => message.clone(),
        PluginError::Call(_) | PluginError::Instantiate(_) => {
            "It stopped without saying why.".to_owned()
        }
        PluginError::NeedsNewerNoura(_) => NEEDS_NEWER_NOURA.to_owned(),
        other => other.to_string(),
    }
}

impl Trial {
    fn go(self, actions: &[Action], refusal: &dyn Fn() -> Option<String>) -> Result<Tried, Failed> {
        let mut pages = self
            .draw()
            .map_err(|problem| Failed::new(format!("Before anything was done, {problem}")))?;
        let mut unchanged = Vec::new();
        if actions.is_empty() && pages.values().any(has_control) {
            return Err(Failed {
                message: "It draws, but nothing on it was tried. Pass `actions` that use it as a \
                          person would: add something, tick or press what it adds, and load its \
                          data."
                    .to_owned(),
                showed: self.outline(&pages),
                online: false,
            });
        }
        for (index, action) in actions.iter().enumerate() {
            let what = format!("Action {} ({})", index + 1, action.words());
            let failed = |message: String| Failed {
                message,
                showed: self.outline(&pages),
                online: false,
            };
            if let Some(refusal) = refusal() {
                return Err(Failed::new(refusal));
            }
            if self.started.elapsed() > TIME {
                return Err(failed(format!(
                    "{what} never ran: the trial took too long."
                )));
            }
            let (page, event) = self
                .event(&pages, action)
                .map_err(|problem| failed(format!("{what} can't be done. {problem}")))?;
            self.navigator.set_origin(Some(WindowKey::LAST_USED));
            let handled = self
                .plugin
                .handle_surface_event(&Surface::Page(page), &event);
            self.navigator.set_origin(None);
            handled.map_err(|error| failed(format!("{what} failed: {}", said(&error))))?;
            self.trash();
            let after = self
                .draw()
                .map_err(|problem| failed(format!("After {what}, {problem}")))?;
            if self.outline(&after) == self.outline(&pages) {
                unchanged.push(what);
            }
            pages = after;
        }
        Ok(Tried {
            shows: self.outline(&pages),
            unchanged,
            online: false,
        })
    }

    /// Every page as it draws now, or which one fails and why.
    fn draw(&self) -> Result<Pages, String> {
        let mut pages = Pages::new();
        for (surface, drawn) in self
            .surfaces
            .iter()
            .zip(self.plugin.render_surfaces(&self.surfaces))
        {
            let name = match surface {
                Surface::Page(id) | Surface::Sidebar(id) => format!("the page {id}"),
                Surface::InboxSection(id) => format!("the Inbox section {id}"),
                Surface::Settings => "the settings page".to_owned(),
            };
            let view = drawn
                .map_err(|error| format!("{name} fails to draw: {}", said(&error)))
                .and_then(|drawn| {
                    View::from_drawn(drawn).map_err(|error| format!("{name} can't show: {error}"))
                })?;
            if let Surface::Page(id) = surface {
                pages.insert(id.clone(), view.root().clone());
            }
        }
        Ok(pages)
    }

    /// Move what the plugin asked to trash, as Noura does after an event.
    fn trash(&self) {
        let asked = std::mem::take(
            &mut *self
                .openings
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        for (_, opening) in asked {
            if let Opening::Trash(id) = opening
                && let Ok(object) = self.workspace.engine().read_object(&id)
                && let Err(error) = self.workspace.trash(&object.relative_path)
            {
                tracing::warn!(code = %error.code, "a trial's object stayed");
            }
        }
    }

    /// The page and the event that `action` makes there, or why nobody
    /// could do it.
    fn event(&self, pages: &Pages, action: &Action) -> Result<(String, Event), String> {
        let id = match &action.page {
            Some(page) => self
                .titles
                .iter()
                .find(|(id, title)| *id == page || title.eq_ignore_ascii_case(page))
                .map(|(id, _)| id.clone())
                .ok_or_else(|| format!("There's no page {page}."))?,
            None => self
                .surfaces
                .iter()
                .find_map(|surface| match surface {
                    Surface::Page(id) => Some(id.clone()),
                    _ => None,
                })
                .ok_or("The plugin has no page.")?,
        };
        let root = pages.get(&id).ok_or("That page didn't draw.")?;
        let mut found = Vec::new();
        find(root, None, &mut |node, parent| {
            if fits(action.kind, node) {
                found.push((node, parent));
            }
        });
        let named = |by: &dyn Fn(&ViewNode) -> bool| found.iter().find(|(node, _)| by(node));
        let on = action.on.trim();
        let (node, parent) = named(&|node| node.id == on)
            .or_else(|| named(&|node| label(node).is_some_and(|label| label == on)))
            .or_else(|| {
                named(&|node| {
                    label(node).is_some_and(|label| label.to_lowercase() == on.to_lowercase())
                })
            })
            .ok_or_else(|| {
                let known: Vec<String> = found
                    .iter()
                    .filter_map(|(node, _)| label(node))
                    .take(20)
                    .map(|label| format!("\"{label}\""))
                    .collect();
                if known.is_empty() {
                    format!("The page has nothing to {}.", action.kind.verb())
                } else {
                    format!(
                        "The page has these to {}: {}.",
                        action.kind.verb(),
                        known.join(", ")
                    )
                }
            })?;
        Ok((id, action.on_node(node, *parent)?))
    }

    fn outline(&self, pages: &Pages) -> String {
        let mut text = String::new();
        for (id, root) in pages {
            let title = self.titles.get(id).unwrap_or(id);
            let _ = writeln!(text, "Page \"{title}\"");
            for child in &root.children {
                write_node(&mut text, child, 1);
            }
        }
        if text.chars().count() > MOST_SHOWN {
            text = text.chars().take(MOST_SHOWN).collect();
            text.push_str("\n…");
        }
        text
    }
}

/// Call `each` with every node under `node` and the node that holds it.
fn find<'a>(
    node: &'a ViewNode,
    parent: Option<&'a ViewNode>,
    each: &mut impl FnMut(&'a ViewNode, Option<&'a ViewNode>),
) {
    each(node, parent);
    for child in &node.children {
        find(child, Some(node), each);
    }
}

/// Whether a person can do more than read `root`.
fn has_control(root: &ViewNode) -> bool {
    let mut found = false;
    find(root, None, &mut |node, _| {
        found |= [
            Kind::Type,
            Kind::Press,
            Kind::Check,
            Kind::Submit,
            Kind::Choose,
        ]
        .into_iter()
        .any(|kind| fits(kind, node));
    });
    found
}

/// Whether a person can do `kind` on `node`.
fn fits(kind: Kind, node: &ViewNode) -> bool {
    match kind {
        Kind::Type => match &node.kind {
            ViewKind::Editable { .. }
            | ViewKind::NameField { .. }
            | ViewKind::DatePicker { .. } => true,
            ViewKind::Input { value, .. } => !matches!(value, Value::Choice(_)),
            _ => false,
        },
        Kind::Press => matches!(
            node.kind,
            ViewKind::Button { .. } | ViewKind::MenuItem { .. }
        ),
        Kind::Check => match &node.kind {
            ViewKind::Item { checked, .. } => checked.is_some(),
            ViewKind::Input { value, .. } => matches!(value, Value::Checkbox(_)),
            _ => false,
        },
        Kind::Submit => matches!(node.kind, ViewKind::Form { .. }),
        Kind::Choose => match &node.kind {
            ViewKind::Picker { .. } | ViewKind::GroupedPicker { .. } => true,
            ViewKind::Input { value, .. } => matches!(value, Value::Choice(_)),
            _ => false,
        },
        Kind::Open => matches!(
            node.kind,
            ViewKind::Item { .. }
                | ViewKind::Row { .. }
                | ViewKind::Card { .. }
                | ViewKind::Entry { .. }
                | ViewKind::LinkRow { .. }
        ),
    }
}

/// The words a person sees on `node`.
fn label(node: &ViewNode) -> Option<&str> {
    match &node.kind {
        ViewKind::Button { label }
        | ViewKind::MenuItem { label, .. }
        | ViewKind::Item { label, .. }
        | ViewKind::Form { label, .. }
        | ViewKind::Input { label, .. }
        | ViewKind::NameField { label, .. }
        | ViewKind::Editable { label, .. }
        | ViewKind::DatePicker { label, .. }
        | ViewKind::Picker { label, .. }
        | ViewKind::GroupedPicker { label, .. }
        | ViewKind::Card { label, .. } => Some(label),
        ViewKind::Entry { title, .. } | ViewKind::LinkRow { title, .. } => Some(title),
        ViewKind::Row { cells } => cells.first().map(String::as_str),
        _ => None,
    }
}

impl Kind {
    fn verb(self) -> &'static str {
        match self {
            Self::Type => "type in",
            Self::Press => "press",
            Self::Check => "check",
            Self::Submit => "submit",
            Self::Choose => "choose from",
            Self::Open => "open",
        }
    }
}

impl Action {
    fn words(&self) -> String {
        match &self.text {
            Some(text) => format!("{} \"{}\": \"{text}\"", self.kind.verb(), self.on),
            None => format!("{} \"{}\"", self.kind.verb(), self.on),
        }
    }

    fn on_node(&self, node: &ViewNode, parent: Option<&ViewNode>) -> Result<Event, String> {
        let id = node.id.clone();
        let text = || {
            self.text
                .as_ref()
                .map(|text| text.trim().to_owned())
                .ok_or("Give it a `text`.")
        };
        let holder = || {
            parent
                .map(|parent| parent.id.clone())
                .ok_or("It isn't in a list.")
        };
        Ok(match (self.kind, &node.kind) {
            (_, ViewKind::Button { .. }) => {
                if node
                    .children
                    .iter()
                    .any(|child| matches!(child.kind, ViewKind::Menu { .. }))
                {
                    return Err("That button opens a menu. Press the menu item.".to_owned());
                }
                Event::Pressed(id)
            }
            (_, ViewKind::MenuItem { enabled, .. }) => {
                if !enabled {
                    return Err("That menu item is off.".to_owned());
                }
                Event::Chosen(id)
            }
            (_, ViewKind::NameField { .. }) => Event::Named(Naming {
                node: id,
                name: text()?,
            }),
            (_, ViewKind::Editable { .. }) => Event::Changed(Field {
                node: id,
                value: Value::Text(text()?),
            }),
            (_, ViewKind::DatePicker { .. }) => Event::Changed(Field {
                node: id,
                value: entered(&Value::Date(None), &[], &text()?.into())?,
            }),
            (Kind::Check, ViewKind::Item { checked, .. }) => Event::Checked(Check {
                node: holder()?,
                item: id,
                checked: !checked.unwrap_or_default(),
            }),
            (Kind::Check, ViewKind::Input { value, .. }) => Event::Changed(Field {
                node: id,
                value: Value::Checkbox(!matches!(value, Value::Checkbox(true))),
            }),
            (_, ViewKind::Input { value, choices, .. }) => {
                let choices: Vec<_> = choices
                    .iter()
                    .map(|choice| (choice.id.as_str(), choice.label.as_str()))
                    .collect();
                Event::Changed(Field {
                    node: id,
                    value: entered(value, &choices, &text()?.into())?,
                })
            }
            (_, ViewKind::Picker { options, .. }) => {
                let options: Vec<_> = options
                    .iter()
                    .map(|option| (option.id.as_str(), option.label.as_str()))
                    .collect();
                Event::Changed(Field {
                    node: id,
                    value: entered(&Value::Choice(None), &options, &text()?.into())?,
                })
            }
            (_, ViewKind::GroupedPicker { sections, .. }) => {
                let options: Vec<_> = sections
                    .iter()
                    .flat_map(|section| &section.options)
                    .map(|option| (option.id.as_str(), option.label.as_str()))
                    .collect();
                Event::Changed(Field {
                    node: id,
                    value: entered(&Value::Choice(None), &options, &text()?.into())?,
                })
            }
            (_, ViewKind::Form { required, .. }) => {
                let fields = self.filled(node, required)?;
                Event::Submitted(Submission { node: id, fields })
            }
            _ => Event::Activated(Target {
                node: holder()?,
                item: id,
            }),
        })
    }

    /// The form's inputs, with what the action fills in.
    fn filled(&self, form: &ViewNode, required: &[String]) -> Result<Vec<Field>, String> {
        let mut inputs = Vec::new();
        find(form, None, &mut |node, _| {
            if let ViewKind::Input {
                label,
                value,
                choices,
            } = &node.kind
            {
                inputs.push((node, label, value, choices));
            }
        });
        if let Some(unknown) = self.fields.keys().find(|name| {
            !inputs
                .iter()
                .any(|(node, label, ..)| node.id == **name || label == name)
        }) {
            return Err(format!("The form has no input {unknown}."));
        }
        inputs
            .into_iter()
            .map(|(node, label, value, choices)| {
                let given = self.fields.get(&node.id).or_else(|| self.fields.get(label));
                let choices: Vec<_> = choices
                    .iter()
                    .map(|choice| (choice.id.as_str(), choice.label.as_str()))
                    .collect();
                let value = match given {
                    Some(given) => entered(value, &choices, given)?,
                    None => value.clone(),
                };
                let empty = matches!(&value, Value::Text(text) | Value::Multiline(text) if text.trim().is_empty());
                if empty && required.contains(&node.id) {
                    return Err(format!("The form needs {label} first."));
                }
                Ok(Field {
                    node: node.id.clone(),
                    value,
                })
            })
            .collect()
    }
}

/// What a person who enters `given` in an input that holds `kind` makes.
fn entered(
    kind: &Value,
    choices: &[(&str, &str)],
    given: &serde_json::Value,
) -> Result<Value, String> {
    let text = match given {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    Ok(match kind {
        Value::Text(_) => Value::Text(text),
        Value::Multiline(_) => Value::Multiline(text),
        Value::Checkbox(_) => Value::Checkbox(text == "true"),
        Value::Choice(_) => Value::Choice(Some(
            choices
                .iter()
                .find(|(id, label)| *id == text || *label == text)
                .map(|(id, _)| (*id).to_owned())
                .ok_or_else(|| {
                    let known: Vec<&str> = choices.iter().map(|(_, label)| *label).collect();
                    format!("There's no option {text}, only {}.", known.join(", "))
                })?,
        )),
        Value::Date(_) if workspace_format::is_civil_date(&text) => Value::Date(Some(text)),
        Value::Date(_) => return Err("A date is written as YYYY-MM-DD.".to_owned()),
        Value::DateTime(_) if workspace_format::is_instant(&text) => Value::DateTime(Some(text)),
        Value::DateTime(_) => {
            return Err("A date and time is written as 2026-10-21T09:30:00-04:00.".to_owned());
        }
    })
}

/// `node` and what it holds, a line each, as a person would read them.
fn write_node(text: &mut String, node: &ViewNode, depth: usize) {
    let mut line = match &node.kind {
        ViewKind::Text(words) | ViewKind::Markdown(words) => words.clone(),
        ViewKind::Heading {
            text: words,
            detail,
            ..
        } => format!("Heading \"{words}\"{}", after(detail.as_deref())),
        ViewKind::Empty { title, detail, .. } => {
            format!("Empty \"{title}\"{}", after(detail.as_deref()))
        }
        ViewKind::Section { title, count, .. } => match count {
            Some(count) => format!("Section \"{title}\" ({count})"),
            None => format!("Section \"{title}\""),
        },
        ViewKind::Item {
            label,
            detail,
            checked,
            warning,
            status,
            ..
        } => {
            let mark = match checked {
                Some(true) => "[x] ",
                Some(false) => "[ ] ",
                None => "",
            };
            let status = status.as_ref().map(|status| status.label.as_str());
            format!(
                "Item {mark}\"{label}\"{}{}{}",
                after(detail.as_deref()),
                after(warning.as_deref()),
                after(status)
            )
        }
        ViewKind::Row { cells } => format!("Row {}", cells.join(" | ")),
        ViewKind::Table { columns, .. } => {
            let titles: Vec<&str> = columns.iter().map(|column| column.title.as_str()).collect();
            format!("Table {}", titles.join(" | "))
        }
        ViewKind::Editable { label, value, .. } | ViewKind::NameField { label, value } => {
            format!("Box \"{label}\"{}", after(Some(value.as_str())))
        }
        ViewKind::Input { label, value, .. } => format!("Input \"{label}\" {value:?}"),
        ViewKind::Card { label, detail } => format!("Card \"{label}\"{}", after(detail.as_deref())),
        ViewKind::MenuItem { label, enabled } => {
            format!(
                "Menu item \"{label}\"{}",
                if *enabled { "" } else { ", off" }
            )
        }
        // These only lay out what they hold.
        ViewKind::Panel { .. }
        | ViewKind::Column { .. }
        | ViewKind::List { .. }
        | ViewKind::Menu { .. }
        | ViewKind::Split { .. }
        | ViewKind::Separator => String::new(),
        kind => match label(node) {
            Some(label) => {
                let name = format!("{kind:?}");
                let name = name.split([' ', '(', '{']).next().unwrap_or_default();
                format!("{name} \"{label}\"")
            }
            None => format!("{kind:?}").chars().take(200).collect(),
        },
    };
    if line.contains('\n') {
        line = line.replace('\n', " / ");
    }
    let inner = if line.is_empty() {
        depth
    } else {
        let _ = writeln!(text, "{:indent$}{line}", "", indent = depth * 2);
        depth + 1
    };
    for child in &node.children {
        write_node(text, child, inner);
    }
}

fn after(detail: Option<&str>) -> String {
    detail
        .filter(|detail| !detail.is_empty())
        .map_or_else(String::new, |detail| format!(", {detail}"))
}
