import SwiftUI

// MARK: - Parsed calendar entries (backed by the live calendar plugin)

struct ParsedCalendarEntry: Identifiable, Hashable {
    let id: String
    let title: String
    let isAllDay: Bool
    let startDate: Date
    let endDate: Date
    let colorName: String?

    func occurs(on day: Date, calendar: Calendar = .current) -> Bool {
        let target = calendar.startOfDay(for: day)
        let first = calendar.startOfDay(for: startDate)
        let last = max(first, calendar.startOfDay(for: endDate))
        return target >= first && target <= last
    }

    var timeLabel: String {
        if isAllDay { return "All day" }
        let start = DateText.time(startDate)
        let end = DateText.time(endDate)
        if endDate > startDate {
            return "\(start) – \(end)"
        }
        return start
    }
}

enum CalendarEntryParser {
    private static let dateOnlyFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }()

    private static let localDateTimeFormatters: [DateFormatter] = [
        makeLocalFormatter("yyyy-MM-dd'T'HH:mm:ss"),
        makeLocalFormatter("yyyy-MM-dd'T'HH:mm"),
        makeLocalFormatter("yyyy-MM-dd HH:mm:ss"),
        makeLocalFormatter("yyyy-MM-dd HH:mm")
    ]

    private static func makeLocalFormatter(_ format: String) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = format
        return formatter
    }

    static func parseDay(_ raw: String, calendar: Calendar = .current) -> Date? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        if trimmed.count >= 10 {
            let prefix = String(trimmed.prefix(10))
            if let date = dateOnlyFormatter.date(from: prefix) {
                return calendar.startOfDay(for: date)
            }
        }
        if let date = parseInstant(trimmed) {
            return calendar.startOfDay(for: date)
        }
        return nil
    }

    static func parseInstant(_ raw: String) -> Date? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let isoFraction = ISO8601DateFormatter()
        isoFraction.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = isoFraction.date(from: trimmed) { return date }
        let iso = ISO8601DateFormatter()
        iso.formatOptions = [.withInternetDateTime]
        if let date = iso.date(from: trimmed) { return date }
        for formatter in localDateTimeFormatters {
            if let date = formatter.date(from: trimmed) { return date }
        }
        return nil
    }

    static func parseEntry(
        id: String,
        title: String,
        start: String,
        end: String?,
        color: String?,
        calendar: Calendar = .current
    ) -> ParsedCalendarEntry? {
        let trimmedStart = start.trimmingCharacters(in: .whitespacesAndNewlines)
        let isAllDay = trimmedStart.count == 10 && !trimmedStart.contains("T")
        if isAllDay {
            guard let startDate = dateOnlyFormatter.date(from: trimmedStart) else { return nil }
            let endDate: Date
            if let end, let parsedEnd = parseDay(end, calendar: calendar), parsedEnd >= startDate {
                endDate = parsedEnd
            } else {
                endDate = startDate
            }
            return ParsedCalendarEntry(
                id: id,
                title: title,
                isAllDay: true,
                startDate: calendar.startOfDay(for: startDate),
                endDate: calendar.startOfDay(for: endDate),
                colorName: color
            )
        } else {
            guard let startDate = parseInstant(trimmedStart) else { return nil }
            let endDate: Date
            if let end, let parsedEnd = parseInstant(end), parsedEnd > startDate {
                endDate = parsedEnd
            } else {
                endDate = startDate.addingTimeInterval(3600)
            }
            return ParsedCalendarEntry(
                id: id,
                title: title,
                isAllDay: false,
                startDate: startDate,
                endDate: endDate,
                colorName: color
            )
        }
    }
}

private struct CalendarFilterItem: Identifiable {
    let listNodeID: String
    let itemID: String
    let title: String
    let checked: Bool
    let color: String?

    var id: String { "\(listNodeID):\(itemID)" }
}

private struct SelectedDaySheet: Identifiable {
    let day: Date
    var id: TimeInterval { day.timeIntervalSince1970 }
}

