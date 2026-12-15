import Foundation

/// Locale-aware date and time labels shared by the store and the views.
enum DateText {
    static func time(_ date: Date) -> String {
        date.formatted(date: .omitted, time: .shortened)
    }

    static func eventTimeRange(start: Date, end: Date, isAllDay: Bool) -> String {
        if isAllDay { return "All day" }
        return "\(time(start)) – \(time(end))"
    }

    static func greeting(now: Date = Date(), calendar: Calendar = .current) -> String {
        let hour = calendar.component(.hour, from: now)
        switch hour {
        case 5..<12: return "Good morning"
        case 12..<18: return "Good afternoon"
        default: return "Good evening"
        }
    }

    static func fullDay(_ date: Date) -> String {
        date.formatted(.dateTime.weekday(.wide).month(.wide).day())
    }

    static func relative(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> String {
        let seconds = now.timeIntervalSince(date)
        if seconds < 60 { return "Just now" }
        if seconds < 3600 { return "\(Int(seconds / 60)) min ago" }
        if calendar.isDate(date, inSameDayAs: now) {
            return "Today, \(time(date))"
        }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
           calendar.isDate(date, inSameDayAs: yesterday) {
            return "Yesterday"
        }
        let days = calendar.dateComponents([.day], from: date, to: now).day ?? 0
        if days >= 0 && days < 7 {
            return date.formatted(.dateTime.weekday(.wide))
        }
        return date.formatted(.dateTime.day().month(.abbreviated))
    }

    /// A short due label for tasks: "Due today", "Due tomorrow", "Due Fri", or "Due 12 Jan".
    static func dueLabel(_ date: Date?, now: Date = Date(), calendar: Calendar = .current) -> String? {
        guard let date else { return nil }
        if calendar.isDate(date, inSameDayAs: now) { return "Due today" }
        if let tomorrow = calendar.date(byAdding: .day, value: 1, to: now),
           calendar.isDate(date, inSameDayAs: tomorrow) { return "Due tomorrow" }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
           calendar.isDate(date, inSameDayAs: yesterday) { return "Due yesterday" }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        if days > 1 && days < 7 {
            return "Due \(date.formatted(.dateTime.weekday(.abbreviated)))"
        }
        return "Due \(date.formatted(.dateTime.day().month(.abbreviated)))"
    }

    /// A day label for grouped task sections and calendar headers.
    static func dayBucket(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> TaskDayBucket {
        if calendar.isDate(date, inSameDayAs: now) { return .today }
        if calendar.isDate(date, inSameDayAs: calendar.date(byAdding: .day, value: 1, to: now) ?? now) { return .tomorrow }
        if date < calendar.startOfDay(for: now) { return .overdue }
        if calendar.isDate(date, inSameDayAs: calendar.date(byAdding: .day, value: -1, to: now) ?? now) { return .overdue }
        return .upcoming
    }

    static func monthAndYear(_ date: Date) -> String {
        date.formatted(.dateTime.month(.wide).year())
    }

    static func shortDayNumber(_ date: Date) -> String {
        date.formatted(.dateTime.day())
    }

    static func weekdayInitial(_ date: Date) -> String {
        String(date.formatted(.dateTime.weekday(.narrow)).prefix(2))
    }
}

enum TaskDayBucket: String, CaseIterable, Hashable {
    case today
    case tomorrow
    case upcoming
    case overdue
    case noDate
    case done

    var title: String {
        switch self {
        case .today: return "Today"
        case .tomorrow: return "Tomorrow"
        case .upcoming: return "Upcoming"
        case .overdue: return "Overdue"
        case .noDate: return "No date"
        case .done: return "Completed"
        }
    }
}
