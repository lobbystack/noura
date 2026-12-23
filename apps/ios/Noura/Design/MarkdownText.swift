import SwiftUI

/// Draws Markdown as blocks: paragraphs, headings, lists, quotes, code and
/// tables. `[[Links]]` open the file they name.
struct MarkdownText: View {
    let markdown: String

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(MarkdownBlock.parse(markdown).enumerated()), id: \.offset) { _, block in
                view(for: block)
            }
        }
        .textSelection(.enabled)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private func view(for block: MarkdownBlock) -> some View {
        switch block {
        case .paragraph(let text):
            Text(MarkdownBlock.inline(text))
        case .heading(let level, let text):
            Text(MarkdownBlock.inline(text))
                .font(level == 1 ? .title3.bold() : .headline)
                .accessibilityAddTraits(.isHeader)
        case .item(let indent, let marker, let text):
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(marker).foregroundStyle(.secondary).monospacedDigit()
                Text(MarkdownBlock.inline(text))
            }
            .padding(.leading, CGFloat(indent) * 16)
        case .quote(let text):
            Text(MarkdownBlock.inline(text))
                .foregroundStyle(.secondary)
                .padding(.leading, 12)
                .overlay(alignment: .leading) {
                    Rectangle().fill(Theme.cardStroke).frame(width: 3)
                }
        case .code(let code):
            ScrollView(.horizontal, showsIndicators: false) {
                Text(code)
                    .font(.footnote.monospaced())
                    .padding(12)
            }
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Theme.subtleFill))
        case .table(let rows):
            ScrollView(.horizontal, showsIndicators: false) {
                Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 8) {
                    ForEach(Array(rows.enumerated()), id: \.offset) { index, cells in
                        GridRow {
                            ForEach(Array(cells.enumerated()), id: \.offset) { _, cell in
                                Text(MarkdownBlock.inline(cell))
                                    .font(index == 0 ? .subheadline.weight(.semibold) : .subheadline)
                            }
                        }
                        if index == 0 { Divider() }
                    }
                }
            }
        case .rule:
            Divider()
        }
    }
}

enum MarkdownBlock: Equatable {
    case paragraph(String)
    case heading(level: Int, text: String)
    case item(indent: Int, marker: String, text: String)
    case quote(String)
    case code(String)
    case table([[String]])
    case rule

    /// The scheme of a `[[link]]` once it's drawn.
    static let wikiScheme = "noura-wiki"

    static func parse(_ markdown: String) -> [MarkdownBlock] {
        var blocks: [MarkdownBlock] = []
        var paragraph: [String] = []
        let lines = markdown.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")
        var index = 0

        func endParagraph() {
            guard !paragraph.isEmpty else { return }
            blocks.append(.paragraph(paragraph.joined(separator: "\n")))
            paragraph = []
        }

        while index < lines.count {
            let line = lines[index]
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            index += 1
            if trimmed.hasPrefix("```") || trimmed.hasPrefix("~~~") {
                endParagraph()
                let fence = String(trimmed.prefix { $0 == trimmed.first })
                var code: [String] = []
                while index < lines.count {
                    let next = lines[index]
                    index += 1
                    if next.trimmingCharacters(in: .whitespaces).hasPrefix(fence) { break }
                    code.append(next)
                }
                blocks.append(.code(code.joined(separator: "\n")))
            } else if trimmed.isEmpty {
                endParagraph()
            } else if let heading = heading(trimmed) {
                endParagraph()
                blocks.append(heading)
            } else if trimmed.count >= 3, let mark = trimmed.first, "-*_".contains(mark),
                      trimmed.allSatisfy({ $0 == mark }) {
                endParagraph()
                blocks.append(.rule)
            } else if let item = item(line) {
                endParagraph()
                blocks.append(item)
            } else if trimmed.hasPrefix(">") {
                endParagraph()
                let text = trimmed.dropFirst().trimmingCharacters(in: .whitespaces)
                if case .quote(let before)? = blocks.last {
                    blocks[blocks.count - 1] = .quote(before + "\n" + text)
                } else {
                    blocks.append(.quote(text))
                }
            } else if trimmed.contains("|"), index < lines.count, isTableRule(lines[index]) {
                endParagraph()
                var rows = [cells(trimmed)]
                index += 1
                while index < lines.count, lines[index].contains("|") {
                    rows.append(cells(lines[index]))
                    index += 1
                }
                blocks.append(.table(rows))
            } else {
                paragraph.append(trimmed)
            }
        }
        endParagraph()
        return blocks
    }

