import UIKit

/// Shows a problem over whatever is on screen, sheets included, for work the
/// person started that has no view of its own to report in.
@MainActor
enum ProblemAlert {
    static func show(_ message: String) {
        show(KernelNotice(title: L10n.tr("That didn't work"), message: message))
    }

    /// It waits for a sheet that closes. Text that wasn't saved has nowhere
    /// else to go, so it also waits for an alert already there.
    static func show(_ notice: KernelNotice, answered: @escaping () -> Void = {}) {
        let top = topViewController()
        let busy = top == nil || top is UIAlertController
        if busy, notice.copy == nil { return }
        if !busy, let top, top.presentedViewController == nil {
            top.present(alert(for: notice, answered: answered), animated: true)
            return
        }
        Task {
            try? await Task.sleep(nanoseconds: 200_000_000)
            show(notice, answered: answered)
        }
    }

    static func alert(for notice: KernelNotice, answered: @escaping () -> Void = {}) -> UIAlertController {
        let alert = UIAlertController(title: notice.title, message: notice.message.isEmpty ? nil : notice.message, preferredStyle: .alert)
        if let copy = notice.copy {
            let action = UIAlertAction(title: copy.label, style: .default) { _ in
                UIPasteboard.general.string = copy.text
                answered()
            }
            alert.addAction(action)
            alert.preferredAction = action
        }
        alert.addAction(UIAlertAction(title: L10n.tr("OK"), style: .cancel) { _ in answered() })
        return alert
    }

    private static func topViewController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var top = scene?.windows.first(where: \.isKeyWindow)?.rootViewController
            ?? scene?.windows.first?.rootViewController
        while let presented = top?.presentedViewController, !presented.isBeingDismissed {
            top = presented
        }
        return top
    }
}
