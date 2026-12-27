import SwiftUI

// MARK: - Shared Apple-style sheet chrome

private enum DetailsSheetMetrics {
    static var cardCornerRadius: CGFloat {
        if #available(iOS 26.0, *) { return 22 }
        return 14
    }

    static var groupedBackground: Color {
        Color(uiColor: .systemGroupedBackground)
    }

    static var cardBackground: Color {
        Color(uiColor: .secondarySystemGroupedBackground)
    }

    static func formattedFullDate(_ date: Date) -> String {
        DateText.label(date, "yMMMMEEEEd")
    }

    static func formattedDateRange(start: Date, end: Date, isAllDay: Bool, calendar: Calendar = .current) -> String {
        if isAllDay {
            let first = calendar.startOfDay(for: start)
            let last = calendar.startOfDay(for: end)
            if last > first {
                let range = DateIntervalFormatter()
                range.locale = L10n.locale
                range.calendar = calendar
                range.dateTemplate = "yMMMEEEd"
                return DateText.capitalized(range.string(from: first, to: last))
            }
            return formattedFullDate(first)
        }
        return formattedFullDate(start)
    }

    static func parseISODate(_ raw: String?) -> Date? {
        guard let raw, !raw.isEmpty else { return nil }
        return CalendarEntryParser.parseDay(raw)
    }

    static func isoDateString(_ date: Date) -> String {
        CalendarMonthHelper.dayKey(for: date)
    }
}

private struct DetailsHeroHeader: View {
    let accentColor: Color
    let title: String
    let primarySubtitle: String?
    let secondarySubtitle: String?

    var body: some View {
        HStack(alignment: .center, spacing: 14) {
            RoundedRectangle(cornerRadius: 2.5, style: .continuous)
                .fill(accentColor)
                .frame(width: 4.5)
                .padding(.vertical, 2)

            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                    .font(.system(size: 27, weight: .bold))
                    .foregroundStyle(.primary)
                    .fixedSize(horizontal: false, vertical: true)

                if let primarySubtitle, !primarySubtitle.isEmpty {
                    Text(primarySubtitle)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }

                if let secondarySubtitle, !secondarySubtitle.isEmpty {
                    Text(secondarySubtitle)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, 4)
        .padding(.top, 4)
        .padding(.bottom, 6)
    }
}

private struct DetailsCard<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        VStack(spacing: 0) {
            content()
        }
        .background(
            RoundedRectangle(cornerRadius: DetailsSheetMetrics.cardCornerRadius, style: .continuous)
                .fill(DetailsSheetMetrics.cardBackground)
        )
        .clipShape(RoundedRectangle(cornerRadius: DetailsSheetMetrics.cardCornerRadius, style: .continuous))
    }
}

private struct DetailsRow<Trailing: View>: View {
    let icon: String
    let title: String
    @ViewBuilder let trailing: () -> Trailing

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: icon)
                .font(.system(size: 16, weight: .regular))
                .foregroundStyle(.secondary)
                .frame(width: 24, alignment: .center)

            Text(title)
                .font(.body)
                .foregroundStyle(.primary)

            Spacer(minLength: 12)

            trailing()
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 50)
    }
}

private struct DetailsRowDivider: View {
    var body: some View {
        Rectangle()
            .fill(Color(uiColor: .separator).opacity(0.45))
            .frame(height: 0.5)
            .padding(.leading, 52)
    }
}

private struct DetailsActionCardButton: View {
    let title: String
    let tint: Color
    let identifier: String?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.body.weight(.medium))
                .foregroundStyle(tint)
                .frame(maxWidth: .infinity)
                .frame(height: 52)
                .background(
                    RoundedRectangle(cornerRadius: DetailsSheetMetrics.cardCornerRadius, style: .continuous)
                        .fill(DetailsSheetMetrics.cardBackground)
                )
                .contentShape(RoundedRectangle(cornerRadius: DetailsSheetMetrics.cardCornerRadius, style: .continuous))
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(identifier ?? "")
    }
}

private struct DetailsPickerValueLabel: View {
    let text: String
    var dotColor: Color? = nil