// MARK: - Apple Calendar-style plugin screen

struct CalendarPluginView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    let pageID: String
    let title: String

    @State private var pageState: PluginViewState?
    @State private var sidebarState: PluginViewState?
    @State private var selectedDaySheet: SelectedDaySheet?
    @State private var showingDetailPopover = false

    private let calendar = Calendar.current
    private let todayCircleColor = Color(light: 0x5B58D6, dark: 0x6B68E8)

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private var pageRoot: PluginViewNode? {
        guard case .loaded(let root) = pageState else { return nil }
        return root
    }

    private var periodHeadingNode: PluginViewNode? {
        pageRoot?.children.first(where: { $0.id == "title" })
    }

    private var modeChoiceNode: (id: String, options: [PluginChoiceView], selected: String)? {
        guard let heading = periodHeadingNode else { return nil }
        for child in heading.children where child.id == "mode" {
            if case .input(_, let value, let choices) = child.kind, !choices.isEmpty {
                return (child.id, choices, value.choice ?? choices[0].id)
            }
        }
        return nil
    }

    private var currentMode: String {
        if let mode = modeChoiceNode?.selected { return mode }
        if let calNode = calendarNode, case .calendar(_, let mode, _) = calNode.kind {
            return mode
        }
        return "month"
    }

    private var calendarNode: PluginViewNode? {
        pageRoot?.children.first(where: {
            if case .calendar = $0.kind { return true }
            return false
        })
    }

    private var calendarNodeID: String {
        calendarNode?.id ?? "calendar"
    }

    private var focusDate: Date {
        if let calNode = calendarNode,
           case .calendar(_, _, let rawDate) = calNode.kind,
           let parsed = CalendarEntryParser.parseDay(rawDate, calendar: calendar) {
            return parsed
        }
        return calendar.startOfDay(for: Date())
    }

    /// Single bold Apple Calendar-style title: month name in current year, or
    /// month + year otherwise. Falls back to `title` while loading.
    private var navTitle: String {
        guard pageRoot != nil else { return title }
        let sameYear = calendar.component(.year, from: focusDate) == calendar.component(.year, from: Date())
        let formatter = DateFormatter()
        formatter.locale = .current
        switch currentMode {
        case "day":
            formatter.dateFormat = sameYear ? "MMMM d" : "MMM d, yyyy"
        default:
            formatter.dateFormat = sameYear ? "MMMM" : "MMMM yyyy"
        }
        return formatter.string(from: focusDate)
    }

    private var isViewingTodayPeriod: Bool {
        switch currentMode {
        case "day":
            return calendar.isDateInToday(focusDate)
        case "week":
            return calendar.isDate(focusDate, equalTo: Date(), toGranularity: .weekOfYear)
        default:
            return calendar.isDate(focusDate, equalTo: Date(), toGranularity: .month)
        }
    }

    private var entries: [ParsedCalendarEntry] {
        guard let calNode = calendarNode else { return [] }
        return calNode.children.compactMap { child in
            guard case .entry(let title, let start, let end, let color) = child.kind else {
                return nil
            }
            return CalendarEntryParser.parseEntry(
                id: child.id,
                title: title,
                start: start,
                end: end,
                color: color,
                calendar: calendar
            )
        }
    }

    private var popoverNode: PluginViewNode? {
        pageRoot?.children.first(where: {
            if case .popover = $0.kind { return true }
            return false
        })
    }

    private var noticeNodes: [PluginViewNode] {
        guard let root = pageRoot else { return [] }
        return root.children.filter {
            ["notice", "problem", "too-many", "delete-calendar"].contains($0.id)
        }
    }

    private var calendarFilters: [CalendarFilterItem] {
        guard case .loaded(let root) = sidebarState else { return [] }
        var items: [CalendarFilterItem] = []
        for listID in ["calendars", "other-calendars"] {
            guard let listNode = root.children.first(where: { $0.id == listID }) else { continue }
            for child in listNode.children {
                if case .item(let label, _, let checked, _, let color, _, _, _) = child.kind {
                    items.append(CalendarFilterItem(
                        listNodeID: listID,
                        itemID: child.id,
                        title: label,
                        checked: checked ?? true,
                        color: color
                    ))
                }
            }
        }
        return items
    }

    var body: some View {
        Group {
            if pageRoot != nil {
                VStack(spacing: 0) {
                    if !noticeNodes.isEmpty {
                        noticesBanner
                            .padding(.horizontal, 16)
                            .padding(.bottom, 8)
                    }

                    switch currentMode {
                    case "week":
                        WeekCalendarView(
                            focusDate: focusDate,
                            entries: entries,
                            todayCircleColor: todayCircleColor,
                            onSelectEntry: selectEntry,
                            onStep: stepPeriod
                        )
                    case "day":
                        DayCalendarView(
                            day: focusDate,
                            entries: entries,
                            onSelectEntry: selectEntry,
                            onStep: stepPeriod
                        )
                    default:
                        MonthCalendarView(
                            focusDate: focusDate,
                            entries: entries,
                            todayCircleColor: todayCircleColor,
                            onSelectDay: { day in
                                selectedDaySheet = SelectedDaySheet(day: day)
                            },
                            onStep: stepPeriod
                        )
                    }
                }
            } else if case .failed(let message) = pageState {
                ContentUnavailableView(
                    "Can't show Calendar",
                    systemImage: "calendar",
                    description: Text(message)
                )
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Color(uiColor: .systemBackground))
        .navigationTitle(navTitle)
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                viewAndFiltersMenu
                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .sheet(item: $selectedDaySheet) { sheet in
            DayAgendaSheet(
                day: sheet.day,
                entries: entries.filter { $0.occurs(on: sheet.day, calendar: calendar) },
                onSelectEntry: { entry in
                    selectedDaySheet = nil
                    selectEntry(entry)
                }
            )
        }
        .sheet(isPresented: $showingDetailPopover) {
            if let popover = popoverNode {
                NavigationStack {
                    PluginViewRenderer(
                        root: popover,
                        onEvent: { event in
                            sendPageEvent(event)
                        }
                    )
                    .navigationTitle("Details")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Done") { showingDetailPopover = false }
                        }
                    }
                }
                .presentationDetents([.medium, .large])
            }
        }
        .onChange(of: popoverNode?.id) { _, newValue in
            showingDetailPopover = (newValue != nil)
        }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadAll()
        }
    }

    private var viewAndFiltersMenu: some View {
        Menu {
            if let mode = modeChoiceNode {
                Section("View") {
                    ForEach(mode.options) { option in
                        Button {
                            sendPageEvent(.changed(node: mode.id, value: .choice(option.id)))
                        } label: {
                            if option.id == mode.selected {
                                Label(option.label, systemImage: "checkmark")
                            } else {
                                Text(option.label)
                            }
                        }
                    }
                }
            }

            if !calendarFilters.isEmpty {
                Section("Calendars") {
                    ForEach(calendarFilters) { filter in
                        Button {
                            sendSidebarEvent(.checked(
                                node: filter.listNodeID,
                                item: filter.itemID,
                                checked: !filter.checked
                            ))
                        } label: {
                            if filter.checked {
                                Label(filter.title, systemImage: "checkmark")
                            } else {
                                Text(filter.title)
                            }
                        }
                    }
                }
            }

            Section {
                if !isViewingTodayPeriod {
                    Button {
                        sendPageEvent(.pressed(node: "today"))
                    } label: {
                        Label("Today", systemImage: "calendar")
                    }
                }
                Button {
                    stepPeriod(forward: false)
                } label: {
                    Label("Previous", systemImage: "chevron.left")
                }
                Button {
                    stepPeriod(forward: true)
                } label: {
                    Label("Next", systemImage: "chevron.right")
                }
            }
        } label: {
            Image(systemName: "rectangle.grid.1x2")
        }
        .accessibilityLabel("View and filters")
        .accessibilityIdentifier("calendar-view-menu")
    }

    private var noticesBanner: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(noticeNodes) { node in
                PluginViewRenderer(
                    root: node,
                    onEvent: { sendPageEvent($0) },
                    embedded: true
                )
            }
        }
    }

    private func stepPeriod(forward: Bool) {
        sendPageEvent(.pressed(node: forward ? "next" : "previous"))
    }

    private func selectEntry(_ entry: ParsedCalendarEntry) {
        sendPageEvent(.selected(node: calendarNodeID, item: entry.id))
    }

    private func reloadAll() async {
        let nextPage = await app.pluginView(place: .page(pageID: pageID))
        if !(nextPage.isFailed && pageState?.isLoaded == true) {
            pageState = nextPage
        }
        let nextSidebar = await app.pluginView(place: .sidebar(pageID: pageID))
        if !(nextSidebar.isFailed && sidebarState?.isLoaded == true) {
            sidebarState = nextSidebar
        }
    }

    private func sendPageEvent(_ event: PluginEvent) {
        Task { @MainActor in
            let before = pageState
            await app.sendPluginEvent(place: .page(pageID: pageID), event: event)
            await reloadAll()
            for _ in 0..<8 where pageState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll()
            }
        }
    }

    private func sendSidebarEvent(_ event: PluginEvent) {
        Task { @MainActor in
            let before = sidebarState
            await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: event)
            await reloadAll()
            for _ in 0..<8 where sidebarState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll()
            }
        }
    }
}

