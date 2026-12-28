//! The files service: the file tree's view state and opening files.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::{WorkspaceEntry, WorkspaceEntryKind, is_online_only};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::{AppError, Key, KeyPress, Platform, Shortcut, Workspace, error::Access};

/// Typed characters within this window extend the type-ahead search.
pub const TYPE_AHEAD_TIMEOUT: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Folder,
    File,
}

/// One visible row of the file tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    /// The name the tree shows: Markdown files appear without `.md`.
    pub name: String,
    pub relative_path: String,
    pub kind: EntryKind,
    /// How deep the row sits: 0 for top-level rows.
    pub depth: usize,
    /// Whether a folder is open. `None` for files.
    pub expanded: Option<bool>,
    /// The file lives only in cloud storage, such as iCloud, and isn't on
    /// this device yet.
    pub not_downloaded: bool,
}

/// A key the file tree understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKey {
    Up,
    Down,
    Home,
    End,
    /// Open a closed folder, or move into an open one.
    Right,
    /// Close an open folder, or move to the parent folder.
    Left,
    /// Space, or Cmd+↓ and Cmd+O on macOS: open a file or toggle a
    /// folder.
    Activate,
    /// Enter on Windows and Linux: as Space, except that on the file
    /// that's already open it starts renaming the file.
    /// [`crate::App::press_tree_key`] knows which file is open.
    Enter,
    /// F2, or Return on macOS: rename the current row.
    Rename,
    /// Delete, or Cmd-Backspace on macOS and Ctrl-Backspace elsewhere: move
    /// the current row to the trash.
    Trash,
    /// Shift-F10 or the menu key: open the current row's menu.
    Menu,
}

impl TreeKey {
    /// The keys a row's menu shows beside this action on `platform`: F2
    /// for Rename, and ⌘⌫ on macOS or Delete elsewhere for Move to Trash.
    /// `None` for an action the menu doesn't offer.
    pub fn menu_shortcut(self, platform: Platform) -> Option<Shortcut> {
        match self {
            Self::Rename => Some(Shortcut::new(Key::F2)),
            Self::Trash if platform == Platform::MacOs => Some(Shortcut::command(Key::Backspace)),
            Self::Trash => Some(Shortcut::new(Key::Delete)),
            _ => None,
        }
    }

    /// The tree key `press` stands for on `platform` while the tree has
    /// the keyboard. On macOS Return renames and Cmd+↓ or Cmd+O opens, as
    /// in Finder and VS Code; on Windows and Linux Enter opens and F2
    /// renames, as in Explorer. F2 renames on macOS too, and Space opens
    /// everywhere.
    pub fn for_press(press: &KeyPress, platform: Platform) -> Option<Self> {
        let mac = platform == Platform::MacOs;
        let (command, control) = match platform {
            Platform::MacOs => (press.cmd, press.ctrl),
            Platform::Windows | Platform::Linux | Platform::Ios | Platform::Android => {
                (press.ctrl, press.cmd)
            }
        };
        if control || press.alt {
            return None;
        }
        if press.shift {
            let menu = !command && press.key == Key::F10;
            return menu.then_some(Self::Menu);
        }
        if command {
            return match press.key {
                Key::Backspace => Some(Self::Trash),
                Key::ArrowDown | Key::O if mac => Some(Self::Activate),
                _ => None,
            };
        }
        Some(match press.key {
            Key::ArrowUp => Self::Up,
            Key::ArrowDown => Self::Down,
            Key::Home => Self::Home,
            Key::End => Self::End,
            Key::ArrowRight => Self::Right,
            Key::ArrowLeft => Self::Left,
            Key::Enter if mac => Self::Rename,
            Key::Enter => Self::Enter,
            Key::Space => Self::Activate,
            Key::F2 => Self::Rename,
            Key::Delete => Self::Trash,
            Key::Menu => Self::Menu,
            _ => return None,
        })
    }
}

/// What the tree asks its owner to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeAction {
    OpenFile {
        relative_path: String,
    },
    /// Start renaming the item in place.
    Rename {
        relative_path: String,
    },
    /// Move the item to the trash, asking first for a folder.
    Trash {
        relative_path: String,
    },
    /// Open the item's row menu.
    Menu {
        relative_path: String,
    },
    /// Move the item at `relative_path` into `folder` (`""` is the top of
    /// the workspace).
    Move {
        relative_path: String,
        folder: String,
    },
}

/// Resting on a closed folder this long while dragging opens it.
pub const SPRING_OPEN_DELAY: Duration = Duration::from_millis(1000);

/// Where the pointer is while a row is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropSpot {
    /// Over the visible row at this index.
    Row(usize),
    /// Over the tree but below its rows: the top of the workspace.
    Blank,
    /// Outside the tree.
    Away,
}

/// A row being dragged, or files from outside Noura.
#[derive(Clone)]
struct Drag {
    /// The node a drop would move: the dragged row, or for files dragged in
    /// from outside, the row Noura dragged out of the window when they are
    /// it coming back. `None` for other files, which a drop copies.
    node: Option<usize>,
    /// Files dragged in from outside the window, rather than a row dragged
    /// within the tree.
    from_outside: bool,
    /// The closed folder under the pointer and when the pointer got there.
    resting: Option<(usize, Instant)>,
    /// The folder a drop would move the row or copy the files into.
    target: Option<String>,
    /// Folders this drag opened, which close again unless they hold the
    /// drop.
    opened: Vec<usize>,
}

