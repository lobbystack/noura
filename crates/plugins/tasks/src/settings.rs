//! Tasks workspace settings (order of sidebar views and lists, and list colors)
//! plus discovery helpers for subfolder-backed lists under the tasks root folder.

use std::collections::BTreeMap;

use plugin_sdk::{
    Color, Error,
    config::{self, ConfigError, Scope},
    workspace::{self, Entry, EntryKind},
};
use serde_json::{Map, Value, json};

use crate::{menus, views::Choice};

/// The palette, in the order menus list it: each color and the name
/// settings hold. Matches the Calendar plugin's palette.
pub(crate) const PALETTE: [(Color, &str); 8] = [
    (Color::Red, "red"),
    (Color::Orange, "orange"),
    (Color::Yellow, "yellow"),
    (Color::Green, "green"),
    (Color::Blue, "blue"),
    (Color::Purple, "purple"),
    (Color::Brown, "brown"),
    (Color::Gray, "gray"),
];

/// The order new lists take colors in.
const NEW_COLORS: [Color; 8] = [
    Color::Blue,
    Color::Green,
    Color::Purple,
    Color::Orange,
    Color::Red,
    Color::Yellow,
    Color::Brown,
    Color::Gray,
];

/// Default order of the built-in sidebar views.
pub(crate) const VIEW_IDS: [&str; 4] = ["view:today", "view:week", "view:all", "view:completed"];

/// Node IDs for the My lists sidebar controls.
pub(crate) const MY_LISTS: &str = "my-lists";
pub(crate) const NEW_LIST: &str = "new-list";
pub(crate) const NEW_LIST_NAME: &str = "new-list-name";
/// The name field of the list you rename, before the list's name.
pub(crate) const RENAME_LIST_NAME: &str = "rename-list-name:";
pub(crate) const RENAME_LIST_ITEM: &str = "list-rename:";
pub(crate) const DEFAULT_LIST_ITEM: &str = "list-default:";
pub(crate) const DELETE_LIST_ITEM: &str = "list-delete:";
/// A color item is `list-color:<color>:<list-name>`.
pub(crate) const COLOR_LIST_ITEM: &str = "list-color:";

/// The color matching a stored name, such as `blue`.
pub(crate) fn color_named(name: &str) -> Option<Color> {
    PALETTE
        .iter()
        .find(|(_, id)| *id == name)
        .map(|(color, _)| *color)
}

/// The stored name for `color`.
pub(crate) fn color_id(color: Color) -> &'static str {
    PALETTE
        .iter()
        .find(|(known, _)| *known == color)
        .map_or("blue", |(_, id)| id)
}

/// The workspace's tasks root folder (`Tasks`, `Tâches`, `Tareas`, or an
/// existing variant with any casing). Reuses an existing folder so switching
/// languages never creates a duplicate root folder.
pub(crate) fn root_folder(entries: &[Entry]) -> String {
    let preferred = plugin_sdk::locale::lang().pick("Tasks", "Tâches", "Tareas");
    find_localized_folder(entries, preferred, &["Tasks", "Tâches", "Tareas"])
}

fn find_localized_folder(entries: &[Entry], preferred: &str, known: &[&str]) -> String {
    let top_folders: Vec<&str> = entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Folder && !entry.path.contains('/'))
        .map(|entry| entry.path.as_str())
        .collect();
    if let Some(found) = matching_folder(&top_folders, preferred) {
        return found.to_owned();
    }
    for name in known {
        if let Some(found) = matching_folder(&top_folders, name) {
            return found.to_owned();
        }
    }
    preferred.to_owned()
}

fn matching_folder<'a>(folders: &[&'a str], wanted: &str) -> Option<&'a str> {
    let wanted_lower = wanted.to_lowercase();
    let mut matches: Vec<&str> = folders
        .iter()
        .copied()
        .filter(|name| name.to_lowercase() == wanted_lower)
        .collect();
    matches.sort();
    matches.first().copied()
}

/// Direct subfolder names under `root`, sorted without case.
pub(crate) fn list_names(entries: &[Entry], root: &str) -> Vec<String> {
    let prefix = format!("{root}/");
    let mut names: Vec<String> = entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Folder)
        .filter_map(|entry| {
            let rest = strip_prefix_ascii_case(&entry.path, &prefix)?;
            (!rest.is_empty() && !rest.contains('/')).then(|| rest.to_owned())
        })
        .collect();
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b)));
    names.dedup();
    names
}

/// Read the workspace's entries once for tasks root and list discovery.
pub(crate) fn discover_lists() -> (String, Vec<String>) {
    let entries: Vec<Entry> = workspace::list_entries()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    let root = root_folder(&entries);
    let lists = list_names(&entries, &root);
    (root, lists)
}

