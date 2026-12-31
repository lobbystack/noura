import SwiftUI

/// Renders a plugin's checked view tree with native SwiftUI controls.
struct PluginViewRenderer: View {
    let root: PluginViewNode
    /// The plugin that drew it, which its message box attaches files through.
    var pluginID = ""
    var onEvent: (PluginEvent) -> Void = { _ in }
    var loadRows: ((String, Int, Int) async -> PluginRowsResult)?
    var embedded = false
    var suppressTitle: String? = nil
    var hiddenNodeIDs: Set<String> = []
    var suppressCalendarHeader = false

    @StateObject private var fields = PluginFieldStore()

    var body: some View {
        Group {
            if !embedded, let conversation = root.conversation {
                PluginConversationView(
                    root: root,
                    conversation: conversation,
                    pluginID: pluginID,
                    onEvent: forward,
                    loadRows: loadRows,
                    hiddenNodeIDs: hiddenNodeIDs
                )
            } else if embedded {
                tree
                    .padding(.vertical, 4)
            } else {
                ScrollView {
                    tree
                        .padding(16)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .background(Theme.groupedBackground)
            }
        }
        .environmentObject(fields)
        .onChange(of: root) { _, _ in fields.drew() }
        .onDisappear { PluginFieldStore.sendPending() }
    }

    private func forward(_ event: PluginEvent) {
        switch event {
        case .changed, .named: break
        default: PluginFieldStore.sendPending()
        }
        onEvent(event)
    }

    private var tree: some View {
        let lookup = Self.indexNodes(root)
        return PluginNodeView(
            node: root,
            onEvent: forward,
            loadRows: loadRows,
            listContext: nil,
            boardContext: nil,
            calendarContext: nil,
            suppressTitle: suppressTitle,
            hiddenNodeIDs: hiddenNodeIDs,
            suppressCalendarHeader: suppressCalendarHeader,
            nodesByID: lookup
        )
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private static func indexNodes(_ root: PluginViewNode) -> [String: PluginViewNode] {
        var map: [String: PluginViewNode] = [:]
        func visit(_ node: PluginViewNode) {
            map[node.id] = node
            for child in node.children { visit(child) }
        }
        visit(root)
        return map
    }
}

struct PluginListContext: Hashable {
    let nodeID: String
    let selected: String?
    let opensOnClick: Bool
    let reorder: Bool
}

struct PluginBoardContext: Hashable {
    let nodeID: String
}

struct PluginCalendarContext: Hashable {
    let nodeID: String
}

final class PluginFieldStore: ObservableObject {
    @Published var values: [String: PluginInputValueView] = [:]
    /// Counts the pages drawn, so a field nobody is typing in shows what
    /// the page holds now.
    @Published private(set) var version = 0
    /// Sends what each field holds that hasn't been sent.
    private var pending: [String: () -> Void] = [:]
    private static let stores = NSHashTable<PluginFieldStore>.weakObjects()

    init() { Self.stores.add(self) }

    func hold(_ id: String, _ send: @escaping () -> Void) { pending[id] = send }
    func release(_ id: String) { pending[id] = nil }
    func drew() { version &+= 1 }

    /// Sends every unsent field. Call it before an event that can put
    /// another object on the page, or the text lands in that one.
    static func sendPending() {
        for store in stores.allObjects {
            let sends = store.pending.values
            store.pending = [:]
            sends.forEach { $0() }
        }
    }

    func value(for id: String, fallback: PluginInputValueView) -> PluginInputValueView {
        values[id] ?? fallback
    }

    func set(_ id: String, _ value: PluginInputValueView) {
        values[id] = value
    }
}

struct PluginNodeView: View {
    let node: PluginViewNode
    let onEvent: (PluginEvent) -> Void
    let loadRows: ((String, Int, Int) async -> PluginRowsResult)?
    var listContext: PluginListContext?
    var boardContext: PluginBoardContext?
    var calendarContext: PluginCalendarContext?
    var suppressTitle: String? = nil
    var hiddenNodeIDs: Set<String> = []
    var suppressCalendarHeader = false
    /// When true, renders a panel even if it's attached to a chip popover.
    var allowAttachedPanel = false
    /// Nodes by ID for resolving `attachedPopover` panels within a view.
    var nodesByID: [String: PluginViewNode] = [:]

    @EnvironmentObject private var fields: PluginFieldStore

    var body: some View {
        if hiddenNodeIDs.contains(node.id) || (node.isAttachedPanel && !allowAttachedPanel) {
            EmptyView()
        } else {
            nodeContent
        }
    }

    @ViewBuilder
    private var nodeContent: some View {
        switch node.kind {
        case .unsupported:
            ContentUnavailableView(L10n.tr("Open this on a computer to see it."), systemImage: "desktopcomputer")
        case .panel, .column, .popover, .sidePanel:
            if case .panel = node.kind, node.isPillStrip {
                PluginPillStripView(node: node, onEvent: onEvent)
            } else {
                VStack(alignment: .leading, spacing: 12) {
                    if case .sidePanel(_, let width) = node.kind, width > 0 {
                        EmptyView()
                    }
                    ForEach(node.children) { child in
                        PluginNodeView(
                            node: child,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            listContext: listContext,
                            boardContext: boardContext,
                            calendarContext: calendarContext,
                            suppressTitle: suppressTitle,
                            hiddenNodeIDs: hiddenNodeIDs,
                            suppressCalendarHeader: suppressCalendarHeader,
                            nodesByID: nodesByID
                        )
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        case .split:
            VStack(alignment: .leading, spacing: 12) {
                ForEach(Array(node.children.enumerated()), id: \.element.id) { index, child in
                    if index == 1 && !hiddenNodeIDs.contains(child.id) {
                        Divider()
                    }
                    PluginNodeView(
                        node: child,
                        onEvent: onEvent,
                        loadRows: loadRows,
                        suppressTitle: suppressTitle,
                        hiddenNodeIDs: hiddenNodeIDs,
                        suppressCalendarHeader: suppressCalendarHeader
                    )
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        case .section(let title, let count, let open):
            VStack(alignment: .leading, spacing: 8) {
                if open == nil {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text(title)
                            .font(.headline)
                        if let count {
                            Text("\(count)")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                } else {
                    Button {
                        onEvent(.pressed(node: node.id))
                    } label: {
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            Text(title)
                                .font(.headline)
                                .foregroundStyle(.primary)
                            if let count {
                                Text("\(count)")
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Image(systemName: open == true ? "chevron.down" : "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                        }
                    }
                    .buttonStyle(.plain)
                }
                if open != false {
                    ForEach(node.children) { child in
                        PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        case .heading(let text, let level, let detail, let icon):
            let hideTitle = level == "page" && suppressTitle?.caseInsensitiveCompare(text) == .orderedSame
            let buttonChildren = node.children.filter {
                guard !hiddenNodeIDs.contains($0.id) else { return false }
                if case .button = $0.kind { return true }
                return false
            }
            let otherChildren = node.children.filter {
                guard !hiddenNodeIDs.contains($0.id) else { return false }
                if case .button = $0.kind { return false }
                return true
            }
            if level == "section" {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        if let icon { Image(systemName: PluginIcon.symbol(icon)).foregroundStyle(.secondary) }
                        Text(text).font(PluginIcon.headingFont(level))
                        if let detail {
                            Text(detail)
                                .font(.subheadline.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                    }
                    ForEach(node.children) { child in
                        PluginNodeView(
                            node: child,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            hiddenNodeIDs: hiddenNodeIDs,
                            suppressCalendarHeader: suppressCalendarHeader
                        )
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    if !hideTitle {
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            if let icon { Image(systemName: PluginIcon.symbol(icon)).foregroundStyle(.secondary) }
                            Text(text).font(PluginIcon.headingFont(level))
                            if let detail, level == "period" {
                                Text(detail)
                                    .font(.headline.weight(.regular))
                                    .foregroundStyle(.secondary)
                            }
                        }
                        if let detail, level != "period" {
                            Text(detail).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                    if !buttonChildren.isEmpty {
                        HStack(spacing: 8) {
                            ForEach(buttonChildren) { child in
                                PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                                    .controlSize(.small)
                            }
                            Spacer(minLength: 0)
                        }
                    }
                    ForEach(otherChildren) { child in
                        PluginNodeView(
                            node: child,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            hiddenNodeIDs: hiddenNodeIDs,
                            suppressCalendarHeader: suppressCalendarHeader
                        )
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        case .text(let text):
            Text(text)
                .font(.body)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        case .markdown(let markdown):
            MarkdownText(markdown: markdown)
        case .button(let label):
            if let menu = node.children.first {
                Menu {
                    ForEach(menu.children) { PluginMenuItemView(node: $0, onEvent: onEvent) }
                } label: {
                    PluginButtonLabel(label: label, icon: node.icon)
                }
                .buttonStyle(.bordered)
            } else {
                Button {
                    onEvent(.pressed(node: node.id))
                } label: {
                    PluginButtonLabel(label: label, icon: node.icon)
                }
                .buttonStyle(.bordered)
            }
        case .pill(let label, let avatar, let open):
            Button {
                onEvent(.pressed(node: node.id))
            } label: {
                HStack(spacing: 6) {
                    if let avatar { PluginAvatarBadge(avatar: avatar, size: 20) }
                    Text(label)
                    Image(systemName: open ? "chevron.down" : "chevron.right")
                        .font(.caption.weight(.semibold))
                }
                .font(.subheadline.weight(.medium))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(Capsule(style: .continuous).fill(Theme.subtleFill))
            }
            .buttonStyle(.plain)
        case .list(let label, let reorder, let selected, let opensOnClick):
            let context = PluginListContext(
                nodeID: node.id,
                selected: selected,
                opensOnClick: opensOnClick,
                reorder: reorder
            )
            VStack(alignment: .leading, spacing: 0) {
                if !node.children.isEmpty {
                    ForEach(Array(node.children.enumerated()), id: \.element.id) { index, child in
                        PluginNodeView(
                            node: child,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            listContext: context,
                            boardContext: boardContext,
                            calendarContext: calendarContext
                        )
                        .padding(.vertical, 8)
                        .padding(.horizontal, 8)
                        .background(
                            RoundedRectangle(cornerRadius: 8, style: .continuous)
                                .fill(selected == child.id ? Theme.subtleFill : .clear)
                        )
                        if index < node.children.count - 1 { Divider() }
                    }
                } else {
                    Text(L10n.tr("Nothing here yet."))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .padding(8)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
            .padding(.vertical, 4)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.cardBackground)
            )
        case .item(let label, let detail, let checked, let warning, let color, let avatar, let statusLabel, let statusColor):
            let row = PluginRowItem(
                id: node.id,
                label: label,
                detail: detail,
                checked: checked,
                warning: warning,
                color: color,
                avatar: avatar,
                statusLabel: statusLabel,
                statusColor: statusColor,
                itemIcon: node.itemIcon
            )
            if let listContext {
                PluginListRow(
                    row: row,
                    selected: listContext.selected == node.id,
                    onSelect: {
                        onEvent(.selected(node: listContext.nodeID, item: node.id))
                        if listContext.opensOnClick {
                            onEvent(.activated(node: listContext.nodeID, item: node.id))
                        }
                    },
                    onCheck: {
                        onEvent(.checked(node: listContext.nodeID, item: node.id, checked: !(checked ?? false)))
                    }
                )
            } else {
                PluginListRow(row: row, selected: false, onSelect: {
                    onEvent(.pressed(node: node.id))
                }, onCheck: nil)
            }
        case .virtualList(let label, let rows):
            PluginVirtualListView(
                nodeID: node.id,
                label: label,
                total: rows,
                onEvent: onEvent,
                loadRows: loadRows
            )
        case .table(let label, let columns):
            VStack(alignment: .leading, spacing: 6) {
                if !columns.isEmpty {
                    HStack(alignment: .firstTextBaseline) {
                        ForEach(columns, id: \.id) { column in
                            Button {
                                onEvent(.sorted(node: node.id, column: column.id))
                            } label: {
                                HStack(spacing: 3) {
                                    Text(column.title)
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(.secondary)
                                    if let sorted = column.sorted {
                                        Image(systemName: sorted == "descending" ? "chevron.down" : "chevron.up")
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                }
            }
            .accessibilityLabel(label)
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.cardBackground)
            )
        case .row(let cells):
            HStack(alignment: .top, spacing: 8) {
                ForEach(Array(cells.enumerated()), id: \.offset) { _, cell in
                    Text(cell)
                        .font(.subheadline)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.vertical, 2)
        case .form(let label, let submit, let required):
            PluginFormView(
                node: node,
                label: label,
                submitLabel: submit,
                onEvent: onEvent,
                loadRows: loadRows
            )
            .environmentObject(fields)
            .accessibilityLabel(required.isEmpty ? label : "\(label), required: \(required.joined(separator: ", "))")
        case .input(let label, let value, let choices):
            PluginInputView(
                nodeID: node.id,
                label: label,
                initialValue: value,
                choices: choices,
                onEvent: onEvent
            )
        case .nameField(let label, let value):
            PluginNameFieldView(nodeID: node.id, label: label, initialValue: value, onEvent: onEvent)
        case .menu(let label):
            Menu(label) {
                ForEach(node.children) { child in
                    PluginMenuItemView(node: child, onEvent: onEvent)
                }
            }
        case .menuItem(let label, let enabled):
            Button(label) {
                onEvent(.chosen(node: node.id))
            }
            .disabled(!enabled)
        case .separator:
            Divider()
        case .board(let label):
            let context = PluginBoardContext(nodeID: node.id)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 12) {
                    ForEach(node.children) { column in
                        PluginNodeView(
                            node: column,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            boardContext: context
                        )
                        .frame(width: 260, alignment: .leading)
                    }
                }
            }
            .accessibilityLabel(label)
        case .boardColumn(let label):
            VStack(alignment: .leading, spacing: 8) {
                Text(label)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.secondary)
                ForEach(node.children) { child in
                    PluginNodeView(
                        node: child,
                        onEvent: onEvent,
                        loadRows: loadRows,
                        boardContext: boardContext
                    )
                }
            }
            .padding(10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Color(uiColor: .tertiarySystemFill))
            )
        case .card(let label, let detail):
            Button {
                if let boardContext {
                    onEvent(.selected(node: boardContext.nodeID, item: node.id))
                } else {
                    onEvent(.pressed(node: node.id))
                }
            } label: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(label)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(.primary)
                        .multilineTextAlignment(.leading)
                    if let detail {
                        Text(detail).font(.caption).foregroundStyle(.secondary)
                    }
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Theme.cardBackground)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(Theme.cardStroke, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
        case .calendar(let label, let mode, let date):
            let context = PluginCalendarContext(nodeID: node.id)
            VStack(alignment: .leading, spacing: 10) {
                if !suppressCalendarHeader {
                    HStack {
                        Text(label).font(.headline)
                        Spacer()
                        Text("\(mode) · \(date)").font(.subheadline).foregroundStyle(.secondary)
                    }
                }
                if node.children.isEmpty {
                    QuietEmptyRow(text: L10n.tr("No events in this period."))
                } else {
                    ForEach(Array(node.children.enumerated()), id: \.element.id) { index, child in
                        PluginNodeView(
                            node: child,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            calendarContext: context,
                            hiddenNodeIDs: hiddenNodeIDs,
                            suppressCalendarHeader: suppressCalendarHeader
                        )
                        if index < node.children.count - 1 {
                            Divider()
                        }
                    }
                }
            }
            .padding(14)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.cardBackground)
            )
        case .entry(let title, let start, let end, let color):
            Button {
                if let calendarContext {
                    onEvent(.selected(node: calendarContext.nodeID, item: node.id))
                } else {
                    onEvent(.pressed(node: node.id))
                }
            } label: {
                HStack(alignment: .top, spacing: 10) {
                    RoundedRectangle(cornerRadius: 2, style: .continuous)
                        .fill(Theme.tint(named: color ?? "indigo"))
                        .frame(width: 3)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(title).font(.subheadline.weight(.medium)).foregroundStyle(.primary)
                        Text(end.map { "\(start) – \($0)" } ?? start)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer(minLength: 0)
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            .buttonStyle(.plain)
        case .empty(let title, let detail, let icon):
            VStack(spacing: 6) {
                if let icon {
                    Image(systemName: PluginIcon.symbol(icon))
                        .font(.title2)
                        .foregroundStyle(.secondary)
                }
                Text(title).font(.headline)
                if let detail {
                    Text(detail)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 24)
        case .avatar(let avatar):
            PluginAvatarBadge(avatar: avatar, size: 36)
        case .editable(let label, let value, let style, let focus, let icon):
            PluginEditableView(
                nodeID: node.id,
                label: label,
                initialValue: value,
                style: style,
                focus: focus,
                icon: icon,
                onEvent: onEvent
            )
        case .datePicker(let label, let value):
            PluginDatePickerView(
                nodeID: node.id,
                label: label,
                initialValue: value,
                chip: node.chip,
                attachedPanel: node.attachedPopover.flatMap { nodesByID[$0] },
                nodesByID: nodesByID,
                loadRows: loadRows,
                onEvent: onEvent
            )
        case .picker(let label, let options, let chosen):
            PluginPickerView(
                nodeID: node.id,
                label: label,
                options: options,
                chosen: chosen,
                chip: node.chip,
                attachedPanel: node.attachedPopover.flatMap { nodesByID[$0] },
                nodesByID: nodesByID,
                loadRows: loadRows,
                onEvent: onEvent
            )
        case .groupedPicker(let label, let search, let sections, let chosen):
            PluginGroupedPickerView(
                nodeID: node.id,
                label: label,
                searchPlaceholder: search,
                sections: sections,
                chosen: chosen,
                onEvent: onEvent
            )
        case .conversation(let label):
            VStack(alignment: .leading, spacing: 10) {
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
        case .message(let author, let label, let text, let detail, let warning):
            PluginMessageView(
                node: node, isYou: author == "you", label: label, text: text, detail: detail, warning: warning
            )
        case .activity(let title, let state):
            PluginActivityView(title: title, state: state, hasDetails: !node.children.isEmpty) {
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
                }
            }
        case .composer:
            PluginComposerView(node: node, pluginID: "", onEvent: onEvent)
        case .linkRow(let title, let subtitle, let state, let chip, let detail):
            Button {
                onEvent(.pressed(node: node.id))
            } label: {
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            if let state {
                                Image(systemName: PluginIcon.activitySymbol(state))
                                    .foregroundStyle(PluginIcon.activityTint(state))
                            }
                            Text(title).font(.body).foregroundStyle(Theme.brand)
                        }
                        if let subtitle { Text(subtitle).font(.caption).foregroundStyle(.secondary) }
                    }
                    Spacer(minLength: 8)
                    if let chip { StatusChip(title: chip, tint: Theme.brand) }
                    if let detail { Text(detail).font(.caption).foregroundStyle(.secondary) }
                    Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        case .host(let kind):
            PluginHostNodeView(kind: kind)
        }
    }
}

private struct PluginButtonLabel: View {
    let label: String
    let icon: String?

    var body: some View {
        switch icon {
        case "create": Label(label, systemImage: "plus")
        case "repeat": Label(label, systemImage: "repeat")
        case "previous": Image(systemName: "chevron.left").accessibilityLabel(label)
        case "next": Image(systemName: "chevron.right").accessibilityLabel(label)
        case "more": Image(systemName: "ellipsis").accessibilityLabel(label)
        default: Text(label)
        }
    }
}

struct PluginMenuItemView: View {
    let node: PluginViewNode
    let onEvent: (PluginEvent) -> Void

    var body: some View {
        switch node.kind {
        case .menuItem(let label, let enabled):
            Button(label) { onEvent(.chosen(node: node.id)) }
                .disabled(!enabled)
        case .separator:
            Divider()
        default:
            EmptyView()
        }
    }
}

private struct PluginListRow: View {
    let row: PluginRowItem
    let selected: Bool
    let onSelect: () -> Void
    let onCheck: (() -> Void)?

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            if let checked = row.checked {
                Button {
                    onCheck?()
                } label: {
                    Image(systemName: checked ? "checkmark.circle.fill" : "circle")
                        .font(.system(size: 20))
                        .foregroundStyle(checked ? Theme.tint(named: "green") : Color.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(checked ? L10n.tr("Mark not done") : L10n.tr("Mark done"))
            } else if let avatar = row.avatar {
                PluginAvatarBadge(avatar: avatar, size: 24)
            } else if let color = row.color {
                Circle().fill(Theme.tint(named: color)).frame(width: 9, height: 9)
            }
            Button(action: onSelect) {
                HStack(alignment: .center, spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(row.label)
                            .font(.body)
                            .foregroundStyle(.primary)
                            .strikethrough(row.checked == true)
                            .multilineTextAlignment(.leading)
                        if let detail = row.detail {
                            HStack(spacing: 4) {
                                Text(detail)
                                if row.itemIcon == "repeat" {
                                    Image(systemName: "repeat")
                                        .font(.caption2)
                                        .accessibilityHidden(true)
                                }
                            }
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        } else if row.itemIcon == "repeat" {
                            Image(systemName: "repeat")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                                .accessibilityHidden(true)
                        }
                        if let warning = row.warning {
                            Text(warning).font(.caption).foregroundStyle(Theme.tint(named: "orange"))
                        }
                    }
                    Spacer(minLength: 8)
                    if let statusLabel = row.statusLabel {
                        HStack(spacing: 4) {
                            Circle()
                                .fill(Theme.tint(named: row.statusColor ?? "gray"))
                                .frame(width: 8, height: 8)
                            Text(statusLabel).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }
}

private struct PluginFormView: View {
    let node: PluginViewNode
    let label: String
    let submitLabel: String
    let onEvent: (PluginEvent) -> Void
    let loadRows: ((String, Int, Int) async -> PluginRowsResult)?

    @EnvironmentObject private var fields: PluginFieldStore

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(label).font(.headline)
            ForEach(node.children) { child in
                PluginNodeView(node: child, onEvent: onEvent, loadRows: loadRows)
            }
            Button(submitLabel) {
                let ids = node.descendantInputNodeIDs()
                let fieldsList = collectDefaults(node: node).map { id, fallback in
                    PluginFieldValue(node: id, value: fields.value(for: id, fallback: fallback))
                }
                _ = ids
                onEvent(.submitted(node: node.id, fields: fieldsList))
            }
            .primaryButton()
        }
        .padding(12)
        .background(
            RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.cardBackground)
        )
    }

    private func collectDefaults(node: PluginViewNode) -> [(String, PluginInputValueView)] {
        var result: [(String, PluginInputValueView)] = []
        func visit(_ node: PluginViewNode) {
            switch node.kind {
            case .input(_, let value, _):
                result.append((node.id, value))
            case .nameField(_, let value):
                result.append((node.id, .text(value)))
            case .editable(_, let value, let style, _, _):
                result.append((node.id, style == "body" ? .multiline(value) : .text(value)))
            case .datePicker(_, let value):
                result.append((node.id, .date(value)))
            case .picker(_, _, let chosen):
                result.append((node.id, .choice(chosen)))
            case .groupedPicker(_, _, _, let chosen):
                result.append((node.id, .choice(chosen)))
            case .composer(_, let value, _, _):
                result.append((node.id, .multiline(value)))
            default:
                break
            }
            for child in node.children { visit(child) }
        }
        visit(node)
        return result
    }
}

struct PluginInputView: View {
    let nodeID: String
    let label: String
    let initialValue: PluginInputValueView
    let choices: [PluginChoiceView]
    let onEvent: (PluginEvent) -> Void

    @EnvironmentObject private var fields: PluginFieldStore
    @State private var text: String
    @State private var checked: Bool
    @State private var chosen: String?
    /// Whether the text was typed here since the page last gave it.
    @State private var typed = false
    /// What was typed and sent, until the page shows it.
    @State private var sent: [String] = []

    init(
        nodeID: String,
        label: String,
        initialValue: PluginInputValueView,
        choices: [PluginChoiceView],
        onEvent: @escaping (PluginEvent) -> Void
    ) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.choices = choices
        self.onEvent = onEvent
        _text = State(initialValue: initialValue.text ?? "")
        _checked = State(initialValue: initialValue.flag ?? false)
        _chosen = State(initialValue: initialValue.choice)
    }

    private var stackedChoice: some View {
        VStack(alignment: .leading, spacing: 4) {
            // Board or Calendar says by itself that it's the view.
            if nodeID != "project-view" {
                Text(label).font(.caption).foregroundStyle(.secondary)
            }
            choicePicker
        }
    }

    private var choicePicker: some View {
        Picker(label, selection: Binding(
            get: { chosen ?? "" },
            set: { newValue in
                let selected: String? = newValue.isEmpty ? nil : newValue
                chosen = selected
                let value = PluginInputValueView.choice(selected)
                fields.set(nodeID, value)
                onEvent(.changed(node: nodeID, value: value))
            }
        )) {
            ForEach(choices) { choice in
                Text(choice.label).tag(choice.id)
            }
        }
        .pickerStyle(.menu)
    }

    var body: some View {
        Group {
            switch initialValue.kind {
            case "checkbox":
                Toggle(label, isOn: Binding(
                    get: { checked },
                    set: { newValue in
                        checked = newValue
                        let value = PluginInputValueView.checkbox(newValue)
                        fields.set(nodeID, value)
                        onEvent(.changed(node: nodeID, value: value))
                    }
                ))
            case "choice":
                // In line with Access and Runs on, the rows below it.
                if nodeID == "orb-effort" {
                    ViewThatFits(in: .horizontal) {
                        HStack {
                            Text(label).accessibilityHidden(true)
                            Spacer()
                            // Or it breaks its text in two before it takes the
                            // room the spacer has.
                            choicePicker.labelsHidden().fixedSize()
                        }
                        stackedChoice
                    }
                } else {
                    stackedChoice
                }
            case "date", "dateTime":
                VStack(alignment: .leading, spacing: 4) {
                    Text(label).font(.caption).foregroundStyle(.secondary)
                    TextField(initialValue.kind == "dateTime" ? "2026-01-01T09:00" : "2026-01-01", text: $text)
                        .textFieldStyle(.roundedBorder)
                        .onSubmit { commitText(dateTime: initialValue.kind == "dateTime") }
                        .onChange(of: text) { _, newValue in
                            if newValue != shown { typed = true }
                            fields.set(nodeID, .date(newValue.isEmpty ? nil : newValue, dateTime: initialValue.kind == "dateTime"))
                        }
                }
            case "multiline":
                VStack(alignment: .leading, spacing: 4) {
                    Text(label).font(.caption).foregroundStyle(.secondary)
                    TextField(label, text: $text, axis: .vertical)
                        .lineLimit(2...5)
                        .textFieldStyle(.roundedBorder)
                        .onChange(of: text) { _, newValue in
                            guard typed || newValue != shown else { return }
                            typed = true
                            sent.append(newValue)
                            fields.hold(nodeID) { typed = false }
                            let value = PluginInputValueView.multiline(newValue)
                            fields.set(nodeID, value)
                            onEvent(.changed(node: nodeID, value: value))
                        }
                }
            default:
                VStack(alignment: .leading, spacing: 4) {
                    if !label.isEmpty {
                        Text(label).font(.caption).foregroundStyle(.secondary)
                    }
                    TextField(label, text: $text)
                        .textFieldStyle(.roundedBorder)
                        .onChange(of: text) { _, newValue in
                            guard typed || newValue != shown else { return }
                            typed = true
                            sent.append(newValue)
                            fields.hold(nodeID) { typed = false }
                            let value = PluginInputValueView.text(newValue)
                            fields.set(nodeID, value)
                            onEvent(.changed(node: nodeID, value: value))
                        }
                }
            }
        }
        .onAppear {
            fields.set(nodeID, initialValue)
        }
        .onChange(of: initialValue) { _, newValue in
            if newValue.kind != "text" && newValue.kind != "multiline" && newValue.kind != "checkbox" && newValue.kind != "choice" && newValue.kind != "date" && newValue.kind != "dateTime" {
                return
            }
            fields.set(nodeID, newValue)
            if typed {
                // The page catches up with what was typed one key at a time.
                if shown == sent.last { sent = []; return }
                if sent.contains(shown) { return }
            }
            mirror()
        }
        .onChange(of: fields.version) { _, _ in if !typed { mirror() } }
    }

    /// The text the page holds.
    private var shown: String { initialValue.text ?? "" }

    private func mirror() {
        typed = false
        sent = []
        text = shown
        checked = initialValue.flag ?? false
        chosen = initialValue.choice
    }

    private func commitText(dateTime: Bool) {
        typed = false
        let value = PluginInputValueView.date(text.isEmpty ? nil : text, dateTime: dateTime)
        fields.set(nodeID, value)
        onEvent(.changed(node: nodeID, value: value))
    }
}

private struct PluginNameFieldView: View {
    let nodeID: String
    let label: String
    let initialValue: String
    let onEvent: (PluginEvent) -> Void

    @EnvironmentObject private var fields: PluginFieldStore
    @State private var text: String
    /// What the field showed when it opened.
    @State private var shown: String

    init(nodeID: String, label: String, initialValue: String, onEvent: @escaping (PluginEvent) -> Void) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.onEvent = onEvent
        _text = State(initialValue: initialValue)
        _shown = State(initialValue: initialValue)
    }

    var body: some View {
        TextField(label, text: $text)
            .textFieldStyle(.roundedBorder)
            .onSubmit {
                let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                fields.set(nodeID, .text(trimmed))
                onEvent(.named(node: nodeID, name: trimmed, over: shown))
            }
            .onChange(of: text) { _, newValue in
                fields.set(nodeID, .text(newValue))
            }
            .onAppear { fields.set(nodeID, .text(initialValue)) }
    }
}

struct PluginEditableView: View {
    let nodeID: String
    let label: String
    let initialValue: String
    let style: String
    let focus: Bool
    let icon: String?
    let onEvent: (PluginEvent) -> Void

    @EnvironmentObject private var fields: PluginFieldStore
    @State private var text: String
    /// Whether the field holds something typed and not sent yet.
    @State private var typed = false
    /// What the field showed when you began to type.
    @State private var over = ""
    @FocusState private var focused: Bool

    init(nodeID: String, label: String, initialValue: String, style: String, focus: Bool, icon: String?, onEvent: @escaping (PluginEvent) -> Void) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.style = style
        self.focus = focus
        self.icon = icon
        self.onEvent = onEvent
        _text = State(initialValue: initialValue)
    }

    var body: some View {
        HStack(spacing: 6) {
            if let icon { Image(systemName: PluginIcon.symbol(icon)).foregroundStyle(.secondary) }
            TextField(style == "add" ? label : label, text: $text, axis: style == "body" ? .vertical : .horizontal)
                .textFieldStyle(.plain)
                .font(style == "title" ? .headline : .body)
                .focused($focused)
                .onSubmit { commit() }
                .onChange(of: text) { shown, newValue in
                    guard typed || newValue != (style == "add" ? "" : initialValue) else { return }
                    if !typed { over = shown }
                    typed = true
                    fields.hold(nodeID) { commit() }
                    if style == "add" { return }
                    let value = style == "body" ? PluginInputValueView.multiline(newValue) : .text(newValue)
                    fields.set(nodeID, value)
                }
                .onChange(of: focused) { _, isFocused in
                    if !isFocused { commit() }
                }
                .onChange(of: fields.version) { _, _ in
                    if !typed, style != "add" { text = initialValue }
                }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Theme.cardBackground)
        )
        .onAppear {
            fields.set(nodeID, style == "body" ? .multiline(initialValue) : .text(initialValue))
            if focus { focused = true }
        }
        .onDisappear { commit() }
        .onLeavingFront {
            if typed, style != "add" { sendText() }
        }
    }

    /// Sends what was typed, once.
    private func commit() {
        guard typed else { return }
        typed = false
        fields.release(nodeID)
        if style == "add" {
            let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { return }
            let value = PluginInputValueView.text(trimmed)
            fields.set(nodeID, value)
            onEvent(.changed(node: nodeID, value: value))
            text = ""
        } else if !sendText() {
            // Nothing new to send, so the field shows what the plugin has now.
            text = initialValue
        }
    }

    /// Sends the text if it's new. What you type next goes over this one.
    @discardableResult
    private func sendText() -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let sends = style == "body" ? text : trimmed
        if sends == over || (style != "body" && trimmed.isEmpty) { return false }
        let value = style == "body" ? PluginInputValueView.multiline(text) : .text(trimmed)
        fields.set(nodeID, value)
        onEvent(.changed(node: nodeID, value: value, over: over))
        over = sends
        return true
    }
}

private func chipSymbol(for name: String) -> String {
    switch name {
    case "repeat": return "repeat"
    case "reminder": return "bell"
    case "clock": return "clock"
    default: return "circle"
    }
}

private struct PluginPillStripView: View {
    let node: PluginViewNode
    let onEvent: (PluginEvent) -> Void

    var body: some View {
        HStack(spacing: 6) {
            ForEach(node.children) { child in
                if case .input(let label, let value, _) = child.kind, value.kind == "checkbox" {
                    let selected = value.flag ?? false
                    let short = String(label.prefix(1)).uppercased()
                    Button {
                        onEvent(.changed(node: child.id, value: .checkbox(!selected)))
                    } label: {
                        Text(short)
                            .font(.caption.weight(.semibold))
                            .frame(width: 30, height: 30)
                            .foregroundStyle(selected ? Color.white : Color.primary)
                            .background(Circle().fill(selected ? Theme.brand : Color(uiColor: .tertiarySystemFill)))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(label)
                    .accessibilityAddTraits(selected ? .isSelected : [])
                }
            }
        }
        .accessibilityElement(children: .contain)
    }
}

private struct PluginDatePickerView: View {
    let nodeID: String
    let label: String
    let initialValue: String?
    var chip: PluginChipView? = nil
    var attachedPanel: PluginViewNode? = nil
    var nodesByID: [String: PluginViewNode] = [:]
    var loadRows: ((String, Int, Int) async -> PluginRowsResult)? = nil
    let onEvent: (PluginEvent) -> Void

    @State private var text: String
    @State private var showingPopover = false

    init(
        nodeID: String,
        label: String,
        initialValue: String?,
        chip: PluginChipView? = nil,
        attachedPanel: PluginViewNode? = nil,
        nodesByID: [String: PluginViewNode] = [:],
        loadRows: ((String, Int, Int) async -> PluginRowsResult)? = nil,
        onEvent: @escaping (PluginEvent) -> Void
    ) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.chip = chip
        self.attachedPanel = attachedPanel
        self.nodesByID = nodesByID
        self.loadRows = loadRows
        self.onEvent = onEvent
        _text = State(initialValue: initialValue ?? "")
    }

    var body: some View {
        HStack(spacing: 6) {
            if let icon = chip?.icon {
                Image(systemName: chipSymbol(for: icon))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
            }
            Text(label)
            Spacer()
            TextField(L10n.tr("Choose a date"), text: $text)
                .multilineTextAlignment(.trailing)
                .frame(maxWidth: 160)
                .onSubmit {
                    let value = PluginInputValueView.date(text.isEmpty ? nil : text)
                    onEvent(.changed(node: nodeID, value: value))
                }
                .onChange(of: initialValue) { _, newValue in text = newValue ?? "" }
            if let detail = chip?.detail, !detail.isEmpty {
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if let marks = chip?.marks, !marks.isEmpty {
                ForEach(Array(marks.enumerated()), id: \.offset) { _, mark in
                    Image(systemName: chipSymbol(for: mark))
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                }
            }
            if let attachedPanel {
                Button {
                    showingPopover = true
                } label: {
                    Image(systemName: "slider.horizontal.3")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(label)
                .popover(isPresented: $showingPopover) {
                    ScrollView {
                        PluginNodeView(
                            node: attachedPanel,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            allowAttachedPanel: true,
                            nodesByID: nodesByID
                        )
                        .padding(16)
                    }
                    .frame(minWidth: 260, maxHeight: 420)
                    .presentationCompactAdaptation(.popover)
                }
            }
        }
    }
}

private struct PluginPickerView: View {
    let nodeID: String
    let label: String
    let options: [PluginPickerOptionView]
    let chosen: String?
    var chip: PluginChipView? = nil
    var attachedPanel: PluginViewNode? = nil
    var nodesByID: [String: PluginViewNode] = [:]
    var loadRows: ((String, Int, Int) async -> PluginRowsResult)? = nil
    let onEvent: (PluginEvent) -> Void

    @State private var showingPopover = false

    var body: some View {
        HStack(spacing: 6) {
            Menu {
                ForEach(options) { option in
                    Button {
                        onEvent(.changed(node: nodeID, value: .choice(option.id)))
                    } label: {
                        if option.id == chosen {
                            Label(option.label, systemImage: "checkmark")
                        } else {
                            Text(option.label)
                        }
                    }
                }
            } label: {
                HStack(spacing: 6) {
                    if let icon = chip?.icon {
                        Image(systemName: chipSymbol(for: icon))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .accessibilityHidden(true)
                    }
                    Text(label).foregroundStyle(.primary)
                    Spacer()
                    if let chosen, let option = options.first(where: { $0.id == chosen }) {
                        HStack(spacing: 5) {
                            if let color = option.color {
                                Circle().fill(Theme.tint(named: color)).frame(width: 8, height: 8)
                            }
                            Text(option.label)
                        }
                        .foregroundStyle(.secondary)
                    } else {
                        Text(L10n.tr("Choose")).foregroundStyle(.secondary)
                    }
                    if let detail = chip?.detail, !detail.isEmpty {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    if let marks = chip?.marks, !marks.isEmpty {
                        ForEach(Array(marks.enumerated()), id: \.offset) { _, mark in
                            Image(systemName: chipSymbol(for: mark))
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                                .accessibilityHidden(true)
                        }
                    }
                    Image(systemName: "chevron.up.chevron.down")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .padding(.vertical, 4)
            }
            if let attachedPanel {
                Button {
                    showingPopover = true
                } label: {
                    Image(systemName: "slider.horizontal.3")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(label)
                .popover(isPresented: $showingPopover) {
                    ScrollView {
                        PluginNodeView(
                            node: attachedPanel,
                            onEvent: onEvent,
                            loadRows: loadRows,
                            allowAttachedPanel: true,
                            nodesByID: nodesByID
                        )
                        .padding(16)
                    }
                    .frame(minWidth: 260, maxHeight: 420)
                    .presentationCompactAdaptation(.popover)
                }
            }
        }
    }
}

private struct PluginGroupedPickerView: View {
    let nodeID: String
    let label: String
    let searchPlaceholder: String
    let sections: [PluginGroupedPickerSectionView]
    let chosen: String?
    let onEvent: (PluginEvent) -> Void

    @State private var query = ""
    @State private var expanded = false

    private var chosenLabel: String? {
        for section in sections {
            if let option = section.options.first(where: { $0.id == chosen }) {
                return option.label
            }
        }
        return nil
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                expanded.toggle()
            } label: {
                HStack {
                    Text(label).foregroundStyle(.primary)
                    Spacer()
                    Text(chosenLabel ?? L10n.tr("Choose")).foregroundStyle(.secondary)
                    Image(systemName: expanded ? "chevron.up" : "chevron.down")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .padding(.vertical, 4)
            }
            .buttonStyle(.plain)
            if expanded {
                TextField(searchPlaceholder, text: $query)
                    .textFieldStyle(.roundedBorder)
                let lowered = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                ForEach(sections) { section in
                    let options = section.options.filter {
                        lowered.isEmpty || $0.label.lowercased().contains(lowered) || $0.id.lowercased().contains(lowered)
                    }
                    if !options.isEmpty {
                        Text(section.heading)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                        ForEach(options) { option in
                            Button {
                                expanded = false
                                onEvent(.changed(node: nodeID, value: .choice(option.id)))
                            } label: {
                                HStack {
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(option.label).foregroundStyle(.primary)
                                        if let detail = option.detail {
                                            Text(detail).font(.caption).foregroundStyle(.secondary)
                                        }
                                    }
                                    Spacer()
                                    if option.id == chosen {
                                        Image(systemName: "checkmark").foregroundStyle(Theme.brand)
                                    }
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
        }
    }
}

private struct PluginVirtualListView: View {
    let nodeID: String
    let label: String
    let total: Int
    let onEvent: (PluginEvent) -> Void
    let loadRows: ((String, Int, Int) async -> PluginRowsResult)?

    private static let batch = 64

    @State private var rows: [Int: PluginRowItem] = [:]
    @State private var nextStart = 0
    @State private var loading = false
    @State private var finished = false
    @State private var problem: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(label).font(.subheadline.weight(.semibold))
                Spacer()
                Text("\(total)").font(.caption).foregroundStyle(.secondary)
            }
            if let problem {
                Text(problem).font(.caption).foregroundStyle(.red)
            }
            if total == 0 {
                Text(L10n.tr("Nothing here yet.")).font(.subheadline).foregroundStyle(.secondary).padding(.vertical, 8)
            } else {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(0..<min(total, max(rows.count, Self.batch)), id: \.self) { index in
                        if let row = rows[index] {
                            PluginListRow(
                                row: row,
                                selected: false,
                                onSelect: {
                                    onEvent(.selected(node: nodeID, item: row.id))
                                },
                                onCheck: row.checked == nil ? nil : {
                                    onEvent(.checked(node: nodeID, item: row.id, checked: !(row.checked ?? false)))
                                }
                            )
                            .padding(.vertical, 6)
                            .onAppear {
                                if index >= nextStart - 8 { Task { await loadNext() } }
                            }
                        } else {
                            HStack {
                                Text("").frame(maxWidth: .infinity, alignment: .leading)
                                ProgressView().controlSize(.small)
                            }
                            .frame(height: 36)
                        }
                        if index < total - 1 { Divider() }
                    }
                }
            }
            if loading {
                ProgressView().frame(maxWidth: .infinity).padding(.vertical, 6)
            }
        }
        .padding(10)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.cardBackground)
        )
        .task(id: nodeID) {
            rows = [:]
            nextStart = 0
            finished = false
            problem = nil
            await loadNext()
        }
    }

    private func loadNext() async {
        guard !loading, !finished, let loadRows else { return }
        loading = true
        defer { loading = false }
        let start = nextStart
        let result = await loadRows(nodeID, start, Self.batch)
        if let error = result.error {
            problem = error
            finished = true
            return
        }
        for (offset, item) in result.rows.enumerated() {
            if let item { rows[start + offset] = item }
        }
        nextStart = start + Self.batch
        if nextStart >= total || result.rows.count < Self.batch {
            finished = true
        }
    }
}

private struct PluginAvatarBadge: View {
    let avatar: PluginAvatarView
    let size: CGFloat

    var body: some View {
        let color = avatar.color.map { Theme.tint(named: $0) } ?? Theme.brand
        ZStack {
            Circle().fill(color.opacity(0.18))
            if let text = avatar.text, let first = text.first {
                Text(String(first).uppercased())
                    .font(.system(size: size * 0.44, weight: .semibold))
                    .foregroundStyle(color)
            } else {
                Image("OrbIcon")
                    .renderingMode(.template)
                    .resizable()
                    .scaledToFit()
                    .frame(width: size * 0.56, height: size * 0.56)
                    .foregroundStyle(color)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

enum PluginIcon {
    static func symbol(_ name: String) -> String {
        switch name.lowercased() {
        case "calendar": return "calendar"
        case "done": return "checkmark.circle"
        case "folder": return "folder"
        case "note": return "note.text"
        case "tasks": return "checklist"
        case "person": return "person"
        default: return "circle"
        }
    }

    static func headingFont(_ level: String) -> Font {
        switch level {
        case "page": return .title.bold()
        case "section": return .title3.bold()
        case "period": return .headline
        default: return .headline
        }
    }

    static func activitySymbol(_ state: String) -> String {
        switch state {
        case "waiting": return "hourglass"
        case "running": return "ellipsis.circle"
        case "done": return "checkmark.circle"
        case "failed": return "exclamationmark.triangle"
        case "denied": return "hand.raised"
        case "stopped": return "stop.circle"
        default: return "circle"
        }
    }

    static func activityTint(_ state: String) -> Color {
        switch state {
        case "done": return Theme.tint(named: "green")
        case "failed", "denied": return Theme.tint(named: "orange")
        case "running", "waiting": return Theme.brand
        default: return .secondary
        }
    }
}

#if DEBUG
extension PluginViewNode {
    static let sampleTasksRoot: PluginViewNode = PluginViewNode(
        id: "root",
        kind: .panel(label: "Today"),
        children: [
            PluginViewNode(
                id: "title",
                kind: .heading(text: "Today", level: "page", detail: "2 tasks", icon: nil),
                children: []
            ),
            PluginViewNode(
                id: "list",
                kind: .list(label: "Tasks", reorder: false, selected: nil, opensOnClick: false),
                children: [
                    PluginViewNode(
                        id: "t1",
                        kind: .item(
                            label: "Review weekly plan",
                            detail: "Website refresh",
                            checked: false,
                            warning: nil,
                            color: nil,
                            avatar: nil,
                            statusLabel: nil,
                            statusColor: nil
                        ),
                        children: []
                    ),
                    PluginViewNode(
                        id: "t2",
                        kind: .item(
                            label: "Send design sync notes",
                            detail: "Website refresh",
                            checked: true,
                            warning: nil,
                            color: nil,
                            avatar: nil,
                            statusLabel: nil,
                            statusColor: nil
                        ),
                        children: []
                    )
                ]
            )
        ]
    )
}
#endif