// MARK: - Full-bleed Month Grid (Apple Calendar style)

private struct MonthCalendarView: View {
    let focusDate: Date
    let entries: [ParsedCalendarEntry]
    let todayCircleColor: Color
    let onSelectDay: (Date) -> Void
    let onStep: (Bool) -> Void

    @Environment(\.colorScheme) private var colorScheme
    private let calendar = Calendar.current

    private var weekdaySymbols: [String] {
        let symbols = calendar.veryShortWeekdaySymbols
        let start = max(0, calendar.firstWeekday - 1)
        return Array(symbols[start...] + symbols[..<start])
    }

    private var weeks: [[Date?]] {
        let components = calendar.dateComponents([.year, .month], from: focusDate)
        guard let firstOfMonth = calendar.date(from: components),
              let monthRange = calendar.range(of: .day, in: .month, for: firstOfMonth) else {
            return []
        }
        let weekdayOfFirst = calendar.component(.weekday, from: firstOfMonth)
        let leading = (weekdayOfFirst - calendar.firstWeekday + 7) % 7
        let totalCells = leading + monthRange.count
        let weekCount = totalCells > 35 ? 6 : 5

        return (0..<weekCount).map { week in
            (0..<7).map { offset in
                let index = week * 7 + offset
                let dayNumber = index - leading + 1
                guard dayNumber >= 1, dayNumber <= monthRange.count else {
                    return nil
                }
                return calendar.date(byAdding: .day, value: dayNumber - 1, to: firstOfMonth)
            }
        }
    }

