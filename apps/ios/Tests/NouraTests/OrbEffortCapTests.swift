import XCTest
@testable import Noura

/// Remove with `OrbEffortCap` in TestFlight build 2.
final class OrbEffortCapTests: XCTestCase {
    private let levels = ["low", "medium", "high", "xhigh", "max"].map { PluginChoiceView(id: $0, label: $0) }

    private func offered(_ node: String, _ chosen: String?) -> [String] {
        OrbEffortCap.offered(levels, node: node, chosen: chosen).map(\.id)
    }

    func testAnOrbStopsAtHigh() {
        XCTAssertEqual(offered("orb-effort", "medium"), ["low", "medium", "high"])
        XCTAssertEqual(offered("orb-effort", nil), ["low", "medium", "high"])
    }

    func testAnOrbKeepsTheLevelItHas() {
        XCTAssertEqual(offered("orb-effort", "xhigh"), ["low", "medium", "high", "xhigh"])
        XCTAssertEqual(offered("orb-effort", "max"), ["low", "medium", "high", "max"])
    }

    func testChatOffersEveryLevel() {
        XCTAssertEqual(offered("chat-effort", "low"), levels.map(\.id))
    }
}