    var body: some View {
        HStack(spacing: 6) {
            if let dotColor {
                Circle()
                    .fill(dotColor)
                    .frame(width: 10, height: 10)
            }
            Text(text)
                .font(.body)
                .foregroundStyle(.secondary)
                .lineLimit(1)
            Image(systemName: "chevron.up.chevron.down")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(.tertiary)
        }
        .foregroundStyle(.secondary)
    }
}

/// The node `id`. A field you type in also names its task or event after a
/// colon, so what you type stays with it.
private func findNode(_ id: String, in root: PluginViewNode) -> PluginViewNode? {
    firstNode(in: root) { $0.id == id } ?? firstNode(in: root) { $0.id.hasPrefix(id + ":") }
}

private func firstNode(in root: PluginViewNode, where matches: (PluginViewNode) -> Bool) -> PluginViewNode? {
    if matches(root) { return root }
    for child in root.children {
        if let found = firstNode(in: child, where: matches) { return found }
    }
    return nil
}

private func fieldID(_ id: String, in root: PluginViewNode) -> String {
    findNode(id, in: root)?.id ?? id
}

private func textValue(_ id: String, in root: PluginViewNode) -> String? {
    guard let node = findNode(id, in: root) else { return nil }
    switch node.kind {
    case .text(let value), .markdown(let value):
        return value
    case .heading(let text, _, _, _):
        return text
    case .editable(_, let value, _, _, _):
        return value
    default:
        return nil
    }
}

private func choiceField(_ id: String, in root: PluginViewNode) -> (options: [PluginPickerOptionView], selected: String?)? {
    guard let node = findNode(id, in: root) else { return nil }
    switch node.kind {
    case .picker(_, let options, let chosen):
        return (options, chosen ?? options.first?.id)
    case .input(_, let value, let choices):
        let mapped = choices.map { PluginPickerOptionView(id: $0.id, label: $0.label, color: nil) }
        return (mapped, value.choice ?? mapped.first?.id)
    default:
        return nil
    }
}

private func dateValue(_ id: String, in root: PluginViewNode) -> String? {
    guard let node = findNode(id, in: root) else { return nil }
    switch node.kind {
    case .datePicker(_, let value):
        return value
    case .input(_, let value, _):
        return value.date
    default:
        return nil
    }
}

private func boolValue(_ id: String, in root: PluginViewNode) -> Bool {
    guard let node = findNode(id, in: root),
          case .input(_, let value, _) = node.kind else {
        return false
    }
    return value.flag ?? false
}

// MARK: - Calendar Event & Task Details Sheet (Apple Calendar style)

struct CalendarEntryDetailsSheet: View {
    let popover: PluginViewNode
    let entry: ParsedCalendarEntry?
    let onEvent: (PluginEvent) -> Void
    let onClose: () -> Void
    let onOpenEntry: () -> Void

    @State private var isEditing = false
    @State private var draftTitle = ""
    @State private var draftNotes = ""
    @State private var didSeedDrafts = false

    private var isEditableEvent: Bool {
        findNode("event-title", in: popover) != nil
    }

    private var eventTitle: String {
        textValue("event-title", in: popover)
            ?? textValue("entry-title", in: popover)
            ?? entry?.title
            ?? L10n.tr("Details")
    }

    private var calendarChoice: (options: [PluginPickerOptionView], selected: String?)? {
        choiceField("event-calendar", in: popover)
    }

    private var selectedCalendarOption: PluginPickerOptionView? {
        guard let choice = calendarChoice else { return nil }
        return choice.options.first(where: { $0.id == choice.selected }) ?? choice.options.first
    }

    private var accentColor: Color {
        if let optionColor = selectedCalendarOption?.color {
            return Theme.tint(named: optionColor)
        }
        if let entryColor = entry?.colorName {
            return Theme.tint(named: entryColor)
        }
        return Theme.tint(named: "pink")
    }

    private var entryKind: String {
        textValue("entry-kind", in: popover) ?? L10n.tr("Event")
    }

    private var isTaskEntry: Bool {
        // The plugin says it in the app's language.
        ["Task due", "Échéance de tâche", "Vencimiento de tarea"].contains {
            entryKind.caseInsensitiveCompare($0) == .orderedSame
        }
    }