    var body: some View {
        GeometryReader { geometry in
            let headerHeight: CGFloat = 24
            let bottomReserve: CGFloat = 10
            let rowCount = max(1, weeks.count)
            let rowHeight = max(88, floor((geometry.size.height - headerHeight - bottomReserve) / CGFloat(rowCount)))
            let maxPills = rowHeight >= 112 ? 4 : 3

            VStack(spacing: 0) {
                weekdayHeader
                    .frame(height: headerHeight)

                Rectangle()
                    .fill(Color(uiColor: .separator).opacity(0.45))
                    .frame(height: 0.5)

                VStack(spacing: 0) {
                    ForEach(Array(weeks.enumerated()), id: \.offset) { index, week in
                        HStack(alignment: .top, spacing: 0) {
                            ForEach(0..<7, id: \.self) { col in
                                if let day = week[col] {
                                    monthCell(day, rowHeight: rowHeight, maxPills: maxPills)
                                } else {
                                    Color.clear
                                        .frame(maxWidth: .infinity)
                                        .frame(height: rowHeight)
                                }
                            }
                        }
                        if index < weeks.count - 1 {
                            Rectangle()
                                .fill(Color(uiColor: .separator).opacity(0.38))
                                .frame(height: 0.5)
                        }
                    }
                }
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 44)
                        .onEnded { value in
                            if abs(value.translation.width) > abs(value.translation.height) * 1.4 {
                                onStep(value.translation.width < 0)
                            }
                        }
                )

                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .background(Color(uiColor: .systemBackground))
    }

