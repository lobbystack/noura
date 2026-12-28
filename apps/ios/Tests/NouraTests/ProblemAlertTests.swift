import SwiftUI
import XCTest
@testable import Noura

@MainActor
final class ProblemAlertTests: XCTestCase {
    private final class Sheet: ObservableObject {
        @Published var isOpen = false
    }

    private struct Page: View {
        @ObservedObject var sheet: Sheet

        var body: some View {
            Color.clear.sheet(isPresented: $sheet.isOpen) { Text(verbatim: "Settings") }
        }
    }

    /// A link that opens a sheet can start Noura while text that wasn't saved
    /// waits to be offered.
    func testAMessageAndASheetBothOpen() async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let before = scene.windows.first(where: \.isKeyWindow)
        let sheet = Sheet()
        let host = UIHostingController(rootView: Page(sheet: sheet))
        let window = UIWindow(windowScene: scene)
        window.rootViewController = host
        window.makeKeyAndVisible()
        defer {
            ProblemAlert.window?.isHidden = true
            ProblemAlert.window = nil
            window.isHidden = true
            before?.makeKey()
        }
        try await Task.sleep(nanoseconds: 300_000_000)

        ProblemAlert.show(KernelNotice(
            title: "Your text wasn't saved",
            message: "",
            copy: .init(label: "Copy text", text: "Lost words")
        ))
        sheet.isOpen = true
        try await Task.sleep(nanoseconds: 2_000_000_000)

        let alerts = scene.windows.compactMap { shown in
            sequence(first: shown.rootViewController, next: { $0?.presentedViewController })
                .compactMap { $0 as? UIAlertController }.first
        }
        XCTAssertEqual(alerts.map(\.title), ["Your text wasn't saved"])
        XCTAssertNotNil(host.presentedViewController)
        XCTAssertFalse(host.presentedViewController is UIAlertController)
    }
}