    /// Bold, italic, code and links in one run of text.
    static func inline(_ text: String) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(
            interpretedSyntax: .inlineOnlyPreservingWhitespace,
            failurePolicy: .returnPartiallyParsedIfPossible
        )
        let linked = linkingWikiLinks(text)
        return (try? AttributedString(markdown: linked, options: options)) ?? AttributedString(text)
    }

    /// `[[Path/Note|Name]]` and `![[File.png]]` as Markdown links.
    static func linkingWikiLinks(_ text: String) -> String {
        guard text.contains("[["),
              let pattern = try? NSRegularExpression(pattern: #"!?\[\[([^\]\n|]+)(?:\|([^\]\n]*))?\]\]"#) else {
            return text
        }
        let source = text as NSString
        var result = ""
        var end = 0
        for match in pattern.matches(in: text, range: NSRange(location: 0, length: source.length)) {
            result += source.substring(with: NSRange(location: end, length: match.range.location - end))
            let target = source.substring(with: match.range(at: 1))
            var name = (target as NSString).lastPathComponent
            if name.hasSuffix(".md") { name = String(name.dropLast(3)) }
            if match.range(at: 2).location != NSNotFound, match.range(at: 2).length > 0 {
                name = source.substring(with: match.range(at: 2))
            }
            let path = target.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
            result += "[\(name)](\(wikiScheme):\(path))"
            end = match.range.location + match.range.length
        }
        return result + source.substring(from: end)
    }

    private static func heading(_ line: String) -> MarkdownBlock? {
        let level = line.prefix { $0 == "#" }.count
        guard (1...6).contains(level), line.dropFirst(level).first == " " else { return nil }
        return .heading(level: level, text: line.dropFirst(level).trimmingCharacters(in: .whitespaces))
    }

    private static func item(_ line: String) -> MarkdownBlock? {
        let spaces = line.prefix { $0 == " " || $0 == "\t" }.reduce(0) { $0 + ($1 == "\t" ? 4 : 1) }
        let text = line.trimmingCharacters(in: .whitespaces)
        for mark in ["- ", "* ", "+ "] where text.hasPrefix(mark) {
            let rest = String(text.dropFirst(2))
            if rest.hasPrefix("[ ] ") { return .item(indent: spaces / 2, marker: "☐", text: String(rest.dropFirst(4))) }
            if rest.lowercased().hasPrefix("[x] ") {
                return .item(indent: spaces / 2, marker: "☑", text: String(rest.dropFirst(4)))
            }
            return .item(indent: spaces / 2, marker: "•", text: rest)
        }
        let digits = text.prefix { $0.isNumber }
        guard (1...9).contains(digits.count) else { return nil }
        let rest = text.dropFirst(digits.count)
        guard rest.hasPrefix(". ") || rest.hasPrefix(") ") else { return nil }
        return .item(indent: spaces / 2, marker: "\(digits).", text: String(rest.dropFirst(2)))
    }

    private static func isTableRule(_ line: String) -> Bool {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        return trimmed.contains("-") && trimmed.contains("|") && trimmed.allSatisfy { "|-: ".contains($0) }
    }

    private static func cells(_ line: String) -> [String] {
        var text = line.trimmingCharacters(in: .whitespaces)
        if text.hasPrefix("|") { text.removeFirst() }
        if text.hasSuffix("|") { text.removeLast() }
        return text.components(separatedBy: "|").map { $0.trimmingCharacters(in: .whitespaces) }
    }
}

extension View {
    /// Opens the `[[links]]` drawn below in Noura, and every other link in the
    /// system browser.
    func opensWikiLinks(in app: AppModel) -> some View {
        environment(\.openURL, OpenURLAction { url in
            guard url.scheme == MarkdownBlock.wikiScheme else { return .systemAction }
            let target = String(url.absoluteString.dropFirst(MarkdownBlock.wikiScheme.count + 1))
            app.openWikiLink(target.removingPercentEncoding ?? target)
            return .handled
        })
    }
}