    private var weekdayHeader: some View {
        HStack(spacing: 0) {
            ForEach(Array(weekdaySymbols.enumerated()), id: \.offset) { _, symbol in
                Text(symbol)
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity)
            }
        }
    }

    private func monthCell(_ day: Date, rowHeight: CGFloat, maxPills: Int) -> some View {
        let isToday = calendar.isDateInToday(day)
        let isWeekend = calendar.isDateInWeekend(day)
        let dayEntries = entries.filter { $0.occurs(on: day, calendar: calendar) }
        let overflow = max(0, dayEntries.count - maxPills)

        return Button {
            onSelectDay(day)
        } label: {
            VStack(spacing: 3) {
                Text("\(calendar.component(.day, from: day))")
                    .font(.system(size: 17, weight: isToday ? .bold : .semibold))
                    .foregroundStyle(isToday ? Color.white : (isWeekend ? Color.secondary : Color.primary))
                    .frame(width: 32, height: 32)
                    .background {
                        if isToday {
                            Circle().fill(todayCircleColor)
                        }
                    }

                VStack(spacing: 2) {
                    ForEach(dayEntries.prefix(maxPills)) { entry in
                        let tint = Theme.tint(named: entry.colorName ?? "indigo")
                        Text(entry.title)
                            .font(.system(size: 10.5, weight: .semibold))
                            .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                            .lineLimit(1)
                            .truncationMode(.tail)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 4)
                            .frame(height: 18)
                            .background(
                                RoundedRectangle(cornerRadius: 4, style: .continuous)
                                    .fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.18))
                            )
                    }
                    if overflow > 0 {
                        Text("+\(overflow)")
                            .font(.system(size: 10, weight: .semibold))
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 3)
                    }
                }
                .padding(.horizontal, 1.5)

                Spacer(minLength: 0)
            }
            .padding(.top, 6)
            .frame(maxWidth: .infinity, alignment: .top)
            .frame(height: rowHeight, alignment: .top)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(DateText.fullDay(day))\(isToday ? ", today" : "")\(dayEntries.isEmpty ? "" : ", \(dayEntries.count) items")")
    }
}

// MARK: - Day agenda sheet (opened on tapping a day in Month view)

private struct DayAgendaSheet: View {
    @Environment(\.dismiss) private var dismiss
    let day: Date
    let entries: [ParsedCalendarEntry]
    let onSelectEntry: (ParsedCalendarEntry) -> Void

    private var sortedEntries: [ParsedCalendarEntry] {
        entries.sorted { lhs, rhs in
            if lhs.isAllDay != rhs.isAllDay { return lhs.isAllDay }
            return lhs.startDate < rhs.startDate
        }
    }

