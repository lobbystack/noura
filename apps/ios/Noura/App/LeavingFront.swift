import SwiftUI

/// Noura leaves the front: the app switcher opens, a call comes in or another
/// app takes over. You can end Noura from the app switcher before iOS sends
/// it to the background, so what you typed saves now.
@MainActor
enum LeavingFront {
    static let notification = Notification.Name("noura.leavesFront")

    /// Has every open field send its text, then runs `flush` once the kernel
    /// has it all. iOS gives the app time to finish.
    static func save(_ flush: @escaping @MainActor () async -> Void) {
        let application = UIApplication.shared
        var assertion = UIBackgroundTaskIdentifier.invalid
        let end = {
            guard assertion != .invalid else { return }
            application.endBackgroundTask(assertion)
            assertion = .invalid
        }
        assertion = application.beginBackgroundTask(withName: "Save text", expirationHandler: end)
        NotificationCenter.default.post(name: notification, object: nil)
        Task {
            await flush()
            end()
        }
    }
}

extension View {
    /// Runs `send` when Noura leaves the front. You may go on typing after it.
    func onLeavingFront(_ send: @escaping () -> Void) -> some View {
        onReceive(NotificationCenter.default.publisher(for: LeavingFront.notification)) { _ in send() }
    }
}
