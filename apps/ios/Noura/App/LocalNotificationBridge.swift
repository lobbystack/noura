import Foundation
import UserNotifications

/// Coordinates local `UNUserNotificationCenter` notifications for plugin
/// reminders (`noura:plugin/reminders@0.1.3`).
///
/// Notification permission is requested only when `requestPermission()` is
/// called (when the first reminder is scheduled), never on first launch.
@MainActor
final class LocalNotificationCoordinator: NSObject, UNUserNotificationCenterDelegate {
    static let shared = LocalNotificationCoordinator()

    private var handler: ((String, String?) -> Void)?
    private var pendingResponses: [(String, String?)] = []
    private var registeredCategories: [String: UNNotificationCategory] = [:]

    private override init() {
        super.init()
    }

    func installDelegate() {
        UNUserNotificationCenter.current().delegate = self
    }

    func configure(handler: @escaping (String, String?) -> Void) {
        self.handler = handler
        guard !pendingResponses.isEmpty else { return }
        let queued = pendingResponses
        pendingResponses.removeAll()
        for (key, action) in queued {
            handler(key, action)
        }
    }

    func requestPermission() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in
            // Denying notifications leaves local notes, tasks, and calendar working.
        }
    }

    func show(key: String, title: String, body: String, actions: [(id: String, label: String)]) {
        scheduleContent(key: key, trigger: nil, title: title, body: body, actions: actions)
    }

    func schedule(
        key: String,
        atUnixSecs: Int64,
        title: String,
        body: String,
        actions: [(id: String, label: String)]
    ) {
        let fireDate = Date(timeIntervalSince1970: TimeInterval(atUnixSecs))
        let trigger: UNNotificationTrigger?
        if fireDate <= Date() {
            trigger = nil
        } else {
            var utc = Calendar(identifier: .gregorian)
            utc.timeZone = TimeZone(secondsFromGMT: 0) ?? .current
            let components = utc.dateComponents([.year, .month, .day, .hour, .minute, .second], from: fireDate)
            trigger = UNCalendarNotificationTrigger(dateMatching: components, repeats: false)
        }
        scheduleContent(key: key, trigger: trigger, title: title, body: body, actions: actions)
    }

    func withdraw(key: String) {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: [key])
        center.removeDeliveredNotifications(withIdentifiers: [key])
    }

    private func scheduleContent(
        key: String,
        trigger: UNNotificationTrigger?,
        title: String,
        body: String,
        actions: [(id: String, label: String)]
    ) {
        let content = UNMutableNotificationContent()
        content.title = title
        if !body.isEmpty {
            content.body = body
        }
        content.sound = .default
        content.userInfo = ["key": key]
        if !actions.isEmpty {
            let categoryID = registerCategory(for: actions)
            content.categoryIdentifier = categoryID
        }
        let request = UNNotificationRequest(identifier: key, content: content, trigger: trigger)
        UNUserNotificationCenter.current().add(request) { _ in }
    }

    private func registerCategory(for actions: [(id: String, label: String)]) -> String {
        let signature = actions.map { "\($0.id)=\($0.label)" }.joined(separator: "|")
        let categoryID = "noura.reminder.\(signature.hashValue)"
        if registeredCategories[categoryID] == nil {
            let items = actions.map { action in
                UNNotificationAction(identifier: action.id, title: action.label, options: [])
            }
            let category = UNNotificationCategory(
                identifier: categoryID,
                actions: items,
                intentIdentifiers: [],
                options: []
            )
            registeredCategories[categoryID] = category
            UNUserNotificationCenter.current().setNotificationCategories(Set(registeredCategories.values))
        }
        return categoryID
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .sound, .badge])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        defer { completionHandler() }
        guard response.actionIdentifier != UNNotificationDismissActionIdentifier,
              let key = response.notification.request.content.userInfo["key"] as? String else {
            return
        }
        let action: String? = response.actionIdentifier == UNNotificationDefaultActionIdentifier
            ? nil
            : response.actionIdentifier
        Task { @MainActor in
            if let handler = LocalNotificationCoordinator.shared.handler {
                handler(key, action)
            } else {
                LocalNotificationCoordinator.shared.pendingResponses.append((key, action))
            }
        }
    }
}

#if MOBILE_FFI_ENABLED
/// Foreign bridge passed to `MobileApp.setNotificationBridge`.
final class FFINotificationBridge: NotificationBridge, @unchecked Sendable {
    func requestPermission() {
        Task { @MainActor in
            LocalNotificationCoordinator.shared.requestPermission()
        }
    }

    func show(key: String, title: String, body: String, actions: [NotificationActionSpec]) {
        let mapped = actions.map { (id: $0.id, label: $0.label) }
        Task { @MainActor in
            LocalNotificationCoordinator.shared.show(key: key, title: title, body: body, actions: mapped)
        }
    }

    func schedule(
        key: String,
        atUnixSecs: Int64,
        title: String,
        body: String,
        actions: [NotificationActionSpec]
    ) {
        let mapped = actions.map { (id: $0.id, label: $0.label) }
        Task { @MainActor in
            LocalNotificationCoordinator.shared.schedule(
                key: key,
                atUnixSecs: atUnixSecs,
                title: title,
                body: body,
                actions: mapped
            )
        }
    }

    func withdraw(key: String) {
        Task { @MainActor in
            LocalNotificationCoordinator.shared.withdraw(key: key)
        }
    }
}
#endif