/// Target workspace path for a new task created from `choice` (using the
/// selected list, or the default list when creating outside a list). Returns
/// `None` when the workspace has no lists yet.
pub(crate) fn target_path_for_new_task(choice: &Choice, title: &str) -> Option<String> {
    let entries: Vec<Entry> = workspace::list_entries()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    let root = root_folder(&entries);
    let live = list_names(&entries, &root);
    let settings = Settings::read();
    let ordered = settings.ordered_lists(&live);
    let list = match choice {
        Choice::List(list) => list.as_str(),
        _ => settings.default_list(&ordered)?,
    };
    Some(unique_task_path(&entries, &root, list, title))
}

/// Target workspace path for a new task created outside the Tasks page (for
/// example Inbox Due today or plugin commands). Returns `None` when no list
/// exists yet.
pub(crate) fn default_task_path(title: &str) -> Option<String> {
    target_path_for_new_task(&Choice::Today, title)
}

/// Target workspace path for a new task that comes from the file at
/// `source`. A task from a file in a restricted folder goes in that folder
/// too, in its `Tasks` folder unless the default list is in there already:
/// anywhere else, people who can't read the file could read the task. When
/// Noura can't tell, there is no path to use.
pub(crate) fn task_path_from(source: &str, title: &str) -> Result<Option<String>, Error> {
    let default = default_task_path(title);
    let Some(folder) = workspace::restricted_folder(source)? else {
        return Ok(default);
    };
    if let Some(path) = &default
        && workspace::restricted_folder(path)?.as_ref() == Some(&folder)
    {
        return Ok(default);
    }
    let entries: Vec<Entry> = workspace::list_entries()?.into_iter().flatten().collect();
    let preferred = plugin_sdk::locale::lang().pick("Tasks", "Tâches", "Tareas");
    let children = list_names(&entries, &folder);
    let tasks = children
        .iter()
        .find(|name| name.to_lowercase() == preferred.to_lowercase())
        .or_else(|| {
            ["Tasks", "Tâches", "Tareas"].iter().find_map(|known| {
                children
                    .iter()
                    .find(|name| name.to_lowercase() == known.to_lowercase())
            })
        })
        .cloned()
        .unwrap_or_else(|| preferred.to_owned());
    Ok(Some(unique_task_path(&entries, &folder, &tasks, title)))
}

fn unique_task_path(entries: &[Entry], root: &str, list: &str, title: &str) -> String {
    let stem = safe_file_stem(title);
    for n in 0.. {
        let candidate_stem = if n == 0 {
            stem.clone()
        } else {
            format!("{stem} {n}")
        };
        let file_name = format!("{candidate_stem}.md");
        if file_name.eq_ignore_ascii_case("AGENTS.md")
            || file_name.eq_ignore_ascii_case("AGENTS.override.md")
        {
            continue;
        }
        let candidate = format!("{root}/{list}/{file_name}");
        if !entries
            .iter()
            .any(|entry| entry.path.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
    unreachable!()
}

fn safe_file_stem(raw: &str) -> String {
    const FORBIDDEN: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    let mapped: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| if FORBIDDEN.contains(&ch) { '-' } else { ch })
        .collect();
    let trimmed = mapped.trim().trim_start_matches(['.', ' ']).trim_end();
    if trimmed.is_empty() {
        plugin_sdk::locale::lang()
            .pick("Untitled", "Sans titre", "Sin título")
            .to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// The direct subfolder list that holds `path` under `root`, if any.
pub(crate) fn list_of_path<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    let prefix = format!("{root}/");
    let rest = strip_prefix_ascii_case(path, &prefix)?;
    let (list, tail) = rest.split_once('/')?;
    (!list.is_empty() && !tail.contains('/')).then_some(list)
}

/// The file name at the end of `path`.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Validate a user-entered list name.
pub(crate) fn check_list_name(raw: &str) -> Result<String, &'static str> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(plugin_sdk::locale::lang().pick(
            "Enter a list name.",
            "Saisissez un nom de liste.",
            "Escribe un nombre de lista.",
        ));
    }
    if let Some(problem) = menus::refused(name) {
        return Err(problem);
    }
    Ok(name.to_owned())
}

fn strip_prefix_ascii_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let head = value.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &value[prefix.len()..])
}

/// Tasks preferences stored in `.noura/settings/tasks.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    view_order: Vec<String>,
    list_order: Vec<String>,
    list_colors: BTreeMap<String, String>,
    default_list: Option<String>,
}

impl Settings {
    pub(crate) fn read() -> Self {
        Self::of(&config::load_object(Scope::Workspace).unwrap_or_default())
    }