    private var entryWhen: String? {
        textValue("entry-when", in: popover)
    }

    private var entryStatus: String? {
        textValue("entry-status", in: popover)
    }

    private var entryAttendees: String? {
        textValue("entry-attendees", in: popover)
    }

    private var noticeText: String? {
        textValue("details-notice", in: popover) ?? textValue("entry-shared-id", in: popover)
    }

    private var primaryDateSubtitle: String? {
        if let entry {
            return DetailsSheetMetrics.formattedDateRange(
                start: entry.startDate,
                end: entry.endDate,
                isAllDay: entry.isAllDay
            )
        }
        return entryWhen
    }

    private var secondarySubtitle: String? {
        if isEditableEvent {
            if boolValue("event-all-day", in: popover) {
                return L10n.tr("All day")
            }
            if let entry {
                return entry.timeLabel
            }
            return nil
        }
        if let entry {
            return entry.isAllDay ? L10n.tr("All day") : entry.timeLabel
        }
        return entryKind
    }

    var body: some View {
        NavigationStack {
            Group {
                if isEditableEvent && isEditing {
                    eventEditForm
                } else {
                    readDetailsView
                }
            }
            .background(DetailsSheetMetrics.groupedBackground)
            .navigationTitle("")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(role: .cancel) {
                        if isEditing { commitDrafts() }
                        onClose()
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.primary)
                    }
                    .tint(.primary)
                    .accessibilityLabel(L10n.tr("Close"))
                    .accessibilityIdentifier("details-close-button")
                }