/// A file shown in the document area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedFile {
    /// The file's title: its name without `.md` for Markdown files.
    pub name: String,
    pub relative_path: String,
}

impl OpenedFile {
    /// The file at `relative_path`, named after its file name.
    pub(crate) fn at(relative_path: &str) -> Self {
        let file_name = relative_path.rsplit('/').next().unwrap_or(relative_path);
        Self {
            name: shown_name(file_name, EntryKind::File),
            relative_path: relative_path.to_owned(),
        }
    }
}

/// One file or folder from the workspace listing.
pub(crate) struct TreeEntry {
    pub(crate) relative_path: String,
    pub(crate) kind: EntryKind,
    pub(crate) not_downloaded: bool,
    /// A managed object's stable ID.
    pub(crate) object_id: Option<String>,
}

impl TreeEntry {
    fn of(entry: &WorkspaceEntry) -> Self {
        Self {
            kind: match entry.kind {
                WorkspaceEntryKind::Folder => EntryKind::Folder,
                WorkspaceEntryKind::File => EntryKind::File,
            },
            relative_path: entry.relative_path.clone(),
            not_downloaded: entry.not_downloaded,
            object_id: entry.object_id.clone(),
        }
    }
}

#[derive(Clone)]
struct Node {
    file_name: String,
    /// The file name folded for sorting: lowercase, without accents.
    sort_key: String,
    shown: String,
    relative_path: String,
    kind: EntryKind,
    not_downloaded: bool,
    object_id: Option<String>,
    children: Vec<usize>,
}