    fn of(settings: &Map<String, Value>) -> Self {
        let strings = |key: &str| -> Vec<String> {
            settings
                .get(key)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let list_colors = settings
            .get("list_colors")
            .and_then(Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let default_list = settings
            .get("default_list")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Self {
            view_order: strings("view_order"),
            list_order: strings("list_order"),
            list_colors,
            default_list,
        }
    }

    /// The default list for new tasks created outside a list: the saved
    /// choice if it still exists, otherwise the first list in `ordered`
    /// (matching Apple Reminders). Returns `None` when no lists exist.
    pub(crate) fn default_list<'a>(&'a self, ordered: &'a [String]) -> Option<&'a str> {
        self.default_list
            .as_deref()
            .filter(|saved| ordered.iter().any(|name| name == saved))
            .or_else(|| ordered.first().map(String::as_str))
    }

    pub(crate) fn set_default_list(name: &str) -> Result<(), ConfigError> {
        config::update(Scope::Workspace, |settings| {
            settings.insert("default_list".into(), json!(name));
        })
        .map(drop)
    }

    /// All four built-in view node IDs in saved order, with defaults filling gaps.
    pub(crate) fn ordered_views(&self) -> Vec<String> {
        let mut ordered = Vec::with_capacity(VIEW_IDS.len());
        for id in &self.view_order {
            if VIEW_IDS.contains(&id.as_str()) && !ordered.contains(id) {
                ordered.push(id.clone());
            }
        }
        for id in VIEW_IDS {
            if !ordered.iter().any(|existing| existing == id) {
                ordered.push(id.to_owned());
            }
        }
        ordered
    }

    /// Discovered lists in saved order, with newly discovered lists appended.
    pub(crate) fn ordered_lists(&self, live: &[String]) -> Vec<String> {
        let mut ordered = Vec::with_capacity(live.len());
        for name in &self.list_order {
            if live.contains(name) && !ordered.contains(name) {
                ordered.push(name.clone());
            }
        }
        for name in live {
            if !ordered.contains(name) {
                ordered.push(name.clone());
            }
        }
        ordered
    }

    /// The color shown for `list`, falling back to a stable palette cycle.
    pub(crate) fn color_for(&self, list: &str, ordered: &[String]) -> Color {
        if let Some(color) = self
            .list_colors
            .get(list)
            .and_then(|name| color_named(name))
        {
            return color;
        }
        let index = ordered.iter().position(|name| name == list).unwrap_or(0);
        NEW_COLORS[index % NEW_COLORS.len()]
    }

    /// The first palette color not currently used by any list in `ordered`.
    pub(crate) fn next_color(&self, ordered: &[String]) -> Color {
        let used: Vec<Color> = ordered
            .iter()
            .map(|name| self.color_for(name, ordered))
            .collect();
        NEW_COLORS
            .iter()
            .copied()
            .find(|color| !used.contains(color))
            .unwrap_or(NEW_COLORS[ordered.len() % NEW_COLORS.len()])
    }

    pub(crate) fn move_view(id: &str, position: usize) -> Result<(), ConfigError> {
        if !VIEW_IDS.contains(&id) {
            return Ok(());
        }
        config::update(Scope::Workspace, |settings| {
            let mut order = Self::of(settings).ordered_views();
            move_item(&mut order, id, position);
            settings.insert("view_order".into(), json!(order));
        })
        .map(drop)
    }

    pub(crate) fn move_list(
        name: &str,
        position: usize,
        live: &[String],
    ) -> Result<(), ConfigError> {
        if !live.iter().any(|item| item == name) {
            return Ok(());
        }
        config::update(Scope::Workspace, |settings| {
            let mut order = Self::of(settings).ordered_lists(live);
            move_item(&mut order, name, position);
            settings.insert("list_order".into(), json!(order));
        })
        .map(drop)
    }

    pub(crate) fn set_color(list: &str, color: Color) -> Result<(), ConfigError> {
        config::update(Scope::Workspace, |settings| {
            let mut now = Self::of(settings);
            now.list_colors
                .insert(list.to_owned(), color_id(color).to_owned());
            settings.insert("list_colors".into(), json!(now.list_colors));
        })
        .map(drop)
    }

    pub(crate) fn rename_list(old: &str, new: &str) -> Result<(), ConfigError> {
        config::update(Scope::Workspace, |settings| {
            let mut now = Self::of(settings);
            for item in &mut now.list_order {
                if item == old {
                    *item = new.to_owned();
                }
            }
            if let Some(color) = now.list_colors.remove(old) {
                now.list_colors.insert(new.to_owned(), color);
            }
            if now.default_list.as_deref() == Some(old) {
                now.default_list = Some(new.to_owned());
                settings.insert("default_list".into(), json!(now.default_list));
            }
            settings.insert("list_order".into(), json!(now.list_order));
            settings.insert("list_colors".into(), json!(now.list_colors));
        })
        .map(drop)
    }

    pub(crate) fn remove_list(name: &str) -> Result<(), ConfigError> {
        config::update(Scope::Workspace, |settings| {
            let mut now = Self::of(settings);
            now.list_order.retain(|item| item != name);
            now.list_colors.remove(name);
            if now.default_list.as_deref() == Some(name) {
                now.default_list = None;
                settings.remove("default_list");
            }
            settings.insert("list_order".into(), json!(now.list_order));
            settings.insert("list_colors".into(), json!(now.list_colors));
        })
        .map(drop)
    }
}

fn move_item(items: &mut Vec<String>, target: &str, position: usize) {
    let Some(from) = items.iter().position(|item| item == target) else {
        return;
    };
    let moved = items.remove(from);
    let to = position.min(items.len());
    items.insert(to, moved);
}
