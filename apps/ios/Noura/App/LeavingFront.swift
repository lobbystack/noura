import SwiftUI

/// Noura leaves the front: the app switcher opens, a call comes in or another
/// app takes over. You can end Noura from the app switcher before iOS sends
/// it to the background, so what you typed saves now.
@MainActor
enum LeavingFront {
    static let notification = Notification.Name("noura.leavesFront")
    /// True while the system is ending Noura, so open fields hand over their
    /// text directly on this thread.
    private(set) static var isTerminating = false
    private static var taskID: UIBackgroundTaskIdentifier = .invalid
    private static var asking: Task<Void, Never>?
    private static var generation = 0

    /// Has every open field send its text, then runs `flush` once the kernel
    /// has it all, asks sync to save typed notes, and keeps asking while the
    /// answer is no, until Noura is back in front or iOS runs out of time.
    static func save(_ flush: @escaping @MainActor () async -> Void, saveTyping: @escaping @MainActor () -> TypingSave) {
        NotificationCenter.default.post(name: notification, object: nil)
        let application = UIApplication.shared
        if taskID == .invalid {
            var started: UIBackgroundTaskIdentifier = .invalid
            started = application.beginBackgroundTask(withName: "Save text") {
                Task { @MainActor in
                    if taskID == started {
                        taskID = .invalid
                        application.endBackgroundTask(started)
                    }
                }
            }
            taskID = started
        }
        generation += 1
        let mine = generation
        asking?.cancel()
        asking = Task { @MainActor in
            await flush()
            guard !Task.isCancelled, mine == generation else { return }
            var save = saveTyping()
            while !Task.isCancelled, mine == generation {
                let state = save.onDisk()
                if state == true { break }
                if UIApplication.shared.applicationState == .active { break }
                let remaining = UIApplication.shared.backgroundTimeRemaining
                if remaining.isFinite, remaining <= 3 { break }
                if state == false {
                    save = saveTyping()
                    continue
                }
                try? await Task.sleep(nanoseconds: 40_000_000)
            }
            finish(mine)
        }
    }

    /// Noura is back in front: stop asking and end the background task.
    static func returnedToFront() {
        guard asking != nil || taskID != .invalid else { return }
        generation += 1
        asking?.cancel()
        asking = nil
        if taskID != .invalid {
            let id = taskID
            taskID = .invalid
            UIApplication.shared.endBackgroundTask(id)
        }
    }

    /// iOS is ending Noura. The handler has to block this thread until done:
    /// fields hand over their text, the kernel's queue empties, sync is asked
    /// once, and its answer is watched for 2 seconds at most.
    static func terminate(flush: @escaping @MainActor () -> Void, saveTyping: @escaping @MainActor () -> TypingSave) {
        generation += 1
        asking?.cancel()
        asking = nil
        if taskID != .invalid {
            let id = taskID
            taskID = .invalid
            UIApplication.shared.endBackgroundTask(id)
        }
        isTerminating = true
        NotificationCenter.default.post(name: notification, object: nil)
        isTerminating = false
        flush()
        let save = saveTyping()
        let deadline = Date().addingTimeInterval(2)
        while Date() < deadline {
            if save.onDisk() != nil { return }
            Thread.sleep(forTimeInterval: 0.02)
        }
    }

    private static func finish(_ mine: Int) {
        guard mine == generation, taskID != .invalid else { return }
        let id = taskID
        taskID = .invalid
        asking = nil
        UIApplication.shared.endBackgroundTask(id)
    }
}

extension View {
    /// Runs `send` when Noura leaves the front. You may go on typing after it.
    func onLeavingFront(_ send: @escaping () -> Void) -> some View {
        onReceive(NotificationCenter.default.publisher(for: LeavingFront.notification)) { _ in send() }
    }
}