                ToolbarItem(placement: .topBarTrailing) {
                    if isEditableEvent {
                        Button(isEditing ? L10n.tr("Done") : L10n.tr("Edit")) {
                            if isEditing {
                                commitDrafts()
                            } else {
                                seedDrafts()
                            }
                            withAnimation(.easeInOut(duration: 0.2)) {
                                isEditing.toggle()
                            }
                        }
                        .fontWeight(.semibold)
                        .accessibilityIdentifier("details-edit-button")
                    } else if findNode("open", in: popover) != nil {
                        Button(L10n.tr("Open")) {
                            onOpenEntry()
                        }
                        .fontWeight(.semibold)
                        .accessibilityIdentifier("details-open-button")
                    }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .interactiveDismissDisabled(isEditing)
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didEnterBackgroundNotification)) { _ in
            if isEditing { commitDrafts() }
        }
        .presentationBackground(DetailsSheetMetrics.groupedBackground)
        .onAppear {
            if !didSeedDrafts {
                seedDrafts()
                didSeedDrafts = true
            }
        }
    }

    private var readDetailsView: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                DetailsHeroHeader(
                    accentColor: accentColor,
                    title: eventTitle,
                    primarySubtitle: primaryDateSubtitle,
                    secondarySubtitle: secondarySubtitle
                )

                VStack(alignment: .leading, spacing: 10) {
                    Text(L10n.tr("Options"))
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(.secondary)
                        .padding(.leading, 8)

                    if isEditableEvent {
                        editableEventOptionCards
                    } else {
                        readOnlyEntryOptionCards
                    }
                }

                if let noticeText, !noticeText.isEmpty {
                    DetailsCard {
                        HStack(alignment: .top, spacing: 10) {
                            Image(systemName: "exclamationmark.triangle")
                                .foregroundStyle(Theme.tint(named: "orange"))
                            Text(noticeText)
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 12)
                    }
                }

                if isEditableEvent {
                    DetailsActionCardButton(
                        title: L10n.tr("Delete event"),
                        tint: .red,
                        identifier: "details-delete-button"
                    ) {
                        onEvent(.pressed(node: "delete-event"))
                        onClose()
                    }
                    .padding(.top, 4)
                } else if findNode("open", in: popover) != nil {
                    DetailsActionCardButton(
                        title: isTaskEntry ? L10n.tr("Open in Tasks") : L10n.tr("Open"),
                        tint: Theme.brand,
                        identifier: "details-primary-open-button"
                    ) {
                        onOpenEntry()
                    }
                    .padding(.top, 4)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, 28)
        }
    }

    @ViewBuilder
    private var editableEventOptionCards: some View {
        if let cal = calendarChoice, !cal.options.isEmpty {
            DetailsCard {
                DetailsRow(icon: "calendar", title: L10n.tr("Calendar")) {
                    Menu {
                        ForEach(cal.options) { option in
                            Button {
                                onEvent(.changed(node: "event-calendar", value: .choice(option.id)))
                            } label: {
                                if option.id == cal.selected {
                                    Label(option.label, systemImage: "checkmark")
                                } else {
                                    Text(option.label)
                                }
                            }
                        }
                    } label: {
                        DetailsPickerValueLabel(
                            text: selectedCalendarOption?.label ?? L10n.tr("Calendar"),
                            dotColor: accentColor
                        )
                    }
                    .tint(.secondary)
                }
            }
        }

        if let notes = textValue("event-notes", in: popover),
           !notes.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            DetailsCard {
                HStack(alignment: .top, spacing: 12) {
                    Image(systemName: "note.text")
                        .font(.system(size: 16))
                        .foregroundStyle(.secondary)
                        .frame(width: 24, alignment: .center)
                        .padding(.top, 2)
                    Text(notes)
                        .font(.body)
                        .foregroundStyle(.primary)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
            }
        }
    }

    @ViewBuilder
    private var readOnlyEntryOptionCards: some View {
        DetailsCard {
            DetailsRow(icon: "calendar", title: L10n.tr("Calendar")) {
                HStack(spacing: 6) {
                    Circle()
                        .fill(accentColor)
                        .frame(width: 10, height: 10)
                    Text(isTaskEntry ? L10n.tr("Tasks") : entryKind)
                        .font(.body)
                        .foregroundStyle(.secondary)
                }
            }
        }

        DetailsCard {
            DetailsRow(
                icon: isTaskEntry ? "calendar.badge.clock" : "clock",
                title: isTaskEntry ? "Due" : "When"
            ) {
                Text(entryWhen ?? primaryDateSubtitle ?? "—")
                    .font(.body)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.trailing)
            }

            if let entryStatus {
                DetailsRowDivider()
                DetailsRow(
                    icon: entryStatus.caseInsensitiveCompare("Done") == .orderedSame
                        ? "checkmark.circle.fill"
                        : "circle",
                    title: L10n.tr("Status")
                ) {
                    Text(entryStatus)
                        .font(.body)
                        .foregroundStyle(.secondary)
                }
            }

            if let entryAttendees {
                DetailsRowDivider()
                DetailsRow(icon: "person.2", title: L10n.tr("Attendees")) {
                    Text(entryAttendees)
                        .font(.body)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.trailing)
                }
            }
        }
    }

    private var eventEditForm: some View {
        let isAllDay = boolValue("event-all-day", in: popover)
        let startDate = DetailsSheetMetrics.parseISODate(dateValue("event-day", in: popover)) ?? entry?.startDate ?? Date()
        let endDate = DetailsSheetMetrics.parseISODate(dateValue("event-last", in: popover)) ?? startDate

        return Form {
            Section {
                TextField(L10n.tr("Title"), text: $draftTitle)
                    .font(.body.weight(.medium))
                    .onSubmit {
                        onEvent(.changed(node: fieldID("event-title", in: popover), value: .text(draftTitle)))
                    }
            }

            Section {
                Toggle(L10n.tr("All day"), isOn: Binding(
                    get: { isAllDay },
                    set: { onEvent(.changed(node: "event-all-day", value: .checkbox($0))) }
                ))

                DatePicker(
                    L10n.tr(isAllDay ? "Starts" : "Date"),
                    selection: Binding(
                        get: { startDate },
                        set: { onEvent(.changed(node: "event-day", value: .date(DetailsSheetMetrics.isoDateString($0)))) }
                    ),
                    displayedComponents: .date
                )

                if isAllDay {
                    DatePicker(
                        L10n.tr("Ends"),
                        selection: Binding(
                            get: { max(startDate, endDate) },
                            set: { onEvent(.changed(node: "event-last", value: .date(DetailsSheetMetrics.isoDateString($0)))) }
                        ),
                        in: startDate...,
                        displayedComponents: .date
                    )
                } else {
                    if let startChoice = choiceField("event-start", in: popover) {
                        Picker(L10n.tr("Starts"), selection: Binding(
                            get: { startChoice.selected ?? startChoice.options.first?.id ?? "" },
                            set: { onEvent(.changed(node: "event-start", value: .choice($0))) }
                        )) {
                            ForEach(startChoice.options) { option in
                                Text(option.label).tag(option.id)
                            }
                        }
                    }
                    if let endChoice = choiceField("event-end", in: popover) {
                        Picker(L10n.tr("Ends"), selection: Binding(
                            get: { endChoice.selected ?? endChoice.options.first?.id ?? "" },
                            set: { onEvent(.changed(node: "event-end", value: .choice($0))) }
                        )) {
                            ForEach(endChoice.options) { option in
                                Text(option.label).tag(option.id)
                            }
                        }
                    }
                }
            }

            if let cal = calendarChoice, !cal.options.isEmpty {
                Section {
                    Picker(L10n.tr("Calendar"), selection: Binding(
                        get: { cal.selected ?? cal.options.first?.id ?? "" },
                        set: { onEvent(.changed(node: "event-calendar", value: .choice($0))) }
                    )) {
                        ForEach(cal.options) { option in
                            Text(option.label).tag(option.id)
                        }
                    }
                }
            }

            Section(L10n.tr("Notes")) {
                TextField(L10n.tr("Notes"), text: $draftNotes, axis: .vertical)
                    .lineLimit(3...8)
                    .onSubmit {
                        onEvent(.changed(node: fieldID("event-notes", in: popover), value: .multiline(draftNotes)))
                    }
            }

            Section {
                Button(role: .destructive) {
                    onEvent(.pressed(node: "delete-event"))
                    onClose()
                } label: {
                    Text(L10n.tr("Delete event"))
                        .frame(maxWidth: .infinity, alignment: .center)
                }
            }
        }
        .scrollContentBackground(.hidden)
    }

    private func seedDrafts() {
        draftTitle = textValue("event-title", in: popover) ?? entry?.title ?? ""
        draftNotes = textValue("event-notes", in: popover) ?? ""
    }

    private func commitDrafts() {
        let currentTitle = textValue("event-title", in: popover) ?? ""
        if draftTitle != currentTitle && !draftTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            onEvent(.changed(node: fieldID("event-title", in: popover), value: .text(draftTitle)))
        }
        let currentNotes = textValue("event-notes", in: popover) ?? ""
        if draftNotes != currentNotes {
            onEvent(.changed(node: fieldID("event-notes", in: popover), value: .multiline(draftNotes)))
        }
    }
}

