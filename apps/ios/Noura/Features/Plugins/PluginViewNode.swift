import Foundation

/// Swift mirror of the checked `ViewNode` / `ViewKind` tree from
/// `crates/plugin-host/src/view.rs`. A plugin's view crosses the bridge as this
/// tree; `PluginViewRenderer` draws each kind with native SwiftUI controls and
/// sends the node ID plus event name back to the plugin through `onEvent`.
struct PluginViewNode: Identifiable, Hashable, Sendable {
    var id: String
    var kind: PluginViewKind
    var children: [PluginViewNode]
}

enum PluginViewKind: Hashable, Sendable {
    case panel(label: String?)
    case text(String)
    case markdown(String)
    case button(label: String)
    case list(label: String, reorder: Bool, selectedID: String?, opensOnClick: Bool)
    case item(label: String, detail: String?, checked: Bool?, warning: String?, color: String?, status: String?)
    case virtualList(label: String, rows: Int)
    case table(label: String, columns: [String])
    case row(cells: [String])
    case form(label: String, submit: String, required: [String])
    case input(label: String, value: String, choices: [String])
    case nameField(label: String, value: String)
    case menu(label: String)
    case menuItem(label: String, enabled: Bool)
    case separator
    case board(label: String)
    case boardColumn(label: String)
    case card(label: String, detail: String?)
    case calendar(label: String, mode: String, date: String)
    case entry(title: String, start: String, end: String?, color: String?)
    case heading(text: String, level: Int, detail: String?)
    case empty(title: String, detail: String?)
    case split(firstWidth: Int)
    case sidePanel(label: String, width: Int)
    case avatar(String)
    case pill(label: String, open: Bool)
    case editable(label: String, value: String, focused: Bool)
    case datePicker(label: String, value: String?)
    case picker(label: String, options: [String], chosen: String?)
    case groupedPicker(label: String, search: String)
    case conversation(label: String)
    case message(author: String, label: String, text: String, detail: String?, warning: String?)
    case activity(title: String, state: String)
    case composer(label: String, value: String, send: String, stop: String?)
    case popover(label: String, anchor: String)
    case column(width: Int)
    case section(title: String, count: Int?, open: Bool?)
    case linkRow(title: String, subtitle: String?, chip: String?, detail: String?)
    case host(String)

    var kindName: String {
        switch self {
        case .panel: return "panel"
        case .text: return "text"
        case .markdown: return "markdown"
        case .button: return "button"
        case .list: return "list"
        case .item: return "item"
        case .virtualList: return "virtualList"
        case .table: return "table"
        case .row: return "row"
        case .form: return "form"
        case .input: return "input"
        case .nameField: return "nameField"
        case .menu: return "menu"
        case .menuItem: return "menuItem"
        case .separator: return "separator"
        case .board: return "board"
        case .boardColumn: return "boardColumn"
        case .card: return "card"
        case .calendar: return "calendar"
        case .entry: return "entry"
        case .heading: return "heading"
        case .empty: return "empty"
        case .split: return "split"
        case .sidePanel: return "sidePanel"
        case .avatar: return "avatar"
        case .pill: return "pill"
        case .editable: return "editable"
        case .datePicker: return "datePicker"
        case .picker: return "picker"
        case .groupedPicker: return "groupedPicker"
        case .conversation: return "conversation"
        case .message: return "message"
        case .activity: return "activity"
        case .composer: return "composer"
        case .popover: return "popover"
        case .column: return "column"
        case .section: return "section"
        case .linkRow: return "linkRow"
        case .host: return "host"
        }
    }
}
