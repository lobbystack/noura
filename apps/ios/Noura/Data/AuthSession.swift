#if MOBILE_FFI_ENABLED
import AuthenticationServices
import UIKit

/// Presents the kernel's browser sign-in page through
/// `ASWebAuthenticationSession` with the `noura` callback scheme registered in
/// `Info.plist`. The kernel's device grant polls the sync server, so dismissing
/// the sheet leaves the code visible in Noura while the sign-in keeps waiting;
/// the kernel cancels the sheet once the account leaves the signing-in phase.
@MainActor
final class AuthSessionPresenter: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = AuthSessionPresenter()

    private var session: ASWebAuthenticationSession?

    func open(url: URL, callbackScheme: String) {
        cancel()
        let session = ASWebAuthenticationSession(
            url: url,
            callbackURLScheme: callbackScheme
        ) { [weak self] _, _ in
            Task { @MainActor [weak self] in
                self?.session = nil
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