// MARK: - Tasks Tab Native Task Details Sheet (Apple Calendar / Reminders style)

struct TaskDetailsSheet: View {
    let detailRoot: PluginViewNode
    let onEvent: (PluginEvent) -> Void
    let onClose: () -> Void

    @State private var isEditing = false
    @State private var draftTitle = ""
    @State private var draftDescription = ""
    @State private var draftAssignee = ""
    @State private var newSubtask = ""
    @State private var didSeedDrafts = false

    private var taskTitle: String {
        textValue("selected-title", in: detailRoot) ?? L10n.tr("Task")
    }

    private var statusChoice: (options: [PluginPickerOptionView], selected: String?)? {
        choiceField("selected-status", in: detailRoot)
    }

    private var priorityChoice: (options: [PluginPickerOptionView], selected: String?)? {
        choiceField("selected-priority", in: detailRoot)
    }

    private var listChoice: (options: [PluginPickerOptionView], selected: String?)? {
        choiceField("selected-list", in: detailRoot)
    }

    private var projectChoice: (options: [PluginPickerOptionView], selected: String?)? {
        choiceField("selected-project", in: detailRoot)
    }

    private var dueDate: Date? {
        DetailsSheetMetrics.parseISODate(dateValue("selected-due", in: detailRoot))
    }

    private var selectedStatusLabel: String {
        guard let choice = statusChoice else { return L10n.tr("To do") }
        return choice.options.first(where: { $0.id == choice.selected })?.label ?? L10n.tr("To do")
    }