    var body: some View {
        NavigationStack {
            Group {
                if sortedEntries.isEmpty {
                    ContentUnavailableView("No events", systemImage: "calendar")
                } else {
                    List(sortedEntries) { entry in
                        Button {
                            onSelectEntry(entry)
                        } label: {
                            HStack(spacing: 12) {
                                RoundedRectangle(cornerRadius: 2, style: .continuous)
                                    .fill(Theme.tint(named: entry.colorName ?? "indigo"))
                                    .frame(width: 3.5, height: 34)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(entry.title)
                                        .font(.body)
                                        .foregroundStyle(.primary)
                                        .lineLimit(2)
                                    Text(entry.timeLabel)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer(minLength: 0)
                                Image(systemName: "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(.tertiary)
                            }
                            .padding(.vertical, 2)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                    .listStyle(.insetGrouped)
                }
            }
            .navigationTitle(Calendar.current.isDateInToday(day) ? "Today" : DateText.fullDay(day))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

// MARK: - Full-bleed Week View

private struct WeekCalendarView: View {
    let focusDate: Date
    let entries: [ParsedCalendarEntry]
    let todayCircleColor: Color
    let onSelectEntry: (ParsedCalendarEntry) -> Void
    let onStep: (Bool) -> Void

    @Environment(\.colorScheme) private var colorScheme
    private let calendar = Calendar.current
    private let hourHeight: CGFloat = 48

    private var weekDays: [Date] {
        let weekday = calendar.component(.weekday, from: focusDate)
        let offset = (weekday - calendar.firstWeekday + 7) % 7
        guard let start = calendar.date(byAdding: .day, value: -offset, to: calendar.startOfDay(for: focusDate)) else {
            return [focusDate]
        }
        return (0..<7).compactMap { calendar.date(byAdding: .day, value: $0, to: start) }
    }

    private var hasAllDayEntries: Bool {
        entries.contains { entry in
            entry.isAllDay && weekDays.contains { entry.occurs(on: $0, calendar: calendar) }
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            dayStrip
                .padding(.vertical, 6)

            if hasAllDayEntries {
                Divider()
                allDayStrip
                    .padding(.vertical, 6)
            }

            Divider()

            ScrollViewReader { proxy in
                ScrollView {
                    HStack(alignment: .top, spacing: 0) {
                        hourColumn
                        ForEach(weekDays, id: \.self) { day in
                            weekDayColumn(day)
                        }
                    }
                    .padding(.top, 10)
                    .padding(.bottom, 108)
                }
                .clipped()
                .onAppear {
                    proxy.scrollTo(7, anchor: .top)
                }
            }
        }
        .background(Color(uiColor: .systemBackground))
        .gesture(
            DragGesture(minimumDistance: 44)
                .onEnded { value in
                    if abs(value.translation.width) > abs(value.translation.height) * 1.4 {
                        onStep(value.translation.width < 0)
                    }
                }
        )
    }

    private var dayStrip: some View {
        HStack(spacing: 0) {
            Spacer().frame(width: 44)
            ForEach(weekDays, id: \.self) { day in
                let isToday = calendar.isDateInToday(day)
                let isWeekend = calendar.isDateInWeekend(day)
                VStack(spacing: 4) {
                    Text(DateText.weekdayInitial(day))
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(isToday ? todayCircleColor : .secondary)
                    Text("\(calendar.component(.day, from: day))")
                        .font(.system(size: 16, weight: isToday ? .bold : .semibold))
                        .foregroundStyle(isToday ? .white : (isWeekend ? .secondary : .primary))
                        .frame(width: 30, height: 30)
                        .background {
                            if isToday {
                                Circle().fill(todayCircleColor)
                            }
                        }
                }
                .frame(maxWidth: .infinity)
            }
        }
    }

    private var allDayStrip: some View {
        HStack(alignment: .top, spacing: 0) {
            Text("All\nday")
                .font(.system(size: 9, weight: .medium))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.trailing)
                .frame(width: 40, alignment: .trailing)
                .padding(.trailing, 4)

            ForEach(weekDays, id: \.self) { day in
                let dayAllDay = entries.filter { $0.isAllDay && $0.occurs(on: day, calendar: calendar) }
                VStack(spacing: 2) {
                    ForEach(dayAllDay.prefix(3)) { entry in
                        let tint = Theme.tint(named: entry.colorName ?? "indigo")
                        Button {
                            onSelectEntry(entry)
                        } label: {
                            Text(entry.title)
                                .font(.system(size: 9.5, weight: .semibold))
                                .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                                .lineLimit(1)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, 3)
                                .frame(height: 17)
                                .background(RoundedRectangle(cornerRadius: 3.5).fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.18)))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .top)
                .padding(.horizontal, 1)
            }
        }
    }

    private var hourColumn: some View {
        VStack(spacing: 0) {
            ForEach(0..<24, id: \.self) { hour in
                Text(shortHourLabel(hour))
                    .font(.system(size: 10, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 40, height: hourHeight, alignment: .topTrailing)
                    .padding(.trailing, 4)
                    .offset(y: -6)
                    .id(hour)
            }
        }
    }

    private func weekDayColumn(_ day: Date) -> some View {
        let timed = entries.filter { !$0.isAllDay && $0.occurs(on: day, calendar: calendar) }
        return ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                ForEach(0..<24, id: \.self) { _ in
                    Divider()
                    Spacer(minLength: hourHeight - 0.5)
                }
            }
            ForEach(timed) { entry in
                let metrics = timelineMetrics(for: entry, on: day, hourHeight: hourHeight, calendar: calendar)
                let tint = Theme.tint(named: entry.colorName ?? "indigo")
                Button {
                    onSelectEntry(entry)
                } label: {
                    Text(entry.title)
                        .font(.system(size: 9.5, weight: .semibold))
                        .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                        .lineLimit(2)
                        .padding(2)
                        .frame(maxWidth: .infinity, minHeight: metrics.height, maxHeight: metrics.height, alignment: .topLeading)
                        .background(RoundedRectangle(cornerRadius: 4).fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.2)))
                        .overlay(alignment: .leading) {
                            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 2)
                        }
                }
                .buttonStyle(.plain)
                .padding(.horizontal, 1)
                .offset(y: metrics.offset)
            }
        }
        .frame(maxWidth: .infinity, minHeight: hourHeight * 24, alignment: .topLeading)
        .overlay(alignment: .leading) {
            Rectangle().fill(Color(uiColor: .separator).opacity(0.45)).frame(width: 0.5)
        }
    }
}

