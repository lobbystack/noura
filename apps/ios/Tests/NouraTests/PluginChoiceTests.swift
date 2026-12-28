import SwiftUI
import XCTest
@testable import Noura

/// How a choice in a plugin's page is laid out.
@MainActor
final class PluginChoiceTests: XCTestCase {
    /// An iPhone's width, less the margins of an Orb's settings.
    private let width = 370.0

    private func height(_ node: String, _ label: String, _ level: String, _ size: DynamicTypeSize) -> CGFloat {
        let row = PluginInputView(
            nodeID: node,
            label: label,
            initialValue: .choice("level"),
            choices: [PluginChoiceView(id: "level", label: level)]
        ) { _ in }
            .environmentObject(PluginFieldStore())
            .dynamicTypeSize(size)
        return UIHostingController(rootView: row).sizeThatFits(in: CGSize(width: width, height: 2_000)).height
    }

    /// An Orb's effort sits beside its name, in every language.
    func testEffortSitsBesideItsName() {
        for (label, level) in [("Effort", "Extra high"), ("Effort", "Très élevé"), ("Esfuerzo", "Predeterminado")] {
            XCTAssertLessThan(
                height("orb-effort", label, level, .large),
                height("another", label, level, .large) - 10,
                level
            )
        }
    }

    /// Where the two don't fit side by side, the value goes under the name.
    func testEffortGoesUnderItsNameWhereItDoesNotFit() {
        XCTAssertEqual(
            height("orb-effort", "Esfuerzo", "Predeterminado", .accessibility5),
            height("another", "Esfuerzo", "Predeterminado", .accessibility5),
            accuracy: 1
        )
    }

    /// Large text that still fits beside the name stays on one line.
    func testALargeEffortIsNotBrokenInTwo() throws {
        let row = PluginInputView(
            nodeID: "orb-effort",
            label: "Effort",
            initialValue: .choice("level"),
            choices: [PluginChoiceView(id: "level", label: "Élevé")]
        ) { _ in }
            .environmentObject(PluginFieldStore())
            .dynamicTypeSize(.accessibility5)
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: width, height: 400))
        window.rootViewController = UIHostingController(rootView: row)
        window.isHidden = false
        window.layoutIfNeeded()
        func labels(_ view: UIView) -> [UILabel] {
            ((view as? UILabel).map { [$0] } ?? []) + view.subviews.flatMap(labels)
        }
        let value = try XCTUnwrap(labels(window).first { $0.text == "Élevé" || $0.attributedText?.string == "Élevé" })
        XCTAssertLessThan(value.bounds.height, value.font.lineHeight * 1.5)
    }
}