/// A change Noura made to the files, which the tree shows before the next
/// listing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TreeEdit<'a> {
    /// A file or folder appeared at this path. A folder shows empty.
    Added(&'a str, EntryKind),
    /// The file or folder at this path left, with everything inside it.
    Removed(&'a str),
    /// The file or folder at the first path moved to the second.
    Moved(&'a str, &'a str),
}

/// The folders and files of a [`FileTree`], in order, without what one
/// window shows of them.
struct Shape {
    /// Tells this listing apart from every other one built, so views
    /// derived from it, such as the side panel's file list, know to build
    /// again. Copies of a tree share their shape and its ID.
    id: u64,
    nodes: Vec<Node>,
    top: Vec<usize>,
    parents: Vec<Option<usize>>,
    /// The node at each workspace path.
    by_path: HashMap<String, usize>,
}

impl Shape {
    /// The shape of `entries`. Names that `reuse` holds at the same path
    /// keep their sort keys, which take a while to fold.
    fn new(entries: impl IntoIterator<Item = TreeEntry>, reuse: Option<&Shape>) -> Self {
        static BUILT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut shape = Self {
            id: BUILT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            nodes: Vec::new(),
            top: Vec::new(),
            parents: Vec::new(),
            by_path: HashMap::new(),
        };
        let mut folders: HashMap<String, usize> = HashMap::new();
        for entry in entries {
            if entry.kind == EntryKind::Folder {
                shape.folder(&entry.relative_path, &mut folders, reuse);
                continue;
            }
            let parent =
                parent_of(&entry.relative_path).map(|path| shape.folder(path, &mut folders, reuse));
            let index = shape.add(entry.relative_path, EntryKind::File, parent, reuse);
            shape.nodes[index].not_downloaded = entry.not_downloaded;
            shape.nodes[index].object_id = entry.object_id;
        }
        let order: Vec<usize> = (0..shape.nodes.len()).collect();
        for index in order {
            let mut children = std::mem::take(&mut shape.nodes[index].children);
            children.sort_by(|left, right| shape.compare(*left, *right));
            shape.nodes[index].children = children;
        }
        let mut top = std::mem::take(&mut shape.top);
        top.sort_by(|left, right| shape.compare(*left, *right));
        shape.top = top;
        shape
    }

    fn folder(
        &mut self,
        path: &str,
        folders: &mut HashMap<String, usize>,
        reuse: Option<&Shape>,
    ) -> usize {
        if let Some(index) = folders.get(path) {
            return *index;
        }
        let parent = parent_of(path).map(|parent| self.folder(parent, folders, reuse));
        let index = self.add(path.to_owned(), EntryKind::Folder, parent, reuse);
        folders.insert(path.to_owned(), index);
        index
    }

    fn add(
        &mut self,
        relative_path: String,
        kind: EntryKind,
        parent: Option<usize>,
        reuse: Option<&Shape>,
    ) -> usize {
        let file_name = relative_path
            .rsplit_once('/')
            .map_or(relative_path.as_str(), |(_, name)| name)
            .to_owned();
        let known = reuse
            .and_then(|old| {
                old.by_path
                    .get(&relative_path)
                    .map(|node| &old.nodes[*node])
            })
            .filter(|node| node.kind == kind);
        let (shown, sort_key) = match known {
            Some(node) => (node.shown.clone(), node.sort_key.clone()),
            None => (shown_name(&file_name, kind), sort_key(&file_name)),
        };
        let index = self.nodes.len();
        self.nodes.push(Node {
            shown,
            sort_key,
            file_name,
            relative_path,
            kind,
            not_downloaded: false,
            object_id: None,
            children: Vec::new(),
        });
        self.parents.push(parent);
        self.by_path
            .insert(self.nodes[index].relative_path.clone(), index);
        match parent {
            Some(parent) => self.nodes[parent].children.push(index),
            None => self.top.push(index),
        }
        index
    }

    fn compare(&self, left: usize, right: usize) -> Ordering {
        let (left, right) = (&self.nodes[left], &self.nodes[right]);
        let rank = |node: &Node| match node.kind {
            EntryKind::Folder => 0,
            EntryKind::File => 1,
        };
        rank(left)
            .cmp(&rank(right))
            .then_with(|| natural_cmp(&left.sort_key, &right.sort_key))
            .then_with(|| left.file_name.cmp(&right.file_name))
    }
}

/// The file tree of one workspace: its folders and files, which folders are
/// open, the visible rows and the keyboard focus.
#[derive(Clone)]
pub struct FileTree {
    /// The folders and files, which copies of the tree share.
    shape: Arc<Shape>,
    expanded: HashSet<usize>,
    rows: Vec<TreeRow>,
    /// The node behind each visible row.
    row_nodes: Vec<usize>,
    focused: Option<usize>,
    typed: String,
    typed_at: Option<Instant>,
    drag: Option<Drag>,
}

impl FileTree {
    /// The tree of `shape`, with every folder closed.
    fn with_shape(shape: Shape) -> Self {
        let mut tree = Self {
            shape: Arc::new(shape),
            expanded: HashSet::new(),
            rows: Vec::new(),
            row_nodes: Vec::new(),
            focused: None,
            typed: String::new(),
            typed_at: None,
            drag: None,
        };
        tree.refresh_rows();
        tree
    }

    /// This tree after `edits`, changes Noura just made to the files in
    /// order, with every folder closed, as a new listing would show it. The
    /// names it keeps keep their sort keys.
    pub(crate) fn edited(&self, edits: &[TreeEdit<'_>]) -> Self {
        let old = &self.shape;
        let mut entries = Vec::with_capacity(old.nodes.len() + edits.len());
        'nodes: for node in &old.nodes {
            let mut relative_path = node.relative_path.clone();
            for edit in edits {
                match *edit {
                    TreeEdit::Removed(gone) => {
                        if remap(&relative_path, gone, gone).is_some() {
                            continue 'nodes;
                        }
                    }
                    TreeEdit::Moved(from, to) => {
                        if let Some(moved) = remap(&relative_path, from, to) {
                            relative_path = moved;
                        }
                    }
                    TreeEdit::Added(..) => {}
                }
            }
            entries.push(TreeEntry {
                relative_path,
                kind: node.kind,
                not_downloaded: node.not_downloaded,
                object_id: node.object_id.clone(),
            });
        }
        for edit in edits {
            if let TreeEdit::Added(added, kind) = *edit {
                entries.push(TreeEntry {
                    relative_path: added.to_owned(),
                    kind,
                    not_downloaded: false,
                    object_id: None,
                });
            }
        }
        Self::with_shape(Shape::new(entries, Some(old)))
    }

    /// Which listing this is: a tree built from another listing, or after
    /// Noura's own edits, has another ID.
    pub(crate) fn id(&self) -> u64 {
        self.shape.id
    }

    /// [`Self::from_entries`], keeping the sort keys of the names `like`
    /// holds at the same paths.
    pub(crate) fn listed(entries: &[WorkspaceEntry], like: Option<&FileTree>) -> Self {
        Self::with_shape(Shape::new(
            entries.iter().map(TreeEntry::of),
            like.map(|tree| tree.shape.as_ref()),
        ))
    }

    /// The tree of a workspace listing, with every folder closed.
    pub(crate) fn from_entries(entries: &[WorkspaceEntry]) -> Self {
        Self::listed(entries, None)
    }

    fn refresh_rows(&mut self) {
        let focused_node = self.focused.map(|row| self.row_nodes[row]);
        self.rows.clear();
        self.row_nodes.clear();
        let mut stack: Vec<(usize, usize)> =
            self.shape.top.iter().rev().map(|node| (*node, 0)).collect();
        while let Some((index, depth)) = stack.pop() {
            let node = &self.shape.nodes[index];
            let open = self.expanded.contains(&index);
            self.rows.push(TreeRow {
                name: node.shown.clone(),
                relative_path: node.relative_path.clone(),
                kind: node.kind,
                depth,
                expanded: (node.kind == EntryKind::Folder).then_some(open),
                not_downloaded: node.not_downloaded,
            });
            self.row_nodes.push(index);
            if open {
                stack.extend(node.children.iter().rev().map(|child| (*child, depth + 1)));
            }
        }
        self.focused = focused_node.and_then(|node| self.row_of(node));
    }

    fn row_of(&self, node: usize) -> Option<usize> {
        self.row_nodes
            .iter()
            .position(|candidate| *candidate == node)
    }

    /// Every file and folder name in the tree, as on disk and as shown.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.shape
            .nodes
            .iter()
            .flat_map(|node| [node.file_name.as_str(), node.shown.as_str()])
    }

    /// The visible rows, top to bottom.
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    fn file(&self, relative_path: &str) -> Option<&Node> {
        self.shape
            .by_path
            .get(relative_path)
            .map(|node| &self.shape.nodes[*node])
            .filter(|node| node.kind == EntryKind::File)
    }

    /// Every file's workspace path, in no particular order.
    pub(crate) fn file_paths(&self) -> impl Iterator<Item = &str> {
        self.shape
            .nodes
            .iter()
            .filter(|node| node.kind == EntryKind::File)
            .map(|node| node.relative_path.as_str())
    }

    /// The stable ID of the managed object at `relative_path`.
    pub(crate) fn object_id(&self, relative_path: &str) -> Option<&str> {
        self.file(relative_path)?.object_id.as_deref()
    }

    /// The stable ID a tab showing `relative_path` follows: the ID of the
    /// managed object there, unless another file holds it too. Two files
    /// with one ID can't tell a tab which of them it showed, so it follows
    /// its path. Otherwise a moment when another app rewrites its file,
    /// and Noura reads it without the ID, would move the tab to the other
    /// file, and your typing would go there.
    pub(crate) fn followed_id(&self, relative_path: &str) -> Option<&str> {
        let object_id = self.object_id(relative_path)?;
        let holders = self
            .shape
            .nodes
            .iter()
            .filter(|node| {
                node.kind == EntryKind::File && node.object_id.as_deref() == Some(object_id)
            })
            .count();
        (holders == 1).then_some(object_id)
    }

    /// Where the file a tab showed at `relative_path` is now, given the
    /// stable ID `object_id` it held then, or `None` when it's gone.
    ///
    /// A managed object follows its ID, never its old path: it stays put
    /// while the file at `relative_path` still holds the ID, and otherwise
    /// moves to the one file that holds it. When two files hold the ID,
    /// Noura can't tell which one the tab showed, so it's gone. Only a file
    /// with no ID, or one whose ID no file holds any more, stays at its
    /// path.
    pub(crate) fn follow(&self, relative_path: &str, object_id: Option<&str>) -> Option<String> {
        let at_path = self.file(relative_path);
        let Some(object_id) = object_id else {
            return at_path.map(|_| relative_path.to_owned());
        };
        if at_path.is_some_and(|node| node.object_id.as_deref() == Some(object_id)) {
            return Some(relative_path.to_owned());
        }
        let mut holders = self.shape.nodes.iter().filter(|node| {
            node.kind == EntryKind::File && node.object_id.as_deref() == Some(object_id)
        });
        match (holders.next(), holders.next()) {
            (Some(only), None) => Some(only.relative_path.clone()),
            (Some(_), Some(_)) => None,
            (None, _) => at_path.map(|_| relative_path.to_owned()),
        }
    }

    /// The open folders' paths, sorted.
    pub(crate) fn expanded_folders(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .expanded
            .iter()
            .map(|node| self.shape.nodes[*node].relative_path.clone())
            .collect();
        paths.sort();
        paths
    }

    /// Open the folders at `paths`; paths that aren't folders are left
    /// out.
    pub(crate) fn expand_folders<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>) {
        for path in paths {
            if let Some(&node) = self.shape.by_path.get(path)
                && self.shape.nodes[node].kind == EntryKind::Folder
            {
                self.expanded.insert(node);
            }
        }
        self.refresh_rows();
    }

    /// The row with keyboard focus.
    pub fn focused(&self) -> Option<usize> {
        self.focused
    }

    /// No row is current, as after going up to the top of the workspace
    /// from the Files page.
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// The folder at the current row, if the current row is a folder.
    pub fn focused_folder(&self) -> Option<&str> {
        let row = self.rows.get(self.focused?)?;
        (row.kind == EntryKind::Folder).then_some(row.relative_path.as_str())
    }

    /// The items in the folder at `relative_path` (`""` is the top of the
    /// workspace), folders first, then files, in the tree's order, each at
    /// depth 0. `None` when the tree has no such folder.
    pub fn children(&self, relative_path: &str) -> Option<Vec<TreeRow>> {
        let children = if relative_path.is_empty() {
            &self.shape.top
        } else {
            let node = &self.shape.nodes[*self.shape.by_path.get(relative_path)?];
            if node.kind != EntryKind::Folder {
                return None;
            }
            &node.children
        };
        Some(
            children
                .iter()
                .map(|index| {
                    let node = &self.shape.nodes[*index];
                    TreeRow {
                        name: node.shown.clone(),
                        relative_path: node.relative_path.clone(),
                        kind: node.kind,
                        depth: 0,
                        expanded: (node.kind == EntryKind::Folder)
                            .then(|| self.expanded.contains(index)),
                        not_downloaded: node.not_downloaded,
                    }
                })
                .collect(),
        )
    }

    /// The visible row showing `relative_path`.
    pub fn find_row(&self, relative_path: &str) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| row.relative_path == relative_path)
    }

    pub fn set_focus(&mut self, row: usize) {
        if row < self.rows.len() {
            self.focused = Some(row);
        }
    }

    /// Open the folders above the item at `relative_path` and make its row
    /// the current row. Returns whether the tree shows the item.
    pub fn select(&mut self, relative_path: &str) -> bool {
        let Some(&node) = self.shape.by_path.get(relative_path) else {
            return false;
        };
        let mut parent = self.shape.parents[node];
        while let Some(folder) = parent {
            self.expanded.insert(folder);
            parent = self.shape.parents[folder];
        }
        self.refresh_rows();
        self.focused = self.row_of(node);
        true
    }

    /// The folder new notes and folders go in: the current row when it is
    /// a folder, the current file's folder, or the top of the workspace
    /// (`""`) when no row is current.
    pub fn target_folder(&self) -> String {
        let Some(row) = self.focused.and_then(|row| self.rows.get(row)) else {
            return String::new();
        };
        match row.kind {
            EntryKind::Folder => row.relative_path.clone(),
            EntryKind::File => parent_of(&row.relative_path).unwrap_or("").to_owned(),
        }
    }

    /// Every folder in the workspace, in natural tree order.
    pub fn folders(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.shape.top.iter().copied().rev().collect();
        while let Some(node_idx) = stack.pop() {
            let node = &self.shape.nodes[node_idx];
            if node.kind == EntryKind::Folder {
                out.push(node.relative_path.clone());
                for child in node.children.iter().copied().rev() {
                    stack.push(child);
                }
            }
        }
        out
    }

    /// Whether `path` names a folder in the workspace tree.
    pub fn has_folder(&self, path: &str) -> bool {
        self.shape
            .by_path
            .get(path)
            .is_some_and(|node| self.shape.nodes[*node].kind == EntryKind::Folder)
    }

    /// Close every folder. The current row moves to the top-level row that
    /// held it.
    pub fn collapse_all(&mut self) {
        let focused = self.focused.map(|row| {
            let mut node = self.row_nodes[row];
            while let Some(parent) = self.shape.parents[node] {
                node = parent;
            }
            node
        });
        self.expanded.clear();
        self.refresh_rows();
        self.focused = focused.and_then(|node| self.row_of(node));
    }

    /// Start dragging the row at `row`.
    pub fn start_drag(&mut self, row: usize) {
        self.cancel_drag();
        if let Some(&node) = self.row_nodes.get(row) {
            self.drag = Some(Drag {
                node: Some(node),
                from_outside: false,
                resting: None,
                target: None,
                opened: Vec::new(),
            });
        }
    }

    /// The workspace path of the row being dragged.
    pub fn dragging(&self) -> Option<&str> {
        self.drag
            .as_ref()
            .filter(|drag| !drag.from_outside)
            .and_then(|drag| drag.node)
            .map(|node| self.shape.nodes[node].relative_path.as_str())
    }

    /// The pointer is at `spot` at time `at` while a row is dragged. Over a
    /// folder the drop goes into it, over a file into the file's folder,
    /// and over the blank part of the tree to the top of the workspace.
    /// Resting on a closed folder for [`SPRING_OPEN_DELAY`] opens it.
    pub fn drag_over(&mut self, spot: DropSpot, at: Instant) {
        if self.dragging().is_some() {
            self.hover(spot, at);
        }
    }

    /// Files dragged in from the file manager are at `spot` at time `at`.
    /// They go where a dragged row would: into a folder, into a file's
    /// folder, or to the top of the workspace over the blank part of the
    /// tree. Resting on a closed folder for [`SPRING_OPEN_DELAY`] opens it.
    /// `returning` is the item at that workspace path when the files are
    /// the row Noura dragged out of the window coming back. A drop moves
    /// it, so the files light up only the folders the row could move into.
    pub(crate) fn files_over(&mut self, spot: DropSpot, at: Instant, returning: Option<&str>) {
        if self.drag.is_none() {
            self.drag = Some(Drag {
                node: None,
                from_outside: true,
                resting: None,
                target: None,
                opened: Vec::new(),
            });
        }
        let returning = returning.and_then(|path| self.shape.by_path.get(path).copied());
        if let Some(drag) = &mut self.drag
            && drag.from_outside
        {
            drag.node = returning;
            self.hover(spot, at);
        }
    }

    /// Whether files dragged in from outside the window are over the tree.
    pub(crate) fn takes_files(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.from_outside)
    }

    /// The files dragged in from the file manager left the window, or the
    /// drag ended without a drop: forget the target and close the folders
    /// the drag opened.
    pub(crate) fn files_left(&mut self) {
        if self.takes_files() {
            self.cancel_drag();
        }
    }

    /// Drop the files dragged in from the file manager. Folders the drag
    /// opened close again unless they hold the drop. Returns the folder the
    /// files go into, if the pointer was over the tree.
    pub(crate) fn drop_files(&mut self) -> Option<String> {
        if !self.takes_files() {
            return None;
        }
        let drag = self.drag.take()?;
        self.close_opened(&drag.opened, drag.target.as_deref());
        drag.target
    }

    fn hover(&mut self, spot: DropSpot, at: Instant) {
        let Some(drag) = &self.drag else {
            return;
        };
        let dragged = drag.node;
        let over = match spot {
            DropSpot::Row(row) => self.row_nodes.get(row).copied(),
            DropSpot::Blank | DropSpot::Away => None,
        };
        let folder = match (spot, over) {
            (DropSpot::Away, _) | (DropSpot::Row(_), None) => None,
            (DropSpot::Blank, _) => Some(String::new()),
            (DropSpot::Row(_), Some(node)) => Some(match self.shape.nodes[node].kind {
                EntryKind::Folder => self.shape.nodes[node].relative_path.clone(),
                EntryKind::File => parent_of(&self.shape.nodes[node].relative_path)
                    .unwrap_or("")
                    .to_owned(),
            }),
        };
        let target = folder.filter(|folder| {
            dragged.is_none_or(|node| can_move_into(&self.shape.nodes[node].relative_path, folder))
        });
        let closed_folder = over.filter(|node| {
            self.shape.nodes[*node].kind == EntryKind::Folder && !self.expanded.contains(node)
        });
        let Some(drag) = &mut self.drag else {
            return;
        };
        drag.target = target;
        drag.resting = match (closed_folder, drag.resting) {
            (Some(node), Some((resting, since))) if node == resting => Some((node, since)),
            (Some(node), _) => Some((node, at)),
            (None, _) => None,
        };
        if let Some((node, since)) = drag.resting
            && at.saturating_duration_since(since) >= SPRING_OPEN_DELAY
        {
            drag.resting = None;
            drag.opened.push(node);
            self.expanded.insert(node);
            self.refresh_rows();
        }
    }

    /// The folder a drop would move the dragged row or copy the dragged
    /// files into, if any: the folder the tree highlights.
    pub fn drop_target(&self) -> Option<&str> {
        self.drag.as_ref().and_then(|drag| drag.target.as_deref())
    }

    /// When the closed folder under the pointer opens, if the pointer
    /// stays.
    pub fn spring_open_at(&self) -> Option<Instant> {
        self.drag
            .as_ref()
            .and_then(|drag| drag.resting)
            .map(|(_, since)| since + SPRING_OPEN_DELAY)
    }

    /// Drop the dragged row. Folders the drag opened close again unless
    /// they hold the drop. Returns the move to make, if the drop landed
    /// somewhere the row can go.
    pub fn finish_drag(&mut self) -> Option<TreeAction> {
        if self.takes_files() {
            return None;
        }
        let node = self.drag.as_ref()?.node?;
        let drag = self.drag.take()?;
        let target = drag.target.clone();
        self.close_opened(&drag.opened, target.as_deref());
        target.map(|folder| TreeAction::Move {
            relative_path: self.shape.nodes[node].relative_path.clone(),
            folder,
        })
    }

    /// Stop dragging without moving anything, and close the folders the
    /// drag opened.
    pub fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            self.close_opened(&drag.opened, None);
        }
    }

    /// Close the folders a drag `opened`, except those that hold `kept`.
    fn close_opened(&mut self, opened: &[usize], kept: Option<&str>) {
        if opened.is_empty() {
            return;
        }
        for folder in opened {
            let path = &self.shape.nodes[*folder].relative_path;
            let holds_drop = kept.is_some_and(|kept| remap(kept, path, path).is_some());
            if !holds_drop {
                self.expanded.remove(folder);
            }
        }
        self.refresh_rows();
    }

    /// Whether the item at `relative_path` is a folder in the tree.
    pub fn is_folder(&self, relative_path: &str) -> bool {
        self.shape
            .by_path
            .get(relative_path)
            .is_some_and(|node| self.shape.nodes[*node].kind == EntryKind::Folder)
    }

    /// Whether this tree lists the same files and folders as `other`, each
    /// with the same object ID and download state.
    pub(crate) fn lists_same_items(&self, other: &FileTree) -> bool {
        if Arc::ptr_eq(&self.shape, &other.shape) {
            return true;
        }
        self.shape.nodes.len() == other.shape.nodes.len()
            && self.shape.nodes.iter().all(|node| {
                other
                    .shape
                    .by_path
                    .get(&node.relative_path)
                    .is_some_and(|&index| {
                        let theirs = &other.shape.nodes[index];
                        theirs.kind == node.kind
                            && theirs.not_downloaded == node.not_downloaded
                            && theirs.object_id == node.object_id
                    })
            })
    }

    /// Take over the state of `old`, the tree this one replaces: its open
    /// folders, current row, type-ahead and drag. When items moved, each
    /// from `from` to `to` in the order of `moves`, their open folders, the
    /// current row and a drag of them follow them. When the current row
    /// went away, the current row stays at its place in the list. A drag
    /// whose row went away stops, and the folders it opened close.
    pub(crate) fn carry_over(&mut self, old: &FileTree, moves: &[(&str, &str)]) {
        let follow = |path: &str| {
            moves.iter().fold(path.to_owned(), |path, (from, to)| {
                remap(&path, from, to).unwrap_or(path)
            })
        };
        let open: Vec<usize> = old
            .expanded
            .iter()
            .filter_map(|node| self.folder_at(&follow(&old.shape.nodes[*node].relative_path)))
            .collect();
        self.expanded.extend(open);
        self.refresh_rows();
        self.focused = old.focused.and_then(|row| {
            self.find_row(&follow(&old.rows[row].relative_path))
                .or_else(|| self.rows.len().checked_sub(1).map(|last| row.min(last)))
        });
        self.typed.clone_from(&old.typed);
        self.typed_at = old.typed_at;
        if let Some(drag) = &old.drag {
            self.carry_drag(old, drag, &follow);
        }
    }

    /// Take over `old`'s drag, `drag`, by path.
    fn carry_drag(&mut self, old: &FileTree, drag: &Drag, follow: &impl Fn(&str) -> String) {
        let opened: Vec<usize> = drag
            .opened
            .iter()
            .filter_map(|node| self.folder_at(&follow(&old.shape.nodes[*node].relative_path)))
            .collect();
        // The row a drop would move, found again by its path.
        let node = drag.node.map(|node| {
            let dragged = &old.shape.nodes[node];
            self.shape
                .by_path
                .get(&follow(&dragged.relative_path))
                .copied()
                .filter(|node| self.shape.nodes[*node].kind == dragged.kind)
        });
        let node = match node {
            Some(Some(node)) => Some(node),
            // A row dragged within the tree went away: nothing is left to
            // drop.
            Some(None) if !drag.from_outside => {
                self.close_opened(&opened, None);
                return;
            }
            // Files from outside still drop, as copies when the row they
            // came from went away.
            Some(None) | None => None,
        };
        let resting = drag.resting.and_then(|(folder, since)| {
            self.folder_at(&follow(&old.shape.nodes[folder].relative_path))
                .filter(|folder| !self.expanded.contains(folder))
                .map(|folder| (folder, since))
        });
        let target = drag.target.as_deref().map(follow).filter(|folder| {
            (folder.is_empty() || self.folder_at(folder).is_some())
                && node
                    .is_none_or(|node| can_move_into(&self.shape.nodes[node].relative_path, folder))
        });
        self.drag = Some(Drag {
            node,
            from_outside: drag.from_outside,
            resting,
            target,
            opened,
        });
    }

    /// The folder at `relative_path`.
    fn folder_at(&self, relative_path: &str) -> Option<usize> {
        self.shape
            .by_path
            .get(relative_path)
            .copied()
            .filter(|node| self.shape.nodes[*node].kind == EntryKind::Folder)
    }

    /// Open or close the folder at `row`. Focus inside a folder that closes
    /// moves to the folder.
    pub fn toggle(&mut self, row: usize) {
        let Some(&node) = self.row_nodes.get(row) else {
            return;
        };
        if self.shape.nodes[node].kind != EntryKind::Folder {
            return;
        }
        if !self.expanded.remove(&node) {
            self.expanded.insert(node);
        }
        self.refresh_rows();
        if self.focused.is_none() {
            self.focused = self.row_of(node);
        }
    }

    /// Click, Enter or Space on `row`: open a file or toggle a folder.
    pub fn activate(&mut self, row: usize) -> Option<TreeAction> {
        let row_value = self.rows.get(row)?;
        self.focused = Some(row);
        match row_value.kind {
            EntryKind::File => Some(TreeAction::OpenFile {
                relative_path: row_value.relative_path.clone(),
            }),
            EntryKind::Folder => {
                self.toggle(row);
                None
            }
        }
    }

    /// Handle a key while the tree has focus.
    pub fn press(&mut self, key: TreeKey) -> Option<TreeAction> {
        let last = self.rows.len().checked_sub(1)?;
        let Some(current) = self.focused else {
            self.focused = Some(if key == TreeKey::End { last } else { 0 });
            return None;
        };
        let row = &self.rows[current];
        match key {
            TreeKey::Up => self.focused = Some(current.saturating_sub(1)),
            TreeKey::Down => self.focused = Some((current + 1).min(last)),
            TreeKey::Home => self.focused = Some(0),
            TreeKey::End => self.focused = Some(last),
            TreeKey::Right => match row.expanded {
                Some(false) => self.toggle(current),
                Some(true)
                    if self
                        .rows
                        .get(current + 1)
                        .is_some_and(|next| next.depth == row.depth + 1) =>
                {
                    self.focused = Some(current + 1);
                }
                _ => {}
            },
            TreeKey::Left => {
                if row.expanded == Some(true) {
                    self.toggle(current);
                } else if let Some(parent) = self.shape.parents[self.row_nodes[current]] {
                    self.focused = self.row_of(parent);
                }
            }
            TreeKey::Activate | TreeKey::Enter => return self.activate(current),
            TreeKey::Rename => {
                return Some(TreeAction::Rename {
                    relative_path: row.relative_path.clone(),
                });
            }
            TreeKey::Trash => {
                return Some(TreeAction::Trash {
                    relative_path: row.relative_path.clone(),
                });
            }
            TreeKey::Menu => {
                return Some(TreeAction::Menu {
                    relative_path: row.relative_path.clone(),
                });
            }
        }
        None
    }

    /// Type-ahead: move focus to the next visible row whose name starts with
    /// the characters typed within [`TYPE_AHEAD_TIMEOUT`]. Typing one letter
    /// again cycles through the rows starting with it.
    pub fn type_ahead(&mut self, text: &str, at: Instant) {
        if text.chars().all(char::is_whitespace) || self.rows.is_empty() {
            return;
        }
        let stale = self
            .typed_at
            .is_none_or(|previous| at.saturating_duration_since(previous) > TYPE_AHEAD_TIMEOUT);
        if stale {
            self.typed.clear();
        }
        self.typed.extend(text.chars().flat_map(char::to_lowercase));
        self.typed_at = Some(at);
        let mut letters = self.typed.chars();
        let first = letters.next().unwrap_or_default();
        let repeated = letters.all(|letter| letter == first);
        let (needle, start) = match self.focused {
            Some(current) if repeated => (first.to_string(), current + 1),
            Some(current) => (self.typed.clone(), current),
            None => (self.typed.clone(), 0),
        };
        let count = self.rows.len();
        let found = (0..count)
            .map(|offset| (start + offset) % count)
            .find(|row| {
                self.rows[*row]
                    .name
                    .chars()
                    .flat_map(char::to_lowercase)
                    .collect::<String>()
                    .starts_with(&needle)
            });
        if let Some(row) = found {
            self.focused = Some(row);
        }
    }
}

