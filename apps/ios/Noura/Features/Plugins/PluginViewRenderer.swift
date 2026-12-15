import SwiftUI

/// Renders a plugin's `ViewNode` tree with native SwiftUI controls. Every
/// interaction reports the node ID and event name so the bridge can forward it
/// to the plugin running in `plugin-host` (Pulley). The plugin pages in this
/// build use hand-built native screens backed by the store; this renderer is
/// the shared path for plugin-defined views once mobile-ffi delivers them.
struct PluginViewRenderer: View {
    let root: PluginViewNode
    var onEvent: (String, String, String?) -> Void = { _, _, _ in }

    var body: some View {
        ScrollView {
            PluginNodeView(node: root, onEvent: onEvent)
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Theme.groupedBackground)
    }
}

struct PluginNodeView: View {
    let node: PluginViewNode
    let onEvent: (String, String, String?) -> Void

    var body: some View {
        switch node.kind {
        case .panel, .column, .popover, .sidePanel, .split:
            containerView
        case .section(let title, let count, let open):
            VStack(alignment: .leading, spacing: 8) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text(title)
                        .font(.headline)
                    if let count {
                        Text("\(count)")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }
                if open != false {
                    childrenView
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        case .heading(let text, let level, let detail):
            VStack(alignment: .leading, spacing: 4) {
                Text(text)
                    .font(level <= 1 ? .title.bold() : (level == 2 ? .title3.bold() : .headline))
                if let detail {
                    Text(detail)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                if !node.children.isEmpty {
                    childrenView
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        case .text(let text):
            Text(text)
                .font(.body)
                .frame(maxWidth: .infinity, alignment: .leading)
        case .markdown(let markdown):
            Text(markdownText(markdown))
                .frame(maxWidth: .infinity, alignment: .leading)
        case .button(let label):
            Button(label) {
                onEvent(node.id, "tap", nil)
            }
            .buttonStyle(.bordered)
        case .pill(let label, let open):
            Button {
                onEvent(node.id, "tap", nil)
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: open ? "chevron.down" : "chevron.right")
                        .font(.caption.weight(.semibold))
                    Text(label)
                }
                .font(.subheadline.weight(.medium))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(Capsule(style: .continuous).fill(Theme.subtleFill))
            }
            .buttonStyle(.plain)
        case .list(let label, _, let selectedID, _):
            VStack(alignment: .leading, spacing: 0) {
                if !node.children.isEmpty {
                    ForEach(Array(node.children.enumerated()), id: \.element.id) { index, child in
                        PluginNodeView(node: child, onEvent: onEvent)
                            .padding(.vertical, 8)
                            .padding(.horizontal, 4)
                            .background(
                                RoundedRectangle(cornerRadius: 8, style: .continuous)
                                    .fill(selectedID == child.id ? Theme.subtleFill : .clear)
                            )
                        if index < node.children.count - 1 {
                            Divider()
                        }
                    }
                } else {
                    Text("Nothing here yet.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(Theme.cardBackground)
            )
        case .item(let label, let detail, let checked, let warning, let color, let status):
            Button {
                onEvent(node.id, checked != nil ? "toggle" : "tap", nil)
            } label: {
                HStack(alignment: .center, spacing: 10) {
                    if let checked {
                        Image(systemName: checked ? "checkmark.circle.fill" : "circle")
                            .font(.system(size: 20, weight: .regular))
                            .foregroundStyle(checked ? Theme.tint(named: "green") : Color.secondary)
                    } else if let color {
                        Circle()
                            .fill(Theme.tint(named: color))
                            .frame(width: 9, height: 9)
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        Text(label)
                            .font(.body)
                            .foregroundStyle(.primary)
                            .strikethrough(checked == true)
                        if let detail {
                            Text(detail)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        if let warning {
                            Text(warning)
                                .font(.caption)
                                .foregroundStyle(Theme.tint(named: "orange"))
                        }
                    }
                    Spacer(minLength: 8)
                    if let status {
                        Circle()
                            .fill(statusColor(status))
                            .frame(width: 8, height: 8)
                            .accessibilityLabel(status)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        case .board(let label):
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 12) {
                    ForEach(node.children) { column in
                        PluginNodeView(node: column, onEvent: onEvent)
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
                    PluginNodeView(node: child, onEvent: onEvent)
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
                onEvent(node.id, "tap", nil)
            } label: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(label)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(.primary)
                        .multilineTextAlignment(.leading)
                    if let detail {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(Theme.cardBackground)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(Theme.cardStroke, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
        case .calendar(let label, _, let date):
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text(label)
                        .font(.headline)
                    Spacer()
                    Text(date)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent)
                }
            }
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Theme.cardBackground)
            )
        case .entry(let title, let start, let end, let color):
            HStack(alignment: .top, spacing: 10) {
                RoundedRectangle(cornerRadius: 2, style: .continuous)
                    .fill(Theme.tint(named: color ?? "indigo"))
                    .frame(width: 3)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(.subheadline.weight(.medium))
                    Text(end.map { "\(start) – \($0)" } ?? start)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }
            .fixedSize(horizontal: false, vertical: true)
        case .linkRow(let title, let subtitle, let chip, let detail):
            Button {
                onEvent(node.id, "open", nil)
            } label: {
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(title)
                            .font(.body)
                            .foregroundStyle(Theme.brand)
                        if let subtitle {
                            Text(subtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Spacer(minLength: 8)
                    if let chip {
                        StatusChip(title: chip, tint: Theme.brand)
                    }
                    if let detail {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.tertiary)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        case .empty(let title, let detail):
            VStack(spacing: 6) {
                Text(title)
                    .font(.headline)
                if let detail {
                    Text(detail)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                if !node.children.isEmpty {
                    childrenView
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 24)
        case .conversation(let label):
            VStack(alignment: .leading, spacing: 10) {
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent)
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
        case .message(let author, let label, let text, let detail, let warning):
            HStack(alignment: .top, spacing: 10) {
                if author == "user" { Spacer(minLength: 40) }
                VStack(alignment: .leading, spacing: 4) {
                    Text(text)
                        .font(.body)
                        .foregroundStyle(.primary)
                        .textSelection(.enabled)
                    if let detail {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    if let warning {
                        Text(warning)
                            .font(.caption)
                            .foregroundStyle(Theme.tint(named: "orange"))
                    }
                }
                .padding(10)
                .background(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(author == "user" ? Theme.brand : Theme.cardBackground)
                )
                .foregroundStyle(author == "user" ? Color.white : Color.primary)
                if author != "user" { Spacer(minLength: 40) }
            }
            .accessibilityElement(children: .combine)
            .accessibilityLabel(label)
        case .composer(let label, let value, let send, let stop):
            PluginComposerRow(nodeID: node.id, label: label, initialValue: value, sendLabel: send, stopLabel: stop, onEvent: onEvent)
        case .input(let label, let value, let choices):
            PluginTextInputRow(nodeID: node.id, label: label, initialValue: value, mode: choices.isEmpty ? "text" : "choice", onEvent: onEvent)
        case .nameField(let label, let value):
            PluginTextInputRow(nodeID: node.id, label: label, initialValue: value, mode: "name", onEvent: onEvent)
        case .editable(let label, let value, _):
            PluginTextInputRow(nodeID: node.id, label: label, initialValue: value, mode: "text", onEvent: onEvent)
        case .form(let label, let submit, _):
            VStack(alignment: .leading, spacing: 10) {
                Text(label)
                    .font(.headline)
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent)
                }
                Button(submit) {
                    onEvent(node.id, "submit", nil)
                }
                .buttonStyle(.borderedProminent)
            }
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Theme.cardBackground)
            )
        case .picker(let label, let options, let chosen):
            Menu {
                ForEach(options, id: \.self) { option in
                    Button(option) {
                        onEvent(node.id, "select", option)
                    }
                }
            } label: {
                HStack {
                    Text(label)
                        .foregroundStyle(.primary)
                    Spacer()
                    Text(chosen ?? "Choose")
                        .foregroundStyle(.secondary)
                    Image(systemName: "chevron.up.chevron.down")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        case .datePicker(let label, let value):
            HStack {
                Text(label)
                Spacer()
                Text(value ?? "Pick a date")
                    .foregroundStyle(.secondary)
            }
        case .table(let label, let columns):
            VStack(alignment: .leading, spacing: 8) {
                if !columns.isEmpty {
                    HStack {
                        ForEach(columns, id: \.self) { column in
                            Text(column)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
                ForEach(node.children) { row in
                    PluginNodeView(node: row, onEvent: onEvent)
                }
            }
            .accessibilityLabel(label)
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(Theme.cardBackground)
            )
        case .row(let cells):
            HStack(alignment: .top) {
                ForEach(Array(cells.enumerated()), id: \.offset) { _, cell in
                    Text(cell)
                        .font(.subheadline)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.vertical, 2)
        case .virtualList(let label, let rows):
            VStack(alignment: .leading, spacing: 4) {
                Text(label)
                    .font(.subheadline.weight(.semibold))
                Text("\(rows) rows load as you scroll.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(Theme.cardBackground)
            )
        case .activity(let title, let state):
            HStack(spacing: 8) {
                Image(systemName: state == "running" ? "ellipsis.circle" : "checkmark.circle")
                    .foregroundStyle(state == "running" ? Theme.brand : Theme.tint(named: "green"))
                Text(title)
                    .font(.subheadline.weight(.medium))
                Spacer()
            }
            if !node.children.isEmpty {
                childrenView
            }
        case .avatar(let text):
            Text(text)
                .font(.subheadline.weight(.semibold))
                .frame(width: 36, height: 36)
                .background(Circle().fill(Theme.subtleFill))
        case .menu(let label):
            Menu(label) {
                ForEach(node.children) { child in
                    PluginNodeView(node: child, onEvent: onEvent)
                }
            }
        case .menuItem(let label, let enabled):
            Button(label) {
                onEvent(node.id, "click", nil)
            }
            .disabled(!enabled)
        case .separator:
            Divider()
        case .groupedPicker(let label, let search):
            Text("\(label) · \(search)")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        case .host:
            EmptyView()
        }
    }

    private var containerView: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(node.children) { child in
                PluginNodeView(node: child, onEvent: onEvent)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var childrenView: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(node.children) { child in
                PluginNodeView(node: child, onEvent: onEvent)
            }
        }
    }

    private func markdownText(_ markdown: String) -> AttributedString {
        (try? AttributedString(markdown: markdown)) ?? AttributedString(markdown)
    }

    private func statusColor(_ status: String) -> Color {
        switch status {
        case "done", "complete": return Theme.tint(named: "green")
        case "blocked", "error": return .red
        case "active", "running": return Theme.brand
        default: return .secondary
        }
    }
}

private struct PluginTextInputRow: View {
    let nodeID: String
    let label: String
    let initialValue: String
    let mode: String
    let onEvent: (String, String, String?) -> Void

    @State private var value: String

    init(nodeID: String, label: String, initialValue: String, mode: String, onEvent: @escaping (String, String, String?) -> Void) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.mode = mode
        self.onEvent = onEvent
        _value = State(initialValue: initialValue)
    }

    var body: some View {
        TextField(label, text: $value)
            .textFieldStyle(.roundedBorder)
            .onSubmit {
                onEvent(nodeID, "change", value)
            }
            .onChange(of: value) { _, newValue in
                if newValue != initialValue {
                    onEvent(nodeID, mode == "name" ? "rename" : "input", newValue)
                }
            }
    }
}

private struct PluginComposerRow: View {
    let nodeID: String
    let label: String
    let initialValue: String
    let sendLabel: String
    let stopLabel: String?
    let onEvent: (String, String, String?) -> Void

    @State private var value: String

    init(nodeID: String, label: String, initialValue: String, sendLabel: String, stopLabel: String?, onEvent: @escaping (String, String, String?) -> Void) {
        self.nodeID = nodeID
        self.label = label
        self.initialValue = initialValue
        self.sendLabel = sendLabel
        self.stopLabel = stopLabel
        self.onEvent = onEvent
        _value = State(initialValue: initialValue)
    }

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            TextField(label, text: $value, axis: .vertical)
                .lineLimit(1...4)
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(Theme.cardBackground)
                )
            Button {
                let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty else { return }
                onEvent(nodeID, "send", trimmed)
                value = ""
            } label: {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.system(size: 30))
            }
            .accessibilityLabel(sendLabel)
            .disabled(value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
    }
}

#if DEBUG
extension PluginViewNode {
    static let sampleTasksRoot: PluginViewNode = PluginViewNode(
        id: "root",
        kind: .panel(label: "Today"),
        children: [
            PluginViewNode(id: "title", kind: .heading(text: "Today", level: 1, detail: "2 tasks"), children: []),
            PluginViewNode(
                id: "list",
                kind: .list(label: "Tasks", reorder: false, selectedID: nil, opensOnClick: false),
                children: [
                    PluginViewNode(id: "t1", kind: .item(label: "Review weekly plan", detail: "Website refresh", checked: false, warning: nil, color: nil, status: nil), children: []),
                    PluginViewNode(id: "t2", kind: .item(label: "Send design sync notes", detail: "Website refresh", checked: true, warning: nil, color: nil, status: nil), children: [])
                ]
            )
        ]
    )
}
#endif
