import UIKit

/// Shows a problem over whatever is on screen, sheets included, for work the
/// person started that has no view of its own to report in.
@MainActor
enum ProblemAlert {
    static func show(_ message: String) {
        show(KernelNotice(title: L10n.tr("That didn't work"), message: message))
    }

    /// The window of the message on screen. It has its own, because a sheet
    /// that opens at the same moment from the same screen would keep both from
    /// showing.
    static var window: UIWindow?

    /// Text that wasn't saved has nowhere else to go, so it waits for an
    /// alert already there.
    static func show(_ notice: KernelNotice, answered: @escaping () -> Void = {}) {
        let below = windowBelow()
        guard window == nil, let below, let scene = below.windowScene, !showsAlert(below) else {
            if notice.copy == nil { return }
            Task {
                try? await Task.sleep(nanoseconds: 200_000_000)
                show(notice, answered: answered)
            }
            return
        }
        let own = UIWindow(windowScene: scene)
        own.windowLevel = .alert
        own.overrideUserInterfaceStyle = below.traitCollection.userInterfaceStyle
        own.rootViewController = UIViewController()
        window = own
        own.makeKeyAndVisible()
        own.rootViewController?.present(alert(for: notice) { [weak below] in
            own.isHidden = true
            window = nil
            below?.makeKey()
            answered()
        }, animated: true)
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

    private static func windowBelow() -> UIWindow? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        return scene?.windows.first(where: \.isKeyWindow) ?? scene?.windows.first
    }

    private static func showsAlert(_ window: UIWindow) -> Bool {
        var top = window.rootViewController
        while let presented = top?.presentedViewController, !presented.isBeingDismissed {
            top = presented
        }
        return top is UIAlertController
    }
}