impl Workspace {
    /// The workspace's file tree with every folder closed.
    #[cfg(feature = "test-hooks")]
    pub fn file_tree(&self) -> Result<FileTree, AppError> {
        let entries = self
            .engine()
            .list_workspace_entries()
            .map_err(|error| AppError::from_core(error, self.root(), Access::ReadWorkspace))?;
        Ok(FileTree::from_entries(&entries))
    }

    /// The file at `relative_path`, for the document area. Reads nothing
    /// and writes nothing. A file that cloud storage hasn't downloaded yet
    /// doesn't open, as in the legacy app.
    pub fn open_file(&self, relative_path: &str) -> Result<OpenedFile, AppError> {
        let path = self
            .engine()
            .resolve_managed_path(relative_path, "file_open")
            .map_err(|error| AppError::from_core(error, relative_path, Access::ReadFile))?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() && !is_online_only(&metadata) => {}
            Ok(metadata) if metadata.is_file() => return Err(AppError::not_downloaded()),
            _ if has_icloud_placeholder(&path) => return Err(AppError::not_downloaded()),
            _ => {
                return Err(AppError::new(
                    "file_missing",
                    format!("{relative_path} isn't in the workspace anymore."),
                ));
            }
        }
        Ok(OpenedFile::at(relative_path))
    }
}