    private var selectedPriorityOption: PluginPickerOptionView? {
        guard let choice = priorityChoice else { return nil }
        return choice.options.first(where: { $0.id == choice.selected })
    }

    private var accentColor: Color {
        if let colorName = selectedPriorityOption?.color {
            return Theme.tint(named: colorName)
        }
        return Theme.brand
    }

    private var selectedListLabel: String {
        guard let choice = listChoice else { return L10n.tr("No list") }
        return choice.options.first(where: { $0.id == choice.selected })?.label ?? L10n.tr("No list")
    }

    private var selectedProjectLabel: String {
        guard let choice = projectChoice else { return L10n.tr("No project") }
        return choice.options.first(where: { $0.id == choice.selected })?.label ?? L10n.tr("No project")
    }

    private var descriptionText: String {
        textValue("selected-description", in: detailRoot) ?? ""
    }

    private var assigneeText: String {
        textValue("selected-assignee", in: detailRoot) ?? ""
    }

    private var subtaskItems: [(id: String, title: String, done: Bool)] {
        guard let list = findNode("selected-subtasks", in: detailRoot) else { return [] }
        return list.children.compactMap { child in
            guard case .item(let label, _, let checked, _, _, _, _, _) = child.kind else {
                return nil
            }
            return (id: child.id, title: label, done: checked ?? false)
        }
    }

