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
        if isAllDay { return L10n.tr("All day") }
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

// MARK: - Month grid & vertical scroll helpers

enum CalendarMonthHelper {
    private static let keyFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM"
        return formatter
    }()

    static func monthStart(for date: Date, calendar: Calendar = .current) -> Date {
        let components = calendar.dateComponents([.year, .month], from: date)
        return calendar.date(from: components).map { calendar.startOfDay(for: $0) }
            ?? calendar.startOfDay(for: date)
    }

    static func monthKey(for date: Date, calendar: Calendar = .current) -> String {
        keyFormatter.string(from: monthStart(for: date, calendar: calendar))
    }

    static func monthDate(fromKey key: String, calendar: Calendar = .current) -> Date? {
        keyFormatter.date(from: key).map { monthStart(for: $0, calendar: calendar) }
    }

    static func monthRange(around reference: Date, radius: Int = 24, calendar: Calendar = .current) -> [Date] {
        let anchor = monthStart(for: reference, calendar: calendar)
        return (-radius...radius).compactMap { offset in
            calendar.date(byAdding: .month, value: offset, to: anchor)
                .map { monthStart(for: $0, calendar: calendar) }
        }
    }

    static func monthDelta(from source: Date, to target: Date, calendar: Calendar = .current) -> Int {
        let s = calendar.dateComponents([.year, .month], from: source)
        let t = calendar.dateComponents([.year, .month], from: target)
        return ((t.year ?? 0) - (s.year ?? 0)) * 12 + ((t.month ?? 0) - (s.month ?? 0))
    }

    static func weeks(for monthStart: Date, calendar: Calendar = .current) -> [[Date?]] {
        let first = Self.monthStart(for: monthStart, calendar: calendar)
        guard let monthRange = calendar.range(of: .day, in: .month, for: first) else {
            return []
        }
        let weekdayOfFirst = calendar.component(.weekday, from: first)
        let leading = (weekdayOfFirst - calendar.firstWeekday + 7) % 7
        let totalCells = leading + monthRange.count
        let weekCount = Int(ceil(Double(totalCells) / 7.0))

        return (0..<weekCount).map { week in
            (0..<7).map { offset in
                let dayNumber = week * 7 + offset - leading + 1
                guard dayNumber >= 1, dayNumber <= monthRange.count else {
                    return nil
                }
                return calendar.date(byAdding: .day, value: dayNumber - 1, to: first)
            }
        }
    }

    static func dayKey(for date: Date, calendar: Calendar = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter.string(from: calendar.startOfDay(for: date))
    }

    static func weekDays(containing date: Date, calendar: Calendar = .current) -> [Date] {
        let startOfTarget = calendar.startOfDay(for: date)
        let weekday = calendar.component(.weekday, from: startOfTarget)
        let offset = (weekday - calendar.firstWeekday + 7) % 7
        guard let start = calendar.date(byAdding: .day, value: -offset, to: startOfTarget) else {
            return [startOfTarget]
        }
        return (0..<7).compactMap { calendar.date(byAdding: .day, value: $0, to: start) }
    }

    static func dayBannerText(for date: Date, calendar: Calendar = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = L10n.locale
        formatter.dateFormat = "EEEE · MMM d, yyyy"
        return formatter.string(from: date)
    }

    static func monthTitle(for monthStart: Date, referenceDate: Date = Date(), calendar: Calendar = .current) -> String {
        let sameYear = calendar.component(.year, from: monthStart) == calendar.component(.year, from: referenceDate)
        let formatter = DateFormatter()
        formatter.locale = L10n.locale
        formatter.dateFormat = sameYear ? "MMMM" : "MMMM yyyy"
        return formatter.string(from: monthStart)
    }

    static func visiblePillLayout(
        entryCount: Int,
        rowHeight: CGFloat,
        headerReserve: CGFloat = 38,
        bottomPadding: CGFloat = 6,
        pillHeight: CGFloat = 16,
        pillSpacing: CGFloat = 2,
        overflowHeight: CGFloat = 14
    ) -> (shown: Int, overflow: Int) {
        guard entryCount > 0 else { return (0, 0) }
        let available = max(0, rowHeight - headerReserve - bottomPadding)
        let step = pillHeight + pillSpacing
        let maxFitAll = max(0, Int(floor((available + pillSpacing) / step)))
        if entryCount <= maxFitAll {
            return (entryCount, 0)
        }
        let maxWithOverflow = max(1, Int(floor((available - overflowHeight) / step)))
        let shown = min(entryCount, maxWithOverflow)
        return (shown, max(0, entryCount - shown))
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

private struct ScrollToMonthRequest: Equatable {
    let monthID: String
    let animated: Bool
    let token = UUID()
}

private struct MonthFrame: Equatable {
    let id: String
    let minY: CGFloat
    let maxY: CGFloat
}

private struct MonthFramesPreferenceKey: PreferenceKey {
    static let defaultValue: [MonthFrame] = []

    static func reduce(value: inout [MonthFrame], nextValue: () -> [MonthFrame]) {
        value.append(contentsOf: nextValue())
    }
}

// MARK: - Apple Calendar-style plugin screen

struct CalendarPluginView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.showsRootChrome) private var showsRootChrome
    let pageID: String
    let title: String

    @State private var pageState: PluginViewState?
    @State private var sidebarState: PluginViewState?
    @State private var pushedDay: Date?
    @State private var showingDetailPopover = false
    @State private var pendingPopoverSelection = false
    @State private var selectedEntryForPopover: ParsedCalendarEntry?
    @State private var entriesByMonth: [String: [ParsedCalendarEntry]] = [:]
    @State private var visibleMonthID: String = CalendarMonthHelper.monthKey(for: Date())
    @State private var scrollToMonthRequest: ScrollToMonthRequest?
    @State private var syncTask: Task<Void, Never>?

    private let calendar = Calendar.current
    private let todayCircleColor = Color(light: 0x5B58D6, dark: 0x6B68E8)
    private let months: [Date] = CalendarMonthHelper.monthRange(around: Date(), radius: 12)

    private struct ReloadKey: Hashable {
        let pageID: String
        let generation: Int
    }

    private var currentMonthID: String {
        CalendarMonthHelper.monthKey(for: Date(), calendar: calendar)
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

    private var activePluginMonthKey: String? {
        guard pageRoot != nil else { return nil }
        return CalendarMonthHelper.monthKey(for: focusDate, calendar: calendar)
    }

    /// Single bold Apple Calendar-style title: visible month in Month mode,
    /// active week's month in Week mode, or specific day in Day mode.
    private var navTitle: String {
        guard pageRoot != nil else { return title }
        switch currentMode {
        case "day":
            let sameYear = calendar.component(.year, from: focusDate) == calendar.component(.year, from: Date())
            let formatter = DateFormatter()
            formatter.locale = L10n.locale
            formatter.dateFormat = sameYear ? "MMMM d" : "MMM d, yyyy"
            return formatter.string(from: focusDate)
        case "week":
            return CalendarMonthHelper.monthTitle(for: focusDate, calendar: calendar)
        default:
            let displayDate = CalendarMonthHelper.monthDate(fromKey: visibleMonthID, calendar: calendar) ?? focusDate
            return CalendarMonthHelper.monthTitle(for: displayDate, calendar: calendar)
        }
    }

    private var isViewingTodayPeriod: Bool {
        switch currentMode {
        case "day":
            return calendar.isDateInToday(focusDate)
        case "week":
            return calendar.isDate(focusDate, equalTo: Date(), toGranularity: .weekOfYear)
        default:
            return visibleMonthID == currentMonthID
        }
    }

    private var entries: [ParsedCalendarEntry] {
        Self.parseEntries(from: pageState, calendar: calendar)
    }

    private static func parseEntries(from state: PluginViewState?, calendar: Calendar) -> [ParsedCalendarEntry] {
        guard case .loaded(let root) = state,
              let calNode = root.children.first(where: {
                  if case .calendar = $0.kind { return true }
                  return false
              }) else {
            return []
        }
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

    private static func monthKey(from state: PluginViewState?, calendar: Calendar) -> String? {
        guard case .loaded(let root) = state,
              let calNode = root.children.first(where: {
                  if case .calendar = $0.kind { return true }
                  return false
              }),
              case .calendar(_, _, let rawDate) = calNode.kind,
              let parsed = CalendarEntryParser.parseDay(rawDate, calendar: calendar) else {
            return nil
        }
        return CalendarMonthHelper.monthKey(for: parsed, calendar: calendar)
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
                switch currentMode {
                case "week":
                    WeekCalendarView(
                        focusDate: focusDate,
                        entries: entries,
                        todayCircleColor: todayCircleColor,
                        onSelectEntry: { selectEntry($0, on: nil) },
                        onStep: stepPeriod
                    )
                case "day":
                    DayInWeekTimelineView(
                        selectedDay: focusDate,
                        entries: entries,
                        todayCircleColor: todayCircleColor,
                        onSelectDay: selectDayInPlugin,
                        onSelectEntry: { selectEntry($0, on: focusDate) },
                        onStepWeek: { forward in stepDayInPlugin(by: forward ? 7 : -7) },
                        onStepDay: { forward in stepDayInPlugin(by: forward ? 1 : -1) }
                    )
                default:
                    MonthCalendarView(
                        months: months,
                        entriesByMonth: entriesByMonth,
                        fallbackEntries: entries,
                        fallbackMonthID: activePluginMonthKey,
                        visibleMonthID: $visibleMonthID,
                        scrollToMonthRequest: $scrollToMonthRequest,
                        navTitle: navTitle,
                        todayCircleColor: todayCircleColor,
                        onSelectDay: { day in
                            let normalized = calendar.startOfDay(for: day)
                            pushedDay = normalized
                            let targetKey = CalendarMonthHelper.monthKey(for: normalized, calendar: calendar)
                            if entriesByMonth[targetKey] == nil {
                                scheduleMonthSync(for: targetKey, debounce: false)
                            }
                        },
                        onSelectEntry: { entry, day in
                            selectEntry(entry, on: day)
                        }
                    )
                }
            } else if case .failed(let message) = pageState {
                ContentUnavailableView(
                    L10n.tr("Can't show Calendar"),
                    systemImage: "calendar",
                    description: Text(message)
                )
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            if pageRoot != nil && !noticeNodes.isEmpty {
                noticesBanner
                    .padding(.horizontal, 16)
                    .padding(.bottom, 8)
                    .background(Color(uiColor: .systemBackground))
            }
        }
        .background(Color(uiColor: .systemBackground))
        .overlay(alignment: .bottomLeading) {
            if pageRoot != nil && !isViewingTodayPeriod {
                todayFloatingButton
                    .padding(.leading, 20)
                    .padding(.bottom, todayButtonBottomPadding)
                    .transition(.scale(scale: 0.88).combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.18), value: isViewingTodayPeriod)
        .navigationTitle(navTitle)
        .navigationBarTitleDisplayMode(currentMode == "month" && pageRoot != nil ? .inline : .large)
        .toolbar {
            if showsRootChrome {
                ToolbarItem(placement: .topBarLeading) {
                    WorkspaceMenuButton()
                }
            }
            if currentMode == "month" && pageRoot != nil {
                ToolbarItem(placement: .principal) {
                    Color.clear.frame(width: 0, height: 0)
                        .accessibilityHidden(true)
                }
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                viewAndFiltersMenu
                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .navigationDestination(item: $pushedDay) { day in
            CalendarDayInWeekScreen(
                selectedDay: Binding(
                    get: { pushedDay ?? day },
                    set: { newDay in
                        let normalized = calendar.startOfDay(for: newDay)
                        pushedDay = normalized
                        let targetKey = CalendarMonthHelper.monthKey(for: normalized, calendar: calendar)
                        if entriesByMonth[targetKey] == nil {
                            scheduleMonthSync(for: targetKey, debounce: true)
                        }
                    }
                ),
                entriesProvider: { entriesForDay($0) },
                backTitle: navTitle,
                todayCircleColor: todayCircleColor,
                showsRootChrome: showsRootChrome,
                toolbarMenu: AnyView(viewAndFiltersMenu),
                todayButtonBottomPadding: todayButtonBottomPadding,
                onSelectEntry: { entry, targetDay in
                    selectEntry(entry, on: targetDay)
                }
            )
        }
        .sheet(isPresented: $showingDetailPopover, onDismiss: {
            clearPluginPopoverIfPresent()
            selectedEntryForPopover = nil
        }) {
            if let popover = popoverNode {
                CalendarEntryDetailsSheet(
                    popover: popover,
                    entry: selectedEntryForPopover,
                    onEvent: { event in
                        sendPageEvent(event)
                    },
                    onClose: {
                        dismissDetailPopover()
                    },
                    onOpenEntry: {
                        sendPageEvent(.pressed(node: "open"))
                        dismissDetailPopover()
                    }
                )
            }
        }
        .onChange(of: popoverNode?.id) { _, newValue in
            if pendingPopoverSelection && newValue != nil {
                pendingPopoverSelection = false
                showingDetailPopover = true
            } else if newValue == nil {
                showingDetailPopover = false
            }
        }
        .onChange(of: visibleMonthID) { _, newValue in
            guard currentMode == "month", pageRoot != nil else { return }
            scheduleMonthSync(for: newValue, debounce: true)
        }
        .onDisappear {
            syncTask?.cancel()
            syncTask = nil
        }
        .task(id: ReloadKey(pageID: pageID, generation: app.refreshGeneration)) {
            await reloadAll(invalidateCache: true)
            consumePendingEntry()
        }
        .onChange(of: app.pendingCalendarEntryID) { _, _ in
            consumePendingEntry()
        }
    }

    private func consumePendingEntry() {
        guard let targetID = app.pendingCalendarEntryID else { return }
        app.pendingCalendarEntryID = nil
        let allEntries = entriesByMonth.values.flatMap { $0 } + entries
        if let match = allEntries.first(where: { $0.id == targetID || $0.id.contains(targetID) }) {
            selectEntry(match, on: match.startDate)
            return
        }
        pendingPopoverSelection = true
        Task { @MainActor in
            let before = pageState
            await app.sendPluginEvent(
                place: .page(pageID: pageID),
                event: .selected(node: calendarNodeID, item: targetID)
            )
            await reloadAll(invalidateCache: false)
            for _ in 0..<8 where popoverNode == nil && pageState == before {
                try? await Task.sleep(nanoseconds: 60_000_000)
                await reloadAll(invalidateCache: false)
            }
            if popoverNode != nil {
                pendingPopoverSelection = false
                showingDetailPopover = true
            } else {
                pendingPopoverSelection = false
            }
        }
    }

    private var todayButtonBottomPadding: CGFloat {
        // Aligns vertically with UniversalNewButton floating above the tab bar.
        if #available(iOS 26.0, *) {
            return 20
        }
        return 18
    }

    private var todayFloatingButton: some View {
        Button {
            jumpToToday()
        } label: {
            todayButtonSurface
        }
        .buttonStyle(.plain)
        .accessibilityLabel(L10n.tr("Today"))
        .accessibilityIdentifier("calendar-today-button")
    }

    @ViewBuilder
    private var todayButtonSurface: some View {
        if #available(iOS 26.0, *) {
            Text(L10n.tr("Today"))
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)
                .padding(.horizontal, 18)
                .frame(height: 50)
                .contentShape(Capsule())
                .glassEffect(.regular.interactive(), in: .capsule)
        } else {
            Text(L10n.tr("Today"))
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)
                .padding(.horizontal, 18)
                .frame(height: 50)
                .background(.regularMaterial, in: Capsule())
                .overlay(Capsule().stroke(Theme.cardStroke, lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 10, x: 0, y: 4)
        }
    }

    private var viewAndFiltersMenu: some View {
        Menu {
            if let mode = modeChoiceNode {
                Section(L10n.tr("View")) {
                    ForEach(mode.options) { option in
                        Button {
                            switchMode(option.id, nodeID: mode.id)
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
                Section(L10n.tr("Calendars")) {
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
        } label: {
            Image(systemName: "rectangle.grid.1x2")
        }
        .accessibilityLabel(L10n.tr("View and filters"))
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

    private func entriesForDay(_ day: Date) -> [ParsedCalendarEntry] {
        let key = CalendarMonthHelper.monthKey(for: day, calendar: calendar)
        var candidates: [String: ParsedCalendarEntry] = [:]
        if let monthEntries = entriesByMonth[key] {
            for entry in monthEntries where entry.occurs(on: day, calendar: calendar) {
                candidates[entry.id] = entry
            }
        }
        for entry in entries where entry.occurs(on: day, calendar: calendar) {
            candidates[entry.id] = entry
        }
        return Array(candidates.values)
    }

    private func switchMode(_ modeID: String, nodeID: String) {
        if pushedDay != nil {
            pushedDay = nil
        }
        sendPageEvent(.changed(node: nodeID, value: .choice(modeID))) {
            if modeID == "month", let pluginMonth = activePluginMonthKey {
                visibleMonthID = pluginMonth
                scrollToMonthRequest = ScrollToMonthRequest(monthID: pluginMonth, animated: false)
                recordPluginEntries(from: pageState)
            }
        }
    }

    private func jumpToToday() {
        let target = currentMonthID
        if currentMode == "month" {
            visibleMonthID = target
            scrollToMonthRequest = ScrollToMonthRequest(monthID: target, animated: true)
            if activePluginMonthKey != target {
                scheduleMonthSync(for: target, debounce: false)
            }
        } else {
            sendPageEvent(.pressed(node: "today"))
        }
    }

    private func stepPeriod(forward: Bool) {
        sendPageEvent(.pressed(node: forward ? "next" : "previous"))
    }

    private func selectDayInPlugin(_ day: Date) {
        let target = calendar.startOfDay(for: day)
        let current = calendar.startOfDay(for: focusDate)
        let delta = calendar.dateComponents([.day], from: current, to: target).day ?? 0
        stepDayInPlugin(by: delta)
    }

    private func stepDayInPlugin(by delta: Int) {
        guard delta != 0 else { return }
        syncTask?.cancel()
        syncTask = Task { @MainActor in
            let steps = min(abs(delta), 31)
            let eventName = delta > 0 ? "next" : "previous"
            for _ in 0..<steps {
                guard !Task.isCancelled, currentMode == "day" else { return }
                let before = focusDate
                await app.sendPluginEvent(place: .page(pageID: pageID), event: .pressed(node: eventName))
                for _ in 0..<6 {
                    let nextPage = await app.pluginView(place: .page(pageID: pageID))
                    if nextPage.isLoaded {
                        pageState = nextPage
                        if focusDate != before { break }
                    }
                    try? await Task.sleep(nanoseconds: 50_000_000)
                }
            }
        }
    }

    private func selectEntry(_ entry: ParsedCalendarEntry, on day: Date?) {
        let targetMonthID = day.map { CalendarMonthHelper.monthKey(for: $0, calendar: calendar) }
            ?? CalendarMonthHelper.monthKey(for: entry.startDate, calendar: calendar)

        selectedEntryForPopover = entry
        pendingPopoverSelection = true
        Task { @MainActor in
            if currentMode == "month", activePluginMonthKey != targetMonthID {
                _ = await stepPluginToMonth(targetMonthID)
            }
            let before = pageState
            await app.sendPluginEvent(
                place: .page(pageID: pageID),
                event: .selected(node: calendarNodeID, item: entry.id)
            )
            await reloadAll(invalidateCache: false)
            for _ in 0..<8 where popoverNode == nil && pageState == before {
                try? await Task.sleep(nanoseconds: 60_000_000)
                await reloadAll(invalidateCache: false)
            }
            if popoverNode != nil {
                pendingPopoverSelection = false
                showingDetailPopover = true
            } else {
                pendingPopoverSelection = false
            }
        }
    }

    private func dismissDetailPopover() {
        showingDetailPopover = false
        clearPluginPopoverIfPresent()
    }

    private func clearPluginPopoverIfPresent() {
        guard let popoverID = popoverNode?.id else { return }
        Task { @MainActor in
            await app.sendPluginEvent(place: .page(pageID: pageID), event: .cancelled(node: popoverID))
            await reloadAll(invalidateCache: false)
        }
    }

    private func recordPluginEntries(from state: PluginViewState?) {
        guard case .loaded(let root) = state,
              let calNode = root.children.first(where: {
                  if case .calendar = $0.kind { return true }
                  return false
              }),
              case .calendar(_, let mode, let rawDate) = calNode.kind,
              mode == "month",
              let parsedDay = CalendarEntryParser.parseDay(rawDate, calendar: calendar) else {
            return
        }
        let key = CalendarMonthHelper.monthKey(for: parsedDay, calendar: calendar)
        entriesByMonth[key] = Self.parseEntries(from: state, calendar: calendar)
    }

    private func scheduleMonthSync(for targetMonthID: String, debounce: Bool) {
        syncTask?.cancel()
        if entriesByMonth[targetMonthID] != nil {
            return
        }
        syncTask = Task { @MainActor in
            if debounce {
                try? await Task.sleep(nanoseconds: 180_000_000)
            }
            guard !Task.isCancelled, currentMode == "month" else { return }
            _ = await stepPluginToMonth(targetMonthID)
        }
    }

    @discardableResult
    private func stepPluginToMonth(_ targetMonthID: String) async -> Bool {
        guard let targetStart = CalendarMonthHelper.monthDate(fromKey: targetMonthID, calendar: calendar) else {
            return false
        }
        let todayStart = CalendarMonthHelper.monthStart(for: Date(), calendar: calendar)

        for _ in 0..<30 {
            guard !Task.isCancelled, currentMode == "month" else { return false }
            guard let currentKey = Self.monthKey(from: pageState, calendar: calendar),
                  let currentStart = CalendarMonthHelper.monthDate(fromKey: currentKey, calendar: calendar) else {
                return false
            }
            let delta = CalendarMonthHelper.monthDelta(from: currentStart, to: targetStart, calendar: calendar)
            if delta == 0 {
                recordPluginEntries(from: pageState)
                return true
            }
            let todayDelta = abs(CalendarMonthHelper.monthDelta(from: todayStart, to: targetStart, calendar: calendar))
            let eventName: String
            if todayDelta + 1 < abs(delta) {
                eventName = "today"
            } else {
                eventName = delta > 0 ? "next" : "previous"
            }
            let beforeKey = currentKey
            await app.sendPluginEvent(place: .page(pageID: pageID), event: .pressed(node: eventName))
            var updated = false
            for _ in 0..<8 {
                let nextPage = await app.pluginView(place: .page(pageID: pageID))
                if nextPage.isLoaded {
                    pageState = nextPage
                    recordPluginEntries(from: nextPage)
                    if Self.monthKey(from: nextPage, calendar: calendar) != beforeKey {
                        updated = true
                        break
                    }
                }
                try? await Task.sleep(nanoseconds: 60_000_000)
            }
            if !updated {
                return false
            }
        }
        return Self.monthKey(from: pageState, calendar: calendar) == targetMonthID
    }

    private func reloadAll(invalidateCache: Bool) async {
        let nextPage = await app.pluginView(place: .page(pageID: pageID))
        if !(nextPage.isFailed && pageState?.isLoaded == true) {
            pageState = nextPage
        }
        let nextSidebar = await app.pluginView(place: .sidebar(pageID: pageID))
        if !(nextSidebar.isFailed && sidebarState?.isLoaded == true) {
            sidebarState = nextSidebar
        }
        if invalidateCache {
            entriesByMonth.removeAll()
        }
        recordPluginEntries(from: pageState)
        if currentMode == "month",
           let pluginMonth = activePluginMonthKey,
           entriesByMonth[visibleMonthID] == nil,
           visibleMonthID != pluginMonth {
            scheduleMonthSync(for: visibleMonthID, debounce: false)
        }
    }

    private func sendPageEvent(_ event: PluginEvent, onComplete: (() -> Void)? = nil) {
        Task { @MainActor in
            let before = pageState
            await app.sendPluginEvent(place: .page(pageID: pageID), event: event)
            await reloadAll(invalidateCache: false)
            for _ in 0..<8 where pageState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll(invalidateCache: false)
            }
            onComplete?()
        }
    }

    private func sendSidebarEvent(_ event: PluginEvent) {
        Task { @MainActor in
            let before = sidebarState
            await app.sendPluginEvent(place: .sidebar(pageID: pageID), event: event)
            await reloadAll(invalidateCache: true)
            for _ in 0..<8 where sidebarState == before {
                try? await Task.sleep(nanoseconds: 80_000_000)
                await reloadAll(invalidateCache: true)
            }
        }
    }
}

// MARK: - Continuous Vertical Month Grid (Apple Calendar style)

private struct MonthCalendarView: View {
    let months: [Date]
    let entriesByMonth: [String: [ParsedCalendarEntry]]
    let fallbackEntries: [ParsedCalendarEntry]
    let fallbackMonthID: String?
    @Binding var visibleMonthID: String
    @Binding var scrollToMonthRequest: ScrollToMonthRequest?
    let navTitle: String
    let todayCircleColor: Color
    let onSelectDay: (Date) -> Void
    let onSelectEntry: (ParsedCalendarEntry, Date) -> Void

    @Environment(\.colorScheme) private var colorScheme
    @State private var rowHeight: CGFloat = 104
    @State private var didPerformInitialScroll = false
    private let calendar = Calendar.current

    private var weekdaySymbols: [String] {
        let symbols = calendar.veryShortWeekdaySymbols
        let start = max(0, calendar.firstWeekday - 1)
        return Array(symbols[start...] + symbols[..<start])
    }

    private var currentMonthID: String {
        CalendarMonthHelper.monthKey(for: Date(), calendar: calendar)
    }

    var body: some View {
        let titleHeight: CGFloat = 46
        let headerHeight: CGFloat = 24
        let chromeHeight = titleHeight + headerHeight + 0.5
        let monthLabelHeight: CGFloat = 38

        ScrollViewReader { proxy in
            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 0) {
                    ForEach(months, id: \.self) { monthStart in
                        let key = CalendarMonthHelper.monthKey(for: monthStart, calendar: calendar)
                        let monthEntries = entriesByMonth[key] ?? (key == fallbackMonthID ? fallbackEntries : [])
                        VStack(spacing: 0) {
                            monthHeaderRow(monthStart: monthStart, monthKey: key, height: monthLabelHeight)
                            monthWeeksGrid(
                                monthStart: monthStart,
                                entries: monthEntries,
                                rowHeight: rowHeight
                            )
                            .id("weeks:\(key)")
                        }
                        .background(
                            GeometryReader { geo in
                                let frame = geo.frame(in: .named("calendarMonthScroll"))
                                Color.clear.preference(
                                    key: MonthFramesPreferenceKey.self,
                                    value: [MonthFrame(id: key, minY: frame.minY, maxY: frame.maxY)]
                                )
                            }
                        )
                    }
                }
                .padding(.bottom, 96)
            }
            .coordinateSpace(name: "calendarMonthScroll")
            .safeAreaInset(edge: .top, spacing: 0) {
                VStack(spacing: 0) {
                    HStack {
                        Text(navTitle)
                            .font(.system(size: 34, weight: .bold))
                            .foregroundStyle(.primary)
                            .lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .padding(.horizontal, 16)
                    .frame(height: titleHeight, alignment: .center)

                    weekdayHeader
                        .frame(height: headerHeight)
                    Rectangle()
                        .fill(Color(uiColor: .separator).opacity(0.45))
                        .frame(height: 0.5)
                }
                .background(Color(uiColor: .systemBackground))
            }
            .background(
                GeometryReader { geometry in
                    Color.clear
                        .onAppear { updateRowHeight(for: geometry.size.height, chromeHeight: chromeHeight) }
                        .onChange(of: geometry.size.height) { _, newHeight in
                            updateRowHeight(for: newHeight, chromeHeight: chromeHeight)
                        }
                }
            )
            .background(Color(uiColor: .systemBackground))
            .onPreferenceChange(MonthFramesPreferenceKey.self) { frames in
                guard didPerformInitialScroll, !frames.isEmpty else { return }
                let probeY = chromeHeight + rowHeight * 0.55
                if let match = frames.first(where: { $0.minY <= probeY && $0.maxY >= probeY }) {
                    if visibleMonthID != match.id {
                        visibleMonthID = match.id
                    }
                }
            }
            .onAppear {
                guard !didPerformInitialScroll else { return }
                let target = "weeks:\(visibleMonthID)"
                var tx = Transaction()
                tx.disablesAnimations = true
                withTransaction(tx) {
                    proxy.scrollTo(target, anchor: .top)
                }
                DispatchQueue.main.async {
                    var tx2 = Transaction()
                    tx2.disablesAnimations = true
                    withTransaction(tx2) {
                        proxy.scrollTo(target, anchor: .top)
                    }
                    didPerformInitialScroll = true
                }
            }
            .onChange(of: scrollToMonthRequest) { _, request in
                guard let request else { return }
                let target = "weeks:\(request.monthID)"
                if request.animated {
                    withAnimation(.easeInOut(duration: 0.28)) {
                        proxy.scrollTo(target, anchor: .top)
                    }
                } else {
                    var tx = Transaction()
                    tx.disablesAnimations = true
                    withTransaction(tx) {
                        proxy.scrollTo(target, anchor: .top)
                    }
                }
                scrollToMonthRequest = nil
            }
        }
    }

    private func updateRowHeight(for availableHeight: CGFloat, chromeHeight: CGFloat) {
        let viewport = max(440, availableHeight - chromeHeight - 8)
        let computed = max(92, min(112, floor(viewport / 5)))
        if abs(computed - rowHeight) > 1 {
            rowHeight = computed
        }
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

    private func monthHeaderRow(monthStart: Date, monthKey: String, height: CGFloat) -> some View {
        let isCurrentMonth = monthKey == currentMonthID
        let isPinned = monthKey == visibleMonthID
        return HStack {
            Text(CalendarMonthHelper.monthTitle(for: monthStart, calendar: calendar))
                .font(.system(size: 20, weight: .bold))
                .foregroundStyle(isCurrentMonth ? todayCircleColor : Color.primary)
                .opacity(isPinned ? 0 : 1)
                .animation(.easeInOut(duration: 0.12), value: isPinned)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 14)
        .padding(.bottom, 4)
        .frame(height: height, alignment: .bottom)
        .background(Color(uiColor: .systemBackground))
    }

    private func monthWeeksGrid(
        monthStart: Date,
        entries: [ParsedCalendarEntry],
        rowHeight: CGFloat
    ) -> some View {
        let weeks = CalendarMonthHelper.weeks(for: monthStart, calendar: calendar)
        return VStack(spacing: 0) {
            ForEach(Array(weeks.enumerated()), id: \.offset) { index, week in
                Rectangle()
                    .fill(Color(uiColor: .separator).opacity(index == 0 ? 0.35 : 0.38))
                    .frame(height: 0.5)

                HStack(alignment: .top, spacing: 0) {
                    ForEach(0..<7, id: \.self) { col in
                        if let day = week[col] {
                            monthCell(day, entries: entries, rowHeight: rowHeight)
                        } else {
                            Color.clear
                                .frame(maxWidth: .infinity)
                                .frame(height: rowHeight)
                        }
                    }
                }
            }
        }
    }

    private func monthCell(_ day: Date, entries: [ParsedCalendarEntry], rowHeight: CGFloat) -> some View {
        let isToday = calendar.isDateInToday(day)
        let isWeekend = calendar.isDateInWeekend(day)
        let dayEntries = entries.filter { $0.occurs(on: day, calendar: calendar) }
        let layout = CalendarMonthHelper.visiblePillLayout(entryCount: dayEntries.count, rowHeight: rowHeight)
        let dayID = CalendarMonthHelper.dayKey(for: day, calendar: calendar)

        return VStack(spacing: 3) {
            Button {
                onSelectDay(day)
            } label: {
                Text("\(calendar.component(.day, from: day))")
                    .font(.system(size: 16, weight: isToday ? .bold : .semibold))
                    .foregroundStyle(isToday ? Color.white : (isWeekend ? Color.secondary : Color.primary))
                    .frame(width: 30, height: 30)
                    .background {
                        if isToday {
                            Circle().fill(todayCircleColor)
                        }
                    }
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("\(DateText.fullDay(day))\(isToday ? ", " + L10n.tr("Today") : "")\(dayEntries.isEmpty ? "" : ", " + L10n.count(dayEntries.count, one: "%d item", other: "%d items"))")
            .accessibilityIdentifier("calendar-day-\(dayID)")

            VStack(spacing: 2) {
                ForEach(dayEntries.prefix(layout.shown)) { entry in
                    let tint = Theme.tint(named: entry.colorName ?? "indigo")
                    Button {
                        onSelectEntry(entry, day)
                    } label: {
                        Text(entry.title)
                            .font(.system(size: 10, weight: .semibold))
                            .foregroundStyle(colorScheme == .dark ? .white.opacity(0.95) : tint)
                            .lineLimit(1)
                            .truncationMode(.tail)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 4)
                            .frame(height: 16)
                            .background(
                                RoundedRectangle(cornerRadius: 4, style: .continuous)
                                    .fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.18))
                            )
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(entry.title)
                    .accessibilityIdentifier("calendar-entry-\(entry.id)")
                }
            }
            .padding(.horizontal, 1.5)

            Button {
                onSelectDay(day)
            } label: {
                VStack(spacing: 0) {
                    if layout.overflow > 0 {
                        Text("+\(layout.overflow)")
                            .font(.system(size: 10, weight: .semibold))
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .frame(height: 12, alignment: .center)
                            .padding(.horizontal, 4.5)
                    }
                    Spacer(minLength: 0)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHidden(true)
        }
        .padding(.top, 5)
        .padding(.bottom, 6)
        .frame(maxWidth: .infinity, alignment: .top)
        .frame(height: rowHeight, alignment: .top)
        .clipped()
    }
}

// MARK: - Pushed Day-in-Week Screen (Apple Calendar style)

private struct CalendarDayInWeekScreen: View {
    @Environment(\.dismiss) private var dismiss
    @Binding var selectedDay: Date
    let entriesProvider: (Date) -> [ParsedCalendarEntry]
    let backTitle: String
    let todayCircleColor: Color
    let showsRootChrome: Bool
    let toolbarMenu: AnyView
    let todayButtonBottomPadding: CGFloat
    let onSelectEntry: (ParsedCalendarEntry, Date) -> Void

    private let calendar = Calendar.current

    private var isToday: Bool {
        calendar.isDateInToday(selectedDay)
    }

    var body: some View {
        DayInWeekTimelineView(
            selectedDay: selectedDay,
            entries: entriesProvider(selectedDay),
            todayCircleColor: todayCircleColor,
            onSelectDay: { day in
                withAnimation(.easeInOut(duration: 0.16)) {
                    selectedDay = calendar.startOfDay(for: day)
                }
            },
            onSelectEntry: { entry in
                onSelectEntry(entry, selectedDay)
            },
            onStepWeek: { forward in
                if let next = calendar.date(byAdding: .day, value: forward ? 7 : -7, to: selectedDay) {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        selectedDay = calendar.startOfDay(for: next)
                    }
                }
            },
            onStepDay: { forward in
                if let next = calendar.date(byAdding: .day, value: forward ? 1 : -1, to: selectedDay) {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        selectedDay = calendar.startOfDay(for: next)
                    }
                }
            }
        )
        .overlay(alignment: .bottomLeading) {
            if !isToday {
                Button {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        selectedDay = calendar.startOfDay(for: Date())
                    }
                } label: {
                    todayPillSurface
                }
                .buttonStyle(.plain)
                .padding(.leading, 20)
                .padding(.bottom, todayButtonBottomPadding)
                .accessibilityLabel(L10n.tr("Today"))
                .accessibilityIdentifier("calendar-today-button")
                .transition(.scale(scale: 0.88).combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.18), value: isToday)
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(true)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button {
                    dismiss()
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: "chevron.left")
                            .font(.system(size: 16, weight: .semibold))
                        Text(backTitle)
                            .font(.system(size: 17, weight: .medium))
                    }
                    .foregroundStyle(.primary)
                }
                .accessibilityLabel(backTitle)
                .accessibilityIdentifier("calendar-back-button")
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                toolbarMenu
                if showsRootChrome {
                    SearchToolbarButton()
                }
            }
        }
        .hidesUniversalNewButton()
    }

    @ViewBuilder
    private var todayPillSurface: some View {
        if #available(iOS 26.0, *) {
            Text(L10n.tr("Today"))
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)
                .padding(.horizontal, 18)
                .frame(height: 50)
                .contentShape(Capsule())
                .glassEffect(.regular.interactive(), in: .capsule)
        } else {
            Text(L10n.tr("Today"))
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.primary)
                .padding(.horizontal, 18)
                .frame(height: 50)
                .background(.regularMaterial, in: Capsule())
                .overlay(Capsule().stroke(Theme.cardStroke, lineWidth: 1))
                .shadow(color: Color.black.opacity(0.14), radius: 10, x: 0, y: 4)
        }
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
            Text(L10n.tr("All\nday"))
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