/// Whether iCloud keeps `.Name.icloud` in place of the missing `Name`, as
/// `local-core`'s scan lists it.
pub(crate) fn has_icloud_placeholder(path: &std::path::Path) -> bool {
    icloud_placeholder(path).is_some()
}

/// The `.Name.icloud` file iCloud keeps in place of the missing `Name`, if
/// there is one.
pub(crate) fn icloud_placeholder(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let name = path.file_name()?.to_str()?;
    let placeholder = path.with_file_name(format!(".{name}.icloud"));
    std::fs::symlink_metadata(&placeholder)
        .is_ok_and(|metadata| metadata.is_file())
        .then_some(placeholder)
}

pub(crate) fn parent_of(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

/// Whether the item at `path` can move into `folder`: not its own folder,
/// where it already is, and never a folder into itself or a folder inside
/// it.
pub(crate) fn can_move_into(path: &str, folder: &str) -> bool {
    parent_of(path).unwrap_or("") != folder && remap(folder, path, path).is_none()
}

/// `path` after the item at `from` moved to `to`, or `None` when the move
/// didn't touch it.
pub(crate) fn remap(path: &str, from: &str, to: &str) -> Option<String> {
    if path == from {
        return Some(to.to_owned());
    }
    path.strip_prefix(from)
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("{to}{rest}"))
}

