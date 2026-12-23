import UIKit

/// Shows a problem over whatever is on screen, sheets included, for work the
/// person started that has no view of its own to report in.
@MainActor
enum ProblemAlert {
    static func show(_ message: String) {
        guard let top = topViewController(), !(top is UIAlertController) else { return }
        let alert = UIAlertController(title: L10n.tr("That didn't work"), message: message, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: L10n.tr("OK"), style: .cancel))
        top.present(alert, animated: true)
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
