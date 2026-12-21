import SwiftUI

struct CalendarScreen: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome

    @State private var selectedDay = Calendar.current.startOfDay(for: Date())
    @State private var showingNewEvent = false
    @State private var deleteTarget: CalendarEvent?
    @State private var errorMessage: String?

    private let calendar = Calendar.current

    var body: some View {
        VStack(spacing: 0) {
            header
            weekStrip
                .padding(.horizontal, 12)
                .padding(.bottom, 10)
            Divider()
            agenda
        }
        .background(Theme.groupedBackground)
        .navigationTitle(L10n.tr("Calendar"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    showingNewEvent = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel(L10n.tr("New event"))

                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .sheet(isPresented: $showingNewEvent) {
            NewEventSheet(day: selectedDay) { day in
                selectedDay = calendar.startOfDay(for: day)
            }
        }
        .confirmationDialog(
            deleteTitle,
            isPresented: Binding(
                get: { deleteTarget != nil },
                set: { if !$0 { deleteTarget = nil } }
            ),
            titleVisibility: .visible,
            presenting: deleteTarget
        ) { event in
            Button(L10n.tr("Delete"), role: .destructive) { delete(event) }
            Button(L10n.tr("Cancel"), role: .cancel) {}
        } message: { _ in
            Text(L10n.tr("It will be removed from this calendar."))
        }
        .errorAlert($errorMessage)
    }

    private var header: some View {
        HStack(alignment: .center, spacing: 10) {
            Text(DateText.monthAndYear(selectedDay))
                .font(.title3.bold())
            Spacer()
            if !calendar.isDateInToday(selectedDay) {
                Button(L10n.tr("Today")) {
                    selectedDay = calendar.startOfDay(for: Date())
                }
                .font(.subheadline.weight(.medium))
                .buttonStyle(.plain)
                .foregroundStyle(Theme.brand)
            }
            HStack(spacing: 2) {
                Button {
                    shiftWeek(by: -1)
                } label: {
                    Image(systemName: "chevron.left")
                        .frame(width: 32, height: 32)
                }
                .accessibilityLabel(L10n.tr("Previous week"))
                Button {
                    shiftWeek(by: 1)
                } label: {
                    Image(systemName: "chevron.right")
                        .frame(width: 32, height: 32)
                }
                .accessibilityLabel(L10n.tr("Next week"))
            }
            .font(.footnote.weight(.semibold))
            .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 16)
        .padding(.top, 2)
        .padding(.bottom, 8)
    }

    private var weekDays: [Date] {
        guard let interval = calendar.dateInterval(of: .weekOfYear, for: selectedDay) else {
            return [selectedDay]
        }
        return (0..<7).compactMap { calendar.date(byAdding: .day, value: $0, to: interval.start) }
    }

    private var weekStrip: some View {
        HStack(spacing: 0) {
            ForEach(weekDays, id: \.self) { day in
                dayCell(day)
            }
        }
    }

    private func dayCell(_ day: Date) -> some View {
        let isSelected = calendar.isDate(day, inSameDayAs: selectedDay)
        let isToday = calendar.isDateInToday(day)
        let hasEvents = app.events.contains { calendar.isDate($0.start, inSameDayAs: day) }

        return Button {
            selectedDay = calendar.startOfDay(for: day)
        } label: {
            VStack(spacing: 4) {
                Text(DateText.weekdayInitial(day))
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(isSelected ? Theme.brand : .secondary)
                    .textCase(.uppercase)
                Text(DateText.shortDayNumber(day))
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(isSelected ? Color.white : (isToday ? Theme.brand : Color.primary))
                    .frame(width: 34, height: 34)
                    .background(
                        Circle().fill(isSelected ? Theme.brand : (isToday ? Theme.brand.opacity(0.12) : Color.clear))
                    )
                Circle()
                    .fill(hasEvents ? (isSelected ? Theme.brand : Color.secondary) : Color.clear)
                    .frame(width: 5, height: 5)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 4)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityDayLabel(day, isSelected: isSelected, isToday: isToday, hasEvents: hasEvents))
    }

    private var dayEvents: [CalendarEvent] {
        app.events
            .filter { calendar.isDate($0.start, inSameDayAs: selectedDay) }
            .sorted { $0.start < $1.start }
    }

    @ViewBuilder
    private var agenda: some View {
        let events = dayEvents
        if events.isEmpty {
            ContentUnavailableView {
                Label(L10n.tr("No events"), systemImage: "calendar")
            } description: {
                Text(L10n.tr("Add an event for this day."))
            } actions: {
                Button(L10n.tr("New event")) { showingNewEvent = true }
                    .buttonStyle(.borderedProminent)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            List {
                Section {
                    ForEach(events) { event in
                        eventRow(event)
                    }
                } header: {
                    Text(calendar.isDateInToday(selectedDay) ? "Today · \(DateText.fullDay(selectedDay))" : DateText.fullDay(selectedDay))
                        .textCase(nil)
                }
            }
            .listStyle(.insetGrouped)
            .animation(.default, value: app.events)
        }
    }

    @ViewBuilder
    private func eventRow(_ event: CalendarEvent) -> some View {
        Group {
            if let noteID = event.noteID {
                NavigationLink(value: FileRoute.note(noteID)) {
                    EventRowContent(event: event)
                }
            } else {
                EventRowContent(event: event)
            }
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
            Button(role: .destructive) {
                deleteTarget = event
            } label: {
                Label(L10n.tr("Delete"), systemImage: "trash")
            }
        }
        .contextMenu {
            Button(role: .destructive) {
                deleteTarget = event
            } label: {
                Label(L10n.tr("Delete"), systemImage: "trash")
            }
        }
    }

    private var deleteTitle: String {
        guard let deleteTarget else { return "Delete" }
        return "Delete “\(deleteTarget.title)”?"
    }

    private func shiftWeek(by weeks: Int) {
        if let next = calendar.date(byAdding: .day, value: weeks * 7, to: selectedDay) {
            selectedDay = calendar.startOfDay(for: next)
        }
    }

    private func accessibilityDayLabel(_ day: Date, isSelected: Bool, isToday: Bool, hasEvents: Bool) -> String {
        var parts = [DateText.fullDay(day)]
        if isToday { parts.append("today") }
        if hasEvents { parts.append("has events") }
        if isSelected { parts.append("selected") }
        return parts.joined(separator: ", ")
    }

    private func delete(_ event: CalendarEvent) {
        Task {
            do {
                try await app.deleteEvent(id: event.id)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}

private struct EventRowContent: View {
    let event: CalendarEvent

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .trailing, spacing: 2) {
                Text(DateText.time(event.start))
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.primary)
                Text(DateText.time(event.end))
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            .frame(width: 62, alignment: .trailing)
            .padding(.top, 1)

            RoundedRectangle(cornerRadius: 2, style: .continuous)
                .fill(Theme.tint(named: event.color ?? "indigo"))
                .frame(width: 3)
                .frame(minHeight: 38)

            VStack(alignment: .leading, spacing: 3) {
                Text(event.title)
                    .font(.body.weight(.medium))
                    .foregroundStyle(.primary)
                if let location = event.location, !location.isEmpty {
                    Label(location, systemImage: "mappin.and.ellipse")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 3)
    }
}

struct NewEventSheet: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    let onAdded: (Date) -> Void

    @State private var title = ""
    @State private var start: Date
    @State private var durationMinutes = 60
    @State private var errorMessage: String?
    @State private var isSaving = false
    @FocusState private var isFocused: Bool

    init(day: Date, onAdded: @escaping (Date) -> Void) {
        self.onAdded = onAdded
        let calendar = Calendar.current
        let base = calendar.startOfDay(for: day)
        let nextSlot = calendar.date(bySettingHour: 9, minute: 0, second: 0, of: base) ?? base
        _start = State(initialValue: nextSlot)
    }

    private let durations: [(minutes: Int, label: String)] = [
        (30, "30 minutes"),
        (45, "45 minutes"),
        (60, "1 hour"),
        (90, "1 hour 30 minutes"),
        (120, "2 hours")
    ]

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(L10n.tr("Event"), text: $title)
                        .focused($isFocused)
                        .submitLabel(.done)
                        .onSubmit(save)
                }
                Section {
                    DatePicker("Starts", selection: $start, displayedComponents: [.date, .hourAndMinute])
                    Picker("Duration", selection: $durationMinutes) {
                        ForEach(durations, id: \.minutes) { option in
                            Text(option.label).tag(option.minutes)
                        }
                    }
                }
            }
            .navigationTitle(L10n.tr("New Event"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(L10n.tr("Cancel")) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(L10n.tr("Add")) { save() }
                        .disabled(title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isSaving)
                }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear {
            Task {
                try? await Task.sleep(nanoseconds: 300_000_000)
                isFocused = true
            }
        }
        .errorAlert($errorMessage)
    }

    private func save() {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isSaving else { return }
        isSaving = true
        Task {
            do {
                let event = try await app.addEvent(
                    title: trimmed,
                    start: start,
                    end: start.addingTimeInterval(Double(durationMinutes) * 60)
                )
                onAdded(event.start)
                dismiss()
            } catch {
                errorMessage = error.localizedDescription
                isSaving = false
            }
        }
    }
}