/// Markdown files show without `.md`; everything else shows whole.
pub(crate) fn shown_name(file_name: &str, kind: EntryKind) -> String {
    match kind {
        EntryKind::File => without_md(file_name).to_owned(),
        EntryKind::Folder => file_name.to_owned(),
    }
}

/// The name a file named `file_name` shows: without `.md` when it is
/// Markdown.
pub(crate) fn without_md(file_name: &str) -> &str {
    if is_markdown(file_name) {
        &file_name[..file_name.len() - 3]
    } else {
        file_name
    }
}

/// The last part of `relative_path`: the file or folder's own name.
pub(crate) fn file_name(relative_path: &str) -> &str {
    relative_path
        .rsplit_once('/')
        .map_or(relative_path, |(_, name)| name)
}

/// Whether the file at `relative_path` is Markdown, which opens as a note:
/// its name ends in `.md`, in any case, after at least one character. A
/// file named only `.md` is a hidden file without an extension.
pub(crate) fn is_markdown(relative_path: &str) -> bool {
    let name = file_name(relative_path);
    name.len() > 3
        && name.is_char_boundary(name.len() - 3)
        && name[name.len() - 3..].eq_ignore_ascii_case(".md")
}

/// A name folded for sorting: lowercase and without accents, so "Émile"
/// sorts with "emile", as the legacy app's base-sensitivity collator does.
pub(crate) fn sort_key(name: &str) -> String {
    // Search folds every matching file's name at each keystroke.
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    name.nfd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Compare folded names with digit runs compared as numbers, so "Note 2"
/// sorts before "Note 10". As in the root collation order the legacy
/// collator uses, punctuation and symbols come before digits, and digits
/// before letters.
fn natural_cmp(left: &str, right: &str) -> Ordering {
    let mut left = left.chars().peekable();
    let mut right = right.chars().peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let a = digits(&mut left);
                let b = digits(&mut right);
                let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
                let order = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(a), Some(b)) => {
                let order = group(a).cmp(&group(b)).then_with(|| a.cmp(&b));
                if order != Ordering::Equal {
                    return order;
                }
                left.next();
                right.next();
            }
        }
    }
}