// MARK: - Full-bleed Day-in-Week Timeline (Apple Calendar style)

private struct DayInWeekTimelineView: View {
    let selectedDay: Date
    let entries: [ParsedCalendarEntry]
    let todayCircleColor: Color
    let onSelectDay: (Date) -> Void
    let onSelectEntry: (ParsedCalendarEntry) -> Void
    let onStepWeek: (Bool) -> Void
    let onStepDay: (Bool) -> Void

    @Environment(\.colorScheme) private var colorScheme
    private let calendar = Calendar.current
    private let hourHeight: CGFloat = 54

    private var weekDays: [Date] {
        CalendarMonthHelper.weekDays(containing: selectedDay, calendar: calendar)
    }

    private var allDayEntries: [ParsedCalendarEntry] {
        entries.filter { $0.isAllDay && $0.occurs(on: selectedDay, calendar: calendar) }
    }

    private var timedEntries: [ParsedCalendarEntry] {
        entries
            .filter { !$0.isAllDay && $0.occurs(on: selectedDay, calendar: calendar) }
            .sorted { $0.startDate < $1.startDate }
    }

    private var initialScrollHour: Int {
        if let first = timedEntries.first {
            let hour = calendar.component(.hour, from: first.startDate)
            return max(0, min(hour - 1, 7))
        }
        return 7
    }

