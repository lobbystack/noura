import XCTest
@testable import Noura

final class EditorSaveStateTests: XCTestCase {
    /// Sync doesn't say when your words are on disk, so a synced note can't.
    func testASyncedNoteNeverSaysSaved() {
        let states: [EditorSaveState] = [.loading, .saved(nil), .edited, .saving]
        for state in states {
            XCTAssertNil(state.shown(inSyncedNote: true))
            XCTAssertEqual(state.shown(inSyncedNote: false), state)
        }
        let failed = EditorSaveState.failed("The disk is full.")
        XCTAssertEqual(failed.shown(inSyncedNote: true), failed)
    }

    /// You type a letter and take it back while the save with the letter is
    /// still running.
    func testTextTakenBackDuringASaveIsntSavedYet() {
        XCTAssertEqual(EditorSaveState.backToSaved(at: nil, whileSaving: true), .saving)
        XCTAssertEqual(EditorSaveState.backToSaved(at: nil, whileSaving: false), .saved(nil))
    }
}