    private var noticeText: String? {
        textValue("selected-notice", in: detailRoot) ?? textValue("selected-schema-problem", in: detailRoot)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if isEditing {
                        DetailsCard {
                            VStack(alignment: .leading, spacing: 8) {
                                TextField(L10n.tr("Title"), text: $draftTitle)
                                    .font(.system(size: 22, weight: .bold))
                                    .onSubmit { commitDrafts() }
                                Divider()
                                TextField(L10n.tr("Notes"), text: $draftDescription, axis: .vertical)
                                    .font(.body)
                                    .lineLimit(3...8)
                                    .onSubmit { commitDrafts() }
                            }
                            .padding(16)
                        }
                    } else {
                        DetailsHeroHeader(
                            accentColor: accentColor,
                            title: taskTitle,
                            primarySubtitle: dueDate.map { DetailsSheetMetrics.formattedFullDate($0) } ?? L10n.tr("No due date"),
                            secondarySubtitle: selectedStatusLabel
                        )
                    }

                    VStack(alignment: .leading, spacing: 10) {
                        Text(L10n.tr("Options"))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .padding(.leading, 8)

                        DetailsCard {
                            if let status = statusChoice {
                                DetailsRow(
                                    icon: status.selected == "done" ? "checkmark.circle.fill" : "circle",
                                    title: L10n.tr("Status")
                                ) {
                                    Menu {
                                        ForEach(status.options) { option in
                                            Button {
                                                onEvent(.changed(node: "selected-status", value: .choice(option.id)))
                                            } label: {
                                                if option.id == status.selected {
                                                    Label(option.label, systemImage: "checkmark")
                                                } else {
                                                    Text(option.label)
                                                }
                                            }
                                        }
                                    } label: {
                                        DetailsPickerValueLabel(text: selectedStatusLabel)
                                    }
                                    .tint(.secondary)
                                }
                                DetailsRowDivider()
                            }

                            DetailsRow(icon: "calendar", title: L10n.tr("Due date")) {
                                HStack(spacing: 8) {
                                    if let currentDue = dueDate {
                                        DatePicker(
                                            "",
                                            selection: Binding(
                                                get: { currentDue },
                                                set: { onEvent(.changed(node: "selected-due", value: .date(DetailsSheetMetrics.isoDateString($0)))) }
                                            ),
                                            displayedComponents: .date
                                        )
                                        .labelsHidden()

                                        Button {
                                            onEvent(.changed(node: "selected-due", value: .date(nil)))
                                        } label: {
                                            Image(systemName: "xmark.circle.fill")
                                                .foregroundStyle(.tertiary)
                                        }
                                        .buttonStyle(.plain)
                                        .accessibilityLabel(L10n.tr("Clear due date"))
                                    } else {
                                        Button {
                                            onEvent(.changed(
                                                node: "selected-due",
                                                value: .date(DetailsSheetMetrics.isoDateString(Date()))
                                            ))
                                        } label: {
                                            DetailsPickerValueLabel(text: "Add date")
                                        }
                                        .buttonStyle(.plain)
                                    }
                                }
                            }

                            if let priority = priorityChoice {
                                DetailsRowDivider()
                                DetailsRow(icon: "flag", title: L10n.tr("Priority")) {
                                    Menu {
                                        ForEach(priority.options) { option in
                                            Button {
                                                onEvent(.changed(node: "selected-priority", value: .choice(option.id)))
                                            } label: {
                                                if option.id == priority.selected {
                                                    Label(option.label, systemImage: "checkmark")
                                                } else {
                                                    Text(option.label)
                                                }
                                            }
                                        }
                                    } label: {
                                        DetailsPickerValueLabel(
                                            text: selectedPriorityOption?.label ?? L10n.tr("Medium"),
                                            dotColor: selectedPriorityOption?.color.map { Theme.tint(named: $0) }
                                        )
                                    }
                                    .tint(.secondary)
                                }
                            }
                        }

                        DetailsCard {
                            if let list = listChoice {
                                DetailsRow(icon: "list.bullet", title: L10n.tr("List")) {
                                    Menu {
                                        ForEach(list.options) { option in
                                            Button {
                                                onEvent(.changed(node: "selected-list", value: .choice(option.id)))
                                            } label: {
                                                if option.id == list.selected {
                                                    Label(option.label, systemImage: "checkmark")
                                                } else {
                                                    Text(option.label)
                                                }
                                            }
                                        }
                                    } label: {
                                        DetailsPickerValueLabel(text: selectedListLabel)
                                    }
                                    .tint(.secondary)
                                }
                                DetailsRowDivider()
                            }

                            if let project = projectChoice {
                                DetailsRow(icon: "folder", title: L10n.tr("Project")) {
                                    Menu {
                                        ForEach(project.options) { option in
                                            Button {
                                                onEvent(.changed(node: "selected-project", value: .choice(option.id)))
                                            } label: {
                                                if option.id == project.selected {
                                                    Label(option.label, systemImage: "checkmark")
                                                } else {
                                                    Text(option.label)
                                                }
                                            }
                                        }
                                    } label: {
                                        DetailsPickerValueLabel(text: selectedProjectLabel)
                                    }
                                    .tint(.secondary)
                                }
                                DetailsRowDivider()
                            }

                            DetailsRow(icon: "person", title: L10n.tr("Assignee")) {
                                if isEditing {
                                    TextField(L10n.tr("None"), text: $draftAssignee)
                                        .multilineTextAlignment(.trailing)
                                        .foregroundStyle(.secondary)
                                        .onSubmit { commitDrafts() }
                                } else {
                                    Text(assigneeText.isEmpty ? L10n.tr("None") : assigneeText)
                                        .font(.body)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }

                        if !isEditing && !descriptionText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            DetailsCard {
                                HStack(alignment: .top, spacing: 12) {
                                    Image(systemName: "note.text")
                                        .font(.system(size: 16))
                                        .foregroundStyle(.secondary)
                                        .frame(width: 24, alignment: .center)
                                        .padding(.top, 2)
                                    Text(descriptionText)
                                        .font(.body)
                                        .foregroundStyle(.primary)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                }
                                .padding(.horizontal, 16)
                                .padding(.vertical, 14)
                            }
                        }

                        if !subtaskItems.isEmpty || isEditing {
                            DetailsCard {
                                ForEach(Array(subtaskItems.enumerated()), id: \.element.id) { index, subtask in
                                    Button {
                                        onEvent(.checked(
                                            node: "selected-subtasks",
                                            item: subtask.id,
                                            checked: !subtask.done
                                        ))
                                    } label: {
                                        HStack(spacing: 12) {
                                            Image(systemName: subtask.done ? "checkmark.circle.fill" : "circle")
                                                .font(.system(size: 18))
                                                .foregroundStyle(subtask.done ? Theme.brand : .secondary)
                                                .frame(width: 24, alignment: .center)
                                            Text(subtask.title)
                                                .font(.body)
                                                .strikethrough(subtask.done)
                                                .foregroundStyle(subtask.done ? .secondary : .primary)
                                            Spacer(minLength: 0)
                                        }
                                        .padding(.horizontal, 16)
                                        .frame(minHeight: 46)
                                        .contentShape(Rectangle())
                                    }
                                    .buttonStyle(.plain)

                                    if index < subtaskItems.count - 1 || isEditing {
                                        DetailsRowDivider()
                                    }
                                }

                                if isEditing {
                                    HStack(spacing: 12) {
                                        Image(systemName: "plus.circle")
                                            .font(.system(size: 18))
                                            .foregroundStyle(Theme.brand)
                                            .frame(width: 24, alignment: .center)
                                        TextField(L10n.tr("Add subtask"), text: $newSubtask)
                                            .onSubmit { addSubtask() }
                                        if !newSubtask.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                                            Button(L10n.tr("Add")) { addSubtask() }
                                                .font(.subheadline.weight(.semibold))
                                        }
                                    }
                                    .padding(.horizontal, 16)
                                    .frame(minHeight: 46)
                                }
                            }
                        }
                    }

                    if let noticeText, !noticeText.isEmpty {
                        DetailsCard {
                            HStack(alignment: .top, spacing: 10) {
                                Image(systemName: "exclamationmark.triangle")
                                    .foregroundStyle(Theme.tint(named: "orange"))
                                Text(noticeText)
                                    .font(.footnote)
                                    .foregroundStyle(.secondary)
                                Spacer(minLength: 0)
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 12)
                        }
                    }

                    DetailsActionCardButton(
                        title: L10n.tr("Delete task"),
                        tint: .red,
                        identifier: "task-delete-button"
                    ) {
                        onEvent(.chosen(node: "selected-trash"))
                        onClose()
                    }
                    .padding(.top, 4)
                }
                .padding(.horizontal, 16)
                .padding(.top, 8)
                .padding(.bottom, 28)
            }
            .background(DetailsSheetMetrics.groupedBackground)
            .navigationTitle("")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(role: .cancel) {
                        if isEditing { commitDrafts() }
                        onClose()
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(.primary)
                    }
                    .tint(.primary)
                    .accessibilityLabel(L10n.tr("Close"))
                    .accessibilityIdentifier("details-close-button")
                }

                ToolbarItem(placement: .topBarTrailing) {
                    Button(isEditing ? L10n.tr("Done") : L10n.tr("Edit")) {
                        if isEditing {
                            commitDrafts()
                        } else {
                            seedDrafts()
                        }
                        withAnimation(.easeInOut(duration: 0.2)) {
                            isEditing.toggle()
                        }
                    }
                    .fontWeight(.semibold)
                    .accessibilityIdentifier("details-edit-button")
                }
            }
        }
        .presentationDetents([.medium, .large])
        .interactiveDismissDisabled(isEditing)
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didEnterBackgroundNotification)) { _ in
            if isEditing { commitDrafts() }
        }
        .presentationBackground(DetailsSheetMetrics.groupedBackground)
        .onAppear {
            if !didSeedDrafts {
                seedDrafts()
                didSeedDrafts = true
            }
        }
    }

    private func seedDrafts() {
        draftTitle = taskTitle
        draftDescription = descriptionText
        draftAssignee = assigneeText
    }

    private func commitDrafts() {
        let trimmedTitle = draftTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        if !trimmedTitle.isEmpty && trimmedTitle != taskTitle {
            onEvent(.changed(node: fieldID("selected-title", in: detailRoot), value: .text(trimmedTitle)))
        }
        if draftDescription != descriptionText {
            onEvent(.changed(node: fieldID("selected-description", in: detailRoot), value: .multiline(draftDescription)))
        }
        if draftAssignee != assigneeText {
            onEvent(.changed(node: fieldID("selected-assignee", in: detailRoot), value: .text(draftAssignee)))
        }
    }

    private func addSubtask() {
        let trimmed = newSubtask.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        onEvent(.changed(node: fieldID("selected-add-subtask", in: detailRoot), value: .text(trimmed)))
        newSubtask = ""
    }
}