    var body: some View {
        VStack(spacing: 0) {
            interactiveWeekStrip
                .padding(.top, 4)
                .padding(.bottom, 8)
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 36)
                        .onEnded { value in
                            if abs(value.translation.width) > abs(value.translation.height) * 1.3 {
                                onStepWeek(value.translation.width < 0)
                            }
                        }
                )

            dateBanner

            if !allDayEntries.isEmpty {
                allDaySection
                Divider()
            }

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
                                let metrics = timelineMetrics(for: entry, on: selectedDay, hourHeight: hourHeight, calendar: calendar)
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
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .padding(.trailing, 12)
                                .offset(y: metrics.offset)
                                .accessibilityLabel("\(entry.title), \(entry.timeLabel)")
                            }

                            if calendar.isDateInToday(selectedDay) {
                                currentTimeLine
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: hourHeight * 24, alignment: .topLeading)
                    }
                    .padding(.top, 14)
                    .padding(.bottom, 108)
                }
                .clipped()
                .onAppear {
                    proxy.scrollTo(initialScrollHour, anchor: UnitPoint(x: 0, y: 0.04))
                }
                .onChange(of: selectedDay) { _, _ in
                    proxy.scrollTo(initialScrollHour, anchor: UnitPoint(x: 0, y: 0.04))
                }
                .gesture(
                    DragGesture(minimumDistance: 44)
                        .onEnded { value in
                            if abs(value.translation.width) > abs(value.translation.height) * 1.4 {
                                onStepDay(value.translation.width < 0)
                            }
                        }
                )
            }
        }
        .background(Color(uiColor: .systemBackground))
    }

    private var interactiveWeekStrip: some View {
        HStack(spacing: 0) {
            ForEach(weekDays, id: \.self) { day in
                let isSelected = calendar.isDate(day, inSameDayAs: selectedDay)
                let isToday = calendar.isDateInToday(day)
                let isWeekend = calendar.isDateInWeekend(day)
                let dayID = CalendarMonthHelper.dayKey(for: day, calendar: calendar)

                Button {
                    onSelectDay(day)
                } label: {
                    VStack(spacing: 5) {
                        Text(DateText.weekdayInitial(day))
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(isToday ? todayCircleColor : Color.secondary)

                        Text("\(calendar.component(.day, from: day))")
                            .font(.system(size: 17, weight: isSelected || isToday ? .bold : .medium))
                            .foregroundStyle(dayNumberForeground(isSelected: isSelected, isToday: isToday, isWeekend: isWeekend))
                            .frame(width: 38, height: 32)
                            .background {
                                if isSelected {
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .fill(isToday ? todayCircleColor : Color.primary)
                                }
                            }
                    }
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("\(DateText.fullDay(day))\(isToday ? ", " + L10n.tr("Today") : "")\(isSelected ? ", " + L10n.tr("Selected") : "")")
                .accessibilityIdentifier("week-strip-day-\(dayID)")
            }
        }
        .padding(.horizontal, 8)
    }

    private func dayNumberForeground(isSelected: Bool, isToday: Bool, isWeekend: Bool) -> Color {
        if isSelected {
            return isToday ? .white : Color(uiColor: .systemBackground)
        }
        if isToday {
            return todayCircleColor
        }
        return isWeekend ? .secondary : .primary
    }

    private var dateBanner: some View {
        VStack(spacing: 0) {
            Rectangle()
                .fill(Color(uiColor: .separator).opacity(0.45))
                .frame(height: 0.5)
            Text(CalendarMonthHelper.dayBannerText(for: selectedDay, calendar: calendar))
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(.primary)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 9)
                .background(Color(uiColor: .secondarySystemBackground).opacity(colorScheme == .dark ? 0.55 : 0.7))
                .accessibilityIdentifier("calendar-day-banner")
            Rectangle()
                .fill(Color(uiColor: .separator).opacity(0.45))
                .frame(height: 0.5)
        }
    }

    private var allDaySection: some View {
        HStack(alignment: .top, spacing: 10) {
            Text(L10n.tr("All day"))
                .font(.caption.weight(.medium))
                .foregroundStyle(.secondary)
                .frame(width: 52, alignment: .trailing)
                .padding(.top, 6)

            ScrollView(.vertical, showsIndicators: false) {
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
                                .padding(.vertical, 6)
                                .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(tint.opacity(colorScheme == .dark ? 0.34 : 0.16)))
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(entry.title)
                    }
                }
            }
            .frame(maxHeight: 112)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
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
