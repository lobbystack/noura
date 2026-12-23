import XCTest
@testable import Noura

final class MarkdownBlockTests: XCTestCase {
    func testBlocks() {
        let blocks = MarkdownBlock.parse("""
        # Plan
        First line
        second line

        - Dig
          - [x] Water
        2. Plant
        > Quiet

        | Seed | Count |
        | --- | --- |
        | Basil | 3 |

        ```swift
        let a = "- not a list"
        ```
        ---
        """)
        XCTAssertEqual(blocks, [
            .heading(level: 1, text: "Plan"),
            .paragraph("First line\nsecond line"),
            .item(indent: 0, marker: "•", text: "Dig"),
            .item(indent: 1, marker: "☑", text: "Water"),
            .item(indent: 0, marker: "2.", text: "Plant"),
            .quote("Quiet"),
            .table([["Seed", "Count"], ["Basil", "3"]]),
            .code("let a = \"- not a list\""),
            .rule
        ])
    }

    func testUnfinishedCodeStaysCode() {
        // An answer that is still arriving has no closing fence yet.
        XCTAssertEqual(MarkdownBlock.parse("```\nlet a"), [.code("let a")])
    }

    func testWikiLinksOpenTheirFile() {
        XCTAssertEqual(MarkdownBlock.linkingWikiLinks("no links"), "no links")
        let linked = MarkdownBlock.linkingWikiLinks("See [[Garden/Été plan.md]] and [[Seeds|the seeds]].")
        XCTAssertTrue(linked.hasPrefix("See [Été plan](noura-wiki:Garden%2F"), linked)
        XCTAssertTrue(linked.contains("[the seeds](noura-wiki:Seeds)"), linked)
        let text = MarkdownBlock.inline("See [[Garden/Été plan.md]].")
        XCTAssertEqual(String(text.characters), "See Été plan.")
        XCTAssertNotNil(text.runs.first { $0.link != nil })
    }
}