/// A character's group in the root collation order: spaces, punctuation
/// and symbols first, then digits, then letters.
fn group(character: char) -> u8 {
    if character.is_numeric() {
        1
    } else if character.is_alphabetic() {
        2
    } else {
        0
    }
}

fn digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut run = String::new();
    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
        run.push(digit);
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_markdown_file_is_named_something_dot_md_in_any_case() {
        for path in ["Plan.md", "Docs/Plan.MD", "a/b/x.Md", "..md", "Docs/é.md"] {
            assert!(is_markdown(path), "{path}");
        }
        // A file named only `.md` is a hidden file with no extension, at
        // the top of the workspace or in a folder.
        for path in [
            ".md",
            "x/.md",
            "Plan.markdown",
            "Plan.md.txt",
            "md",
            "Docs.md/x",
        ] {
            assert!(!is_markdown(path), "{path}");
        }
        assert_eq!(shown_name("Plan.MD", EntryKind::File), "Plan");
        assert_eq!(shown_name(".md", EntryKind::File), ".md");
        assert_eq!(shown_name("Docs.md", EntryKind::Folder), "Docs.md");
        assert_eq!(file_name("Docs/Plan.md"), "Plan.md");
        assert_eq!(file_name("Plan.md"), "Plan.md");
    }
}
