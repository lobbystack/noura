import SwiftUI
import XCTest
@testable import Noura

@MainActor
final class LeavingFrontTests: XCTestCase {
    /// The app switcher makes Noura inactive first. What you typed goes then,
    /// not once Noura is in the background, and the field keeps it.
    func testTypedTextIsSentAsSoonAsNouraIsInactive() throws {
        var sent: [PluginEvent] = []
        let window = window(PluginEditableView(
            nodeID: "selected-description", label: "Description", initialValue: "Pack.",
            style: "body", focus: false, icon: nil
        ) { sent.append($0) }
            .environmentObject(PluginFieldStore()))
        let field = try XCTUnwrap(textView(in: window))
        XCTAssertTrue(field.becomeFirstResponder())
        type(" Bring the tent.", in: field)
        XCTAssertEqual(sent, [])

        leaveFront()
        let first = PluginEvent.changed(node: "selected-description", value: .multiline("Pack. Bring the tent."), over: "Pack.")
        XCTAssertEqual(sent, [first])
        XCTAssertEqual(field.text, "Pack. Bring the tent.")

        // You come back, say from Control Center, and go on.
        leaveFront()
        XCTAssertEqual(sent, [first], "the same text goes once")
        type(" And water.", in: field)
        leaveFront()
        XCTAssertEqual(sent, [first, .changed(
            node: "selected-description", value: .multiline("Pack. Bring the tent. And water."), over: "Pack. Bring the tent."
        )])
    }

    /// A line that adds something waits, or Control Center would add half of
    /// it.
    func testALineThatAddsSomethingWaits() throws {
        var sent: [PluginEvent] = []
        let window = window(PluginEditableView(
            nodeID: "new-task", label: "New task", initialValue: "",
            style: "add", focus: false, icon: nil
        ) { sent.append($0) }
            .environmentObject(PluginFieldStore()))
        let field = try XCTUnwrap(textField(in: window))
        XCTAssertTrue(field.becomeFirstResponder())
        field.insertText("Buy")
        settle()
        leaveFront()
        XCTAssertEqual(sent, [])
        XCTAssertEqual(field.text, "Buy")
    }

    /// iOS is ending Noura: fields hand over, the queue empties, then sync is
    /// asked once and its answer watched.
    func testTerminatingNouraFlushesThenAsksOnce() {
        var calls: [String] = []
        LeavingFront.terminate(flush: {
            calls.append("flush")
        }, saveTyping: {
            calls.append("ask")
            return TypingSave {
                calls.append("disk")
                return true
            }
        })
        XCTAssertEqual(calls, ["flush", "ask", "disk"])
        XCTAssertFalse(LeavingFront.isTerminating)
    }

    private func window(_ view: some View) -> UIWindow {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 375, height: 400))
        window.rootViewController = UIHostingController(rootView: view)
        window.makeKeyAndVisible()
        window.layoutIfNeeded()
        settle()
        return window
    }

    private func type(_ text: String, in field: UITextView) {
        field.selectedRange = NSRange(location: field.text.utf16.count, length: 0)
        field.insertText(text)
        settle()
    }

    private func leaveFront() {
        NotificationCenter.default.post(name: UIApplication.willResignActiveNotification, object: UIApplication.shared)
        settle()
    }

    private func settle() {
        RunLoop.main.run(until: Date().addingTimeInterval(0.3))
    }

    private func textView(in view: UIView) -> UITextView? {
        (view as? UITextView) ?? view.subviews.lazy.compactMap { self.textView(in: $0) }.first
    }

    private func textField(in view: UIView) -> UITextField? {
        (view as? UITextField) ?? view.subviews.lazy.compactMap { self.textField(in: $0) }.first
    }
}
