import Foundation

/// Swift mirror of the checked `ViewNode` / `ViewKind` tree from
/// `crates/plugin-host/src/view.rs`. A plugin's view crosses the bridge as
/// this tree; `PluginViewRenderer` draws each kind with native SwiftUI
/// controls and sends events back through `MobileApp.sendPluginEvent`.
struct PluginViewNode: Identifiable, Hashable, Sendable {
    var id: String
    var kind: PluginViewKind
    var children: [PluginViewNode]
    /// What a button is for, when its plugin said: `create`, `more` and so on.
    var icon: String? = nil
    /// Subtle icon beside a list item's detail or due date (`repeat`).
    var itemIcon: String? = nil
    /// Leading icon, extra detail text, and trailing marks on a chip control.
    var chip: PluginChipView? = nil
    /// Panel node ID embedded inside this trigger's popover, if any.
    var attachedPopover: String? = nil
    /// Whether this panel is embedded inside a trigger's popover and skipped inline.
    var isAttachedPanel: Bool = false
    /// Whether this panel's checkbox inputs draw as a horizontal pill strip.
    var isPillStrip: Bool = false
}

enum PluginViewKind: Hashable, Sendable {
    /// Something this app has no way to draw yet.
    case unsupported
    case panel(label: String?)
    case text(String)
    case markdown(String)
    case button(label: String)
    case list(label: String, reorder: Bool, selected: String?, opensOnClick: Bool)
    case item(
        label: String,
        detail: String?,
        checked: Bool?,
        warning: String?,
        color: String?,
        avatar: PluginAvatarView?,
        statusLabel: String?,
        statusColor: String?
    )
    case virtualList(label: String, rows: Int)
    case table(label: String, columns: [PluginTableColumnView])
    case row(cells: [String])
    case form(label: String, submit: String, required: [String])
    case input(label: String, value: PluginInputValueView, choices: [PluginChoiceView])
    case nameField(label: String, value: String)
    case menu(label: String)
    case menuItem(label: String, enabled: Bool)
    case separator
    case board(label: String)
    case boardColumn(label: String)
    case card(label: String, detail: String?)
    case calendar(label: String, mode: String, date: String)
    case entry(title: String, start: String, end: String?, color: String?)
    case heading(text: String, level: String, detail: String?, icon: String?)
    case empty(title: String, detail: String?, icon: String?)
    case split(firstWidth: Int)
    case sidePanel(label: String, width: Int)
    case avatar(PluginAvatarView)
    case pill(label: String, avatar: PluginAvatarView?, open: Bool)
    case editable(label: String, value: String, style: String, focus: Bool, icon: String?)
    case datePicker(label: String, value: String?)
    case picker(label: String, options: [PluginPickerOptionView], chosen: String?)
    case groupedPicker(
        label: String,
        search: String,
        sections: [PluginGroupedPickerSectionView],
        chosen: String?
    )
    case conversation(label: String)
    case message(author: String, label: String, text: String, detail: String?, warning: String?)
    case activity(title: String, state: String)
    case composer(label: String, value: String, send: String, stop: String?)
    case popover(label: String, anchor: String)
    case column(width: Int)
    case section(title: String, count: Int?, open: Bool?)
    case linkRow(title: String, subtitle: String?, state: String?, chip: String?, detail: String?)
    case host(PluginHostKindView)

    var kindName: String {
        switch self {
        case .unsupported: return "unsupported"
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

extension PluginViewNode {
    func descendantInputNodeIDs() -> [String] {
        var result: [String] = []
        func visit(_ node: PluginViewNode) {
            switch node.kind {
            case .input, .nameField, .editable, .datePicker, .picker, .groupedPicker, .composer:
                result.append(node.id)
            default:
                break
            }
            for child in node.children { visit(child) }
        }
        visit(self)
        return result
    }
}
