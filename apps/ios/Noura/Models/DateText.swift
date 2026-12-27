import Foundation

/// Locale-aware date and time labels shared by the store and the views.
enum DateText {
    /// `date` in the interface's language, with the parts `template` asks
    /// for in that language's own order, ready to start a line.
    static func label(_ date: Date, _ template: String) -> String {
        let formatter = DateFormatter()
        formatter.locale = L10n.locale
        formatter.setLocalizedDateFormatFromTemplate(template)
        return capitalized(formatter.string(from: date))
    }

    /// French and Spanish write months and days in lower case, except where
    /// one starts a line.
    static func capitalized(_ text: String) -> String {
        text.prefix(1).uppercased(with: L10n.locale) + text.dropFirst()
    }

    static func time(_ date: Date) -> String {
        date.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: L10n.locale))
    }

    static func eventTimeRange(start: Date, end: Date, isAllDay: Bool) -> String {
        if isAllDay { return L10n.tr("All day") }
        return "\(time(start)) – \(time(end))"
    }

    static func greeting(now: Date = Date(), calendar: Calendar = .current) -> String {
        let hour = calendar.component(.hour, from: now)
        switch hour {
        case 5..<12: return L10n.tr("Good morning")
        case 12..<18: return L10n.tr("Good afternoon")
        default: return L10n.tr("Good evening")
        }
    }

    static func fullDay(_ date: Date) -> String {
        label(date, "MMMMEEEEd")
    }

    static func relative(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> String {
        let seconds = now.timeIntervalSince(date)
        if seconds < 60 { return L10n.tr("Just now") }
        if seconds < 3600 { return L10n.format("%d min ago", Int(seconds / 60)) }
        if calendar.isDate(date, inSameDayAs: now) {
            return L10n.format("Today, %@", time(date))
        }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
           calendar.isDate(date, inSameDayAs: yesterday) {
            return L10n.tr("Yesterday")
        }
        let days = calendar.dateComponents([.day], from: date, to: now).day ?? 0
        if days >= 0 && days < 7 {
            return label(date, "EEEE")
        }
        return date.formatted(Date.FormatStyle().day().month(.abbreviated).locale(L10n.locale))
    }

    /// A short due label for tasks: "Due today", "Due tomorrow", "Due Fri", or "Due 12 Jan".
    static func dueLabel(_ date: Date?, now: Date = Date(), calendar: Calendar = .current) -> String? {
        guard let date else { return nil }
        if calendar.isDate(date, inSameDayAs: now) { return L10n.tr("Due today") }
        if let tomorrow = calendar.date(byAdding: .day, value: 1, to: now),
           calendar.isDate(date, inSameDayAs: tomorrow) { return L10n.tr("Due tomorrow") }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
           calendar.isDate(date, inSameDayAs: yesterday) { return L10n.tr("Due yesterday") }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        if days > 1 && days < 7 {
            return L10n.format("Due %@", date.formatted(Date.FormatStyle().weekday(.abbreviated).locale(L10n.locale)))
        }
        return L10n.format("Due %@", date.formatted(Date.FormatStyle().day().month(.abbreviated).locale(L10n.locale)))
    }

    static func monthAndYear(_ date: Date) -> String {
        label(date, "yMMMM")
    }

    static func shortDayNumber(_ date: Date) -> String {
        date.formatted(Date.FormatStyle().day().locale(L10n.locale))
    }

    static func weekdayInitial(_ date: Date) -> String {
        String(date.formatted(Date.FormatStyle().weekday(.narrow).locale(L10n.locale)).prefix(2))
    }
}
