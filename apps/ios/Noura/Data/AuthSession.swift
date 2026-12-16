#if MOBILE_FFI_ENABLED
import AuthenticationServices
import UIKit

/// Presents the kernel's browser sign-in page through
/// `ASWebAuthenticationSession` with the `noura` callback scheme registered in
/// `Info.plist`. The kernel's device grant polls the sync server, so the
/// session can stay open until the account leaves the signing-in phase, and a
/// dismissal reports the cancellation back to the kernel.
@MainActor
final class AuthSessionPresenter: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = AuthSessionPresenter()

    private var session: ASWebAuthenticationSession?
    var onCancel: (() -> Void)?

    func open(url: URL, callbackScheme: String) {
        cancel()
        let session = ASWebAuthenticationSession(
            url: url,
            callbackURLScheme: callbackScheme
        ) { [weak self] callbackURL, error in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.session = nil
                if callbackURL == nil, let error = error as? ASWebAuthenticationSessionError,
                   error.code == .canceledLogin {
                    self.onCancel?()
                }
            }
        }
        session.presentationContextProvider = self
        session.prefersEphemeralWebBrowserSession = false
        self.session = session
        session.start()
    }

    func cancel() {
        session?.cancel()
        session = nil
    }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            if let window = scenes.flatMap(\.windows).first(where: \.isKeyWindow) {
                return window
            }
            if let window = scenes.first?.windows.first {
                return window
            }
            return UIWindow()
        }
    }
}
#endif