// MARK: - Full-bleed Day Timeline

private struct DayCalendarView: View {
    let day: Date
    let entries: [ParsedCalendarEntry]
    let onSelectEntry: (ParsedCalendarEntry) -> Void
    let onStep: (Bool) -> Void

    @Environment(\.colorScheme) private var colorScheme
    private let calendar = Calendar.current
    private let hourHeight: CGFloat = 54

    private var allDayEntries: [ParsedCalendarEntry] {
        entries.filter { $0.isAllDay && $0.occurs(on: day, calendar: calendar) }
    }

    private var timedEntries: [ParsedCalendarEntry] {
        entries
            .filter { !$0.isAllDay && $0.occurs(on: day, calendar: calendar) }
            .sorted { $0.startDate < $1.startDate }
    }

    var body: some View {
        VStack(spacing: 0) {
            if !allDayEntries.isEmpty {
                Divider()
                HStack(alignment: .top, spacing: 10) {
                    Text("All day")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)
                        .frame(width: 52, alignment: .trailing)
                        .padding(.top, 5)
                    VStack(spacing: 4) {
                        ForEach(allDayEntries) { entry in
                            let tint = Theme.tint(named: entry.colorName ?? "indigo")
                            Button {
                                onSelectEntry(entry)
                            } label: {
                                Text(entry.title)
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                                    .lineLimit(1)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 5)
                                    .background(RoundedRectangle(cornerRadius: 6).fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.16)))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
            }

            Divider()

            ScrollViewReader { proxy in
                ScrollView {
                    HStack(alignment: .top, spacing: 0) {
                        VStack(spacing: 0) {
                            ForEach(0..<24, id: \.self) { hour in
                                Text(shortHourLabel(hour))
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(.secondary)
                                    .frame(width: 52, height: hourHeight, alignment: .topTrailing)
                                    .padding(.trailing, 8)
                                    .offset(y: -7)
                                    .id(hour)
                            }
                        }

                        ZStack(alignment: .topLeading) {
                            VStack(spacing: 0) {
                                ForEach(0..<24, id: \.self) { _ in
                                    Divider()
                                    Spacer(minLength: hourHeight - 0.5)
                                }
                            }

                            ForEach(timedEntries) { entry in
                                let metrics = timelineMetrics(for: entry, on: day, hourHeight: hourHeight, calendar: calendar)
                                let tint = Theme.tint(named: entry.colorName ?? "indigo")
                                Button {
                                    onSelectEntry(entry)
                                } label: {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(entry.title)
                                            .font(.subheadline.weight(.semibold))
                                            .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                                            .lineLimit(1)
                                        if metrics.height >= 38 {
                                            Text(entry.timeLabel)
                                                .font(.caption2)
                                                .foregroundStyle(colorScheme == .dark ? .white.opacity(0.8) : tint.opacity(0.85))
                                        }
                                    }
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                    .frame(maxWidth: .infinity, minHeight: metrics.height, maxHeight: metrics.height, alignment: .topLeading)
                                    .background(RoundedRectangle(cornerRadius: 8).fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.18)))
                                    .overlay(alignment: .leading) {
                                        RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3)
                                    }
                                }
                                .buttonStyle(.plain)
                                .padding(.trailing, 12)
                                .offset(y: metrics.offset)
                            }

                            if calendar.isDateInToday(day) {
                                currentTimeLine
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: hourHeight * 24, alignment: .topLeading)
                    }
                    .padding(.top, 10)
                    .padding(.bottom, 108)
                }
                .clipped()
                .onAppear {
                    proxy.scrollTo(7, anchor: .top)
                }
            }
        }
        .background(Color(uiColor: .systemBackground))
        .gesture(
            DragGesture(minimumDistance: 44)
                .onEnded { value in
                    if abs(value.translation.width) > abs(value.translation.height) * 1.4 {
                        onStep(value.translation.width < 0)
                    }
                }
        )
    }

    private var currentTimeLine: some View {
        let now = Date()
        let minutes = calendar.component(.hour, from: now) * 60 + calendar.component(.minute, from: now)
        let y = (CGFloat(minutes) / 60.0) * hourHeight
        return HStack(spacing: 0) {
            Circle()
                .fill(Color.red)
                .frame(width: 8, height: 8)
                .offset(x: -4)
            Rectangle()
                .fill(Color.red)
                .frame(height: 1.5)
        }
        .offset(y: y - 4)
    }
}

// MARK: - Timeline helpers

private func timelineMetrics(
    for entry: ParsedCalendarEntry,
    on day: Date,
    hourHeight: CGFloat,
    calendar: Calendar
) -> (offset: CGFloat, height: CGFloat) {
    let dayStart = calendar.startOfDay(for: day)
    let dayEnd = calendar.date(byAdding: .day, value: 1, to: dayStart) ?? dayStart.addingTimeInterval(86400)
    let clippedStart = max(entry.startDate, dayStart)
    let clippedEnd = min(entry.endDate, dayEnd)
    let startMinutes = clippedStart.timeIntervalSince(dayStart) / 60.0
    let durationMinutes = max(30, clippedEnd.timeIntervalSince(clippedStart) / 60.0)
    return (
        offset: CGFloat(startMinutes / 60.0) * hourHeight,
        height: CGFloat(durationMinutes / 60.0) * hourHeight
    )
}

private func shortHourLabel(_ hour: Int) -> String {
    if hour == 0 { return "00:00" }
    return String(format: "%02d:00", hour)
}

extension PluginViewState {
    var isLoaded: Bool {
        if case .loaded = self { return true }
        return false
    }

    var isFailed: Bool {
        if case .failed = self { return true }
        return false
    }
}
