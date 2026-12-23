import Foundation
import Security

struct QuickCaptureAttachment: Sendable, Equatable {
    let filename: String
    let data: Data
    let isImage: Bool
}

struct QuickCaptureInput: Sendable, Equatable {
    var title: String?
    var text: String?
    var url: URL?
    var source: String
    var attachments: [QuickCaptureAttachment]
    var createdAt: Date

    init(
        title: String? = nil,
        text: String? = nil,
        url: URL? = nil,
        source: String = "share-extension",
        attachments: [QuickCaptureAttachment] = [],
        createdAt: Date = Date()
    ) {
        self.title = title
        self.text = text
        self.url = url
        self.source = source
        self.attachments = attachments
        self.createdAt = createdAt
    }
}

struct QuickCaptureResult: Sendable, Equatable {
    let noteURL: URL
    let attachmentURLs: [URL]
    let objectID: String
    let filename: String
    let markdown: String
}

enum QuickCaptureError: LocalizedError, Equatable {
    case appGroupUnavailable
    case emptyCapture

    var errorDescription: String? {
        switch self {
        case .appGroupUnavailable:
            return L10n.tr("Noura couldn't reach its shared folder.")
        case .emptyCapture:
            return L10n.tr("There is nothing to save.")
        }
    }
}

/// Writes canonical Noura Markdown objects directly to disk using atomic writes.
///
/// This type intentionally has zero SQLite or FFI dependencies so the Share
/// Extension remains self-contained and respects Noura's file-first invariant:
/// ordinary `.md` files are canonical state, and `local-core` indexes them on
/// reconciliation.
enum QuickCaptureWriter {
    static let maxFileNameChars = 200
    private static let crockfordAlphabet = Array("0123456789abcdefghjkmnpqrstvwxyz")
    private static let windowsReservedDevices: Set<String> = [
        "CON", "PRN", "AUX", "NUL",
        "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"
    ]
    private static let rejectedFileNameChars: Set<Character> = [
        "/", "\\", ":", "*", "?", "\"", "<", ">", "|"
    ]

    /// Generates a valid `note_<26-char lowercase Crockford Base32 ULID>` matching
    /// `workspace_format::valid_object_id`.
    static func generateNoteID(at date: Date = Date()) -> String {
        let millis = UInt64(max(0, date.timeIntervalSince1970 * 1000.0))
        var randomBytes = [UInt8](repeating: 0, count: 10)
        let status = SecRandomCopyBytes(kSecRandomDefault, randomBytes.count, &randomBytes)
        if status != errSecSuccess {
            for index in randomBytes.indices {
                randomBytes[index] = UInt8.random(in: 0...UInt8.max)
            }
        }

        var chars = [Character]()
        chars.reserveCapacity(26)

        // 48-bit timestamp -> 10 Crockford base32 characters (top 2 bits of 50 are 0).
        chars.append(crockfordAlphabet[Int((millis >> 45) & 0x07)])
        chars.append(crockfordAlphabet[Int((millis >> 40) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 35) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 30) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 25) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 20) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 15) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 10) & 0x1F)])
        chars.append(crockfordAlphabet[Int((millis >> 5) & 0x1F)])
        chars.append(crockfordAlphabet[Int(millis & 0x1F)])

        // 80-bit random -> two 40-bit (5-byte) chunks -> 8 chars each (16 total).
        appendBase32Chunk(Array(randomBytes[0..<5]), to: &chars)
        appendBase32Chunk(Array(randomBytes[5..<10]), to: &chars)

        return "note_" + String(chars)
    }

    private static func appendBase32Chunk(_ bytes: [UInt8], to chars: inout [Character]) {
        precondition(bytes.count == 5)
        let b0 = Int(bytes[0])
        let b1 = Int(bytes[1])
        let b2 = Int(bytes[2])
        let b3 = Int(bytes[3])
        let b4 = Int(bytes[4])

        chars.append(crockfordAlphabet[(b0 & 0xF8) >> 3])
        chars.append(crockfordAlphabet[((b0 & 0x07) << 2) | ((b1 & 0xC0) >> 6)])
        chars.append(crockfordAlphabet[(b1 & 0x3E) >> 1])
        chars.append(crockfordAlphabet[((b1 & 0x01) << 4) | ((b2 & 0xF0) >> 4)])
        chars.append(crockfordAlphabet[((b2 & 0x0F) << 1) | ((b3 & 0x80) >> 7)])
        chars.append(crockfordAlphabet[(b3 & 0x7C) >> 2])
        chars.append(crockfordAlphabet[((b3 & 0x03) << 3) | ((b4 & 0xE0) >> 5)])
        chars.append(crockfordAlphabet[b4 & 0x1F])
    }

    /// Mirrors `workspace_format::normalize_file_name`: strips path separators,
    /// control characters, Windows-rejected characters, leading dots/spaces,
    /// trailing dots/spaces, truncates to 200 characters, and guards Windows
    /// reserved device names.
    static func sanitizeFileName(_ raw: String, fallback: String = "Captured note") -> String {
        let filteredScalars = raw.unicodeScalars.filter { scalar in
            let isControl = CharacterSet.controlCharacters.contains(scalar) || scalar.value < 0x20 || scalar.value == 0x7F
            guard !isControl else { return false }
            let character = Character(scalar)
            return !rejectedFileNameChars.contains(character)
        }
        let kept = String(String.UnicodeScalarView(filteredScalars))
        let leadingTrimmed = trimLeadingDotsAndWhitespace(kept)
        let cut = String(leadingTrimmed.prefix(maxFileNameChars))
        let trimmed = trimTrailingDotsAndWhitespace(cut)

        guard !trimmed.isEmpty else {
            return fallback
        }

        let stem: String
        let rest: String
        if let dotIndex = trimmed.firstIndex(of: ".") {
            stem = String(trimmed[..<dotIndex])
            rest = String(trimmed[dotIndex...])
        } else {
            stem = trimmed
            rest = ""
        }
        let cleanStem = trimTrailingWhitespace(stem)
        if windowsReservedDevices.contains(cleanStem.uppercased()) {
            return "\(cleanStem)_\(rest)"
        }
        return trimmed
    }

    static func formatRFC3339UTC(_ date: Date) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.formatOptions = [.withInternetDateTime]
        return formatter.string(from: date)
    }

    /// Produces canonical managed Markdown matching `workspace-format` v1:
    /// `id`, `type`, custom properties sorted by key, `created`, `updated`,
    /// closing `---`, and the LF-normalized body (without adding a `# Title`
    /// heading).
    static func canonicalMarkdown(
        id: String,
        properties: [(String, String)],
        created: Date,
        updated: Date,
        body: String
    ) -> String {
        let reservedKeys: Set<String> = ["id", "type", "created", "updated"]
        var deduped = [String: String]()
        for (key, value) in properties where !key.isEmpty && !reservedKeys.contains(key) {
            deduped[key] = value
        }
        let sortedProperties = deduped.keys.sorted().map { ($0, deduped[$0] ?? "") }

        var lines = [
            "---",
            "id: \(yamlScalar(id))",
            "type: note"
        ]
        for (key, value) in sortedProperties {
            lines.append("\(yamlKey(key)): \(yamlScalar(value))")
        }
        lines.append("created: \(formatRFC3339UTC(created))")
        lines.append("updated: \(formatRFC3339UTC(updated))")
        lines.append("---")

        let normalizedBody = body.replacingOccurrences(of: "\r\n", with: "\n")
        return lines.joined(separator: "\n") + "\n" + normalizedBody
    }

    /// Writes attachments (if any) and the canonical Markdown capture note
    /// atomically into `inboxDirectory`.
    @discardableResult
    static func writeCapture(
        _ input: QuickCaptureInput,
        toInboxDirectory inboxDirectory: URL,
        coordinateWithFileCoordinator: Bool = true,
        fileManager: FileManager = .default
    ) throws -> QuickCaptureResult {
        let trimmedTitle = input.title?.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedText = input.text?.trimmingCharacters(in: .whitespacesAndNewlines)
        let hasText = !(trimmedText ?? "").isEmpty
        let hasURL = input.url != nil
        let hasAttachments = !input.attachments.isEmpty

        guard hasText || hasURL || hasAttachments || !(trimmedTitle ?? "").isEmpty else {
            throw QuickCaptureError.emptyCapture
        }

        try fileManager.createDirectory(at: inboxDirectory, withIntermediateDirectories: true)

        var attachmentURLs: [URL] = []
        var attachmentMarkdownLines: [String] = []
        if hasAttachments {
            let attachmentsDir = inboxDirectory.appendingPathComponent("Attachments", isDirectory: true)
            try fileManager.createDirectory(at: attachmentsDir, withIntermediateDirectories: true)

            for attachment in input.attachments {
                let sanitized = sanitizeFileName(attachment.filename, fallback: "attachment")
                let nsName = sanitized as NSString
                let ext = nsName.pathExtension
                let stem = ext.isEmpty ? sanitized : nsName.deletingPathExtension
                let cleanStem = sanitizeFileName(stem, fallback: "attachment")
                let destURL = uniqueFileURL(
                    in: attachmentsDir,
                    baseName: cleanStem,
                    pathExtension: ext,
                    fileManager: fileManager
                )
                try writeAtomically(
                    data: attachment.data,
                    to: destURL,
                    coordinateWithFileCoordinator: coordinateWithFileCoordinator
                )
                attachmentURLs.append(destURL)
                let relative = "Attachments/\(destURL.lastPathComponent)"
                let linkPrefix = attachment.isImage ? "!" : ""
                attachmentMarkdownLines.append("\(linkPrefix)[\(destURL.lastPathComponent)](\(relative))")
            }
        }

        let resolvedTitle = deriveTitle(
            explicitTitle: trimmedTitle,
            text: trimmedText,
            url: input.url,
            attachments: attachmentURLs,
            createdAt: input.createdAt
        )
        let baseFileName = sanitizeFileName(resolvedTitle, fallback: "Captured note")
        let noteURL = uniqueFileURL(
            in: inboxDirectory,
            baseName: baseFileName,
            pathExtension: "md",
            fileManager: fileManager
        )

        var bodySections: [String] = []
        if let url = input.url {
            if let explicitTitle = trimmedTitle, !explicitTitle.isEmpty {
                bodySections.append("[\(explicitTitle)](\(url.absoluteString))")
            } else {
                bodySections.append(url.absoluteString)
            }
        }
        if let trimmedText, !trimmedText.isEmpty {
            bodySections.append(trimmedText)
        }
        if !attachmentMarkdownLines.isEmpty {
            bodySections.append(attachmentMarkdownLines.joined(separator: "\n"))
        }

        var body = bodySections.joined(separator: "\n\n")
        if !body.isEmpty && !body.hasSuffix("\n") {
            body.append("\n")
        }

        let objectID = generateNoteID(at: input.createdAt)
        var properties: [(String, String)] = [("source", input.source)]
        if let url = input.url {
            properties.append(("url", url.absoluteString))
        }

        let markdown = canonicalMarkdown(
            id: objectID,
            properties: properties,
            created: input.createdAt,
            updated: input.createdAt,
            body: body
        )
        let data = Data(markdown.utf8)
        try writeAtomically(
            data: data,
            to: noteURL,
            coordinateWithFileCoordinator: coordinateWithFileCoordinator
        )

        return QuickCaptureResult(
            noteURL: noteURL,
            attachmentURLs: attachmentURLs,
            objectID: objectID,
            filename: noteURL.lastPathComponent,
            markdown: markdown
        )
    }

    static func uniqueFileURL(
        in directory: URL,
        baseName: String,
        pathExtension: String,
        fileManager: FileManager = .default
    ) -> URL {
        let existingNames: Set<String>
        if let items = try? fileManager.contentsOfDirectory(atPath: directory.path) {
            existingNames = Set(items.map { $0.lowercased() })
        } else {
            existingNames = []
        }

        func candidateName(suffix: Int?) -> String {
            let stem = suffix.map { "\(baseName) \($0)" } ?? baseName
            return pathExtension.isEmpty ? stem : "\(stem).\(pathExtension)"
        }

        var suffix: Int?
        var counter = 2
        while true {
            let name = candidateName(suffix: suffix)
            let candidateURL = directory.appendingPathComponent(name, isDirectory: false)
            if !existingNames.contains(name.lowercased()) && !fileManager.fileExists(atPath: candidateURL.path) {
                return candidateURL
            }
            suffix = counter
            counter += 1
        }
    }

    static func writeAtomically(
        data: Data,
        to url: URL,
        coordinateWithFileCoordinator: Bool
    ) throws {
        if !coordinateWithFileCoordinator {
            try data.write(to: url, options: [.atomic])
            return
        }

        var coordinationError: NSError?
        var writeError: Error?
        let coordinator = NSFileCoordinator(filePresenter: nil)
        coordinator.coordinate(writingItemAt: url, options: [.forReplacing], error: &coordinationError) { coordinatedURL in
            do {
                try data.write(to: coordinatedURL, options: [.atomic])
            } catch {
                writeError = error
            }
        }
        if let writeError {
            throw writeError
        }
        if let coordinationError {
            throw coordinationError
        }
    }

    private static func deriveTitle(
        explicitTitle: String?,
        text: String?,
        url: URL?,
        attachments: [URL],
        createdAt: Date
    ) -> String {
        if let explicitTitle, !explicitTitle.isEmpty {
            return explicitTitle
        }
        if let text, !text.isEmpty {
            let firstLine = text
                .split(whereSeparator: \.isNewline)
                .map { String($0).trimmingCharacters(in: .whitespaces) }
                .first { !$0.isEmpty }
            if let firstLine {
                let stripped = firstLine.trimmingCharacters(in: CharacterSet(charactersIn: "# "))
                if !stripped.isEmpty {
                    return String(stripped.prefix(80))
                }
            }
        }
        if let url {
            if let host = url.host, !host.isEmpty {
                return "Link from \(host)"
            }
            return "Captured link"
        }
        if let firstAttachment = attachments.first {
            let stem = (firstAttachment.lastPathComponent as NSString).deletingPathExtension
            if !stem.isEmpty {
                return stem
            }
        }
        return "Captured note \(formatRFC3339UTC(createdAt))"
    }

    private static func trimLeadingDotsAndWhitespace(_ value: String) -> String {
        var index = value.startIndex
        while index < value.endIndex {
            let ch = value[index]
            if ch == "." || ch.isWhitespace {
                index = value.index(after: index)
            } else {
                break
            }
        }
        return String(value[index...])
    }

    private static func trimTrailingDotsAndWhitespace(_ value: String) -> String {
        var end = value.endIndex
        while end > value.startIndex {
            let prev = value.index(before: end)
            let ch = value[prev]
            if ch == "." || ch.isWhitespace {
                end = prev
            } else {
                break
            }
        }
        return String(value[..<end])
    }

    private static func trimTrailingWhitespace(_ value: String) -> String {
        var end = value.endIndex
        while end > value.startIndex {
            let prev = value.index(before: end)
            if value[prev].isWhitespace {
                end = prev
            } else {
                break
            }
        }
        return String(value[..<end])
    }

    private static func yamlKey(_ key: String) -> String {
        let safe = key.unicodeScalars.allSatisfy { scalar in
            (scalar.value >= 0x61 && scalar.value <= 0x7A)
                || (scalar.value >= 0x41 && scalar.value <= 0x5A)
                || (scalar.value >= 0x30 && scalar.value <= 0x39)
                || scalar == "_" || scalar == "-"
        }
        return safe ? key : doubleQuotedYAML(key)
    }

    private static func yamlScalar(_ value: String) -> String {
        if isSafePlainYAMLScalar(value) {
            return value
        }
        return doubleQuotedYAML(value)
    }

    private static func isSafePlainYAMLScalar(_ value: String) -> Bool {
        guard !value.isEmpty else { return false }
        let lower = value.lowercased()
        if ["true", "false", "null", "~", "yes", "no", "on", "off"].contains(lower) {
            return false
        }
        if Double(value) != nil {
            return false
        }
        if value.first == " " || value.last == " " {
            return false
        }
        if let first = value.first, "-?:,[]{}#&*!|>'\"%@`".contains(first) {
            return false
        }
        for scalar in value.unicodeScalars {
            if scalar.value < 0x20 || scalar.value >= 0x7F {
                return false
            }
        }
        let disallowedSubstrings = [": ", " #", "\n", "\r", "\"", "'", "\\", "[", "]", "{", "}"]
        for bad in disallowedSubstrings where value.contains(bad) {
            return false
        }
        return true
    }

    private static func doubleQuotedYAML(_ value: String) -> String {
        var result = "\""
        for scalar in value.unicodeScalars {
            switch scalar.value {
            case 0x00: result.append("\\0")
            case 0x07: result.append("\\a")
            case 0x08: result.append("\\b")
            case 0x09: result.append("\\t")
            case 0x0A: result.append("\\n")
            case 0x0B: result.append("\\v")
            case 0x0C: result.append("\\f")
            case 0x0D: result.append("\\r")
            case 0x1B: result.append("\\e")
            case 0x22: result.append("\\\"")
            case 0x5C: result.append("\\\\")
            case 0x85: result.append("\\N")
            case 0x2028: result.append("\\L")
            case 0x2029: result.append("\\P")
            case 0xFEFF: result.append("\\uFEFF")
            case 0x20...0x7E:
                result.unicodeScalars.append(scalar)
            default:
                if scalar.value <= 0xFFFF {
                    result.append(String(format: "\\u%04X", scalar.value))
                } else {
                    result.append(String(format: "\\U%08X", scalar.value))
                }
            }
        }
        result.append("\"")
        return result
    }
}

/// Moves staged captures from the App Group shared inbox into the active
/// Noura workspace's `Inbox/` folder using durable atomic writes.
enum QuickCaptureInbox {
    /// Ingests staged attachments and canonical `.md` notes from
    /// `sharedInboxDirectory` into `<workspaceRoot>/Inbox/`.
    ///
    /// Staged files are deleted only after their workspace destination bytes
    /// are durably written to disk.
    @discardableResult
    static func ingest(
        from sharedInboxDirectory: URL,
        intoWorkspaceRoot workspaceRoot: URL,
        fileManager: FileManager = .default
    ) throws -> [String] {
        guard fileManager.fileExists(atPath: sharedInboxDirectory.path) else {
            return []
        }

        let stagedItems = try fileManager.contentsOfDirectory(
            at: sharedInboxDirectory,
            includingPropertiesForKeys: [.isRegularFileKey, .isDirectoryKey],
            options: [.skipsHiddenFiles]
        )
        let stagedMarkdown = stagedItems
            .filter { $0.pathExtension.lowercased() == "md" }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
        let stagedAttachmentsDir = sharedInboxDirectory.appendingPathComponent("Attachments", isDirectory: true)
        let hasStagedAttachments = fileManager.fileExists(atPath: stagedAttachmentsDir.path)

        guard !stagedMarkdown.isEmpty || hasStagedAttachments else {
            return []
        }

        let inboxFolderName = existingCaseInsensitiveFolderName(
            named: "Inbox",
            in: workspaceRoot,
            fileManager: fileManager
        ) ?? "Inbox"
        let workspaceInbox = workspaceRoot.appendingPathComponent(inboxFolderName, isDirectory: true)
        try fileManager.createDirectory(at: workspaceInbox, withIntermediateDirectories: true)

        var renamedAttachments: [String: String] = [:]
        if hasStagedAttachments {
            let attachmentsFolderName = existingCaseInsensitiveFolderName(
                named: "Attachments",
                in: workspaceInbox,
                fileManager: fileManager
            ) ?? "Attachments"
            let workspaceAttachments = workspaceInbox.appendingPathComponent(attachmentsFolderName, isDirectory: true)
            try fileManager.createDirectory(at: workspaceAttachments, withIntermediateDirectories: true)

            let attachmentFiles = try fileManager.contentsOfDirectory(
                at: stagedAttachmentsDir,
                includingPropertiesForKeys: [.isRegularFileKey],
                options: [.skipsHiddenFiles]
            ).sorted { $0.lastPathComponent < $1.lastPathComponent }

            for sourceURL in attachmentFiles {
                let values = try? sourceURL.resourceValues(forKeys: [.isRegularFileKey])
                guard values?.isRegularFile == true else { continue }
                let originalName = sourceURL.lastPathComponent
                let sanitized = QuickCaptureWriter.sanitizeFileName(originalName, fallback: "attachment")
                let nsName = sanitized as NSString
                let ext = nsName.pathExtension
                let stem = ext.isEmpty ? sanitized : nsName.deletingPathExtension
                let destURL = QuickCaptureWriter.uniqueFileURL(
                    in: workspaceAttachments,
                    baseName: QuickCaptureWriter.sanitizeFileName(stem, fallback: "attachment"),
                    pathExtension: ext,
                    fileManager: fileManager
                )
                let data = try Data(contentsOf: sourceURL)
                try QuickCaptureWriter.writeAtomically(
                    data: data,
                    to: destURL,
                    coordinateWithFileCoordinator: true
                )
                if destURL.lastPathComponent != originalName || attachmentsFolderName != "Attachments" {
                    renamedAttachments["Attachments/\(originalName)"] = "\(attachmentsFolderName)/\(destURL.lastPathComponent)"
                }
                try? fileManager.removeItem(at: sourceURL)
            }
            if let remaining = try? fileManager.contentsOfDirectory(atPath: stagedAttachmentsDir.path),
               remaining.isEmpty {
                try? fileManager.removeItem(at: stagedAttachmentsDir)
            }
        }

        var ingestedRelativePaths: [String] = []
        for sourceURL in stagedMarkdown {
            let values = try? sourceURL.resourceValues(forKeys: [.isRegularFileKey])
            guard values?.isRegularFile == true else { continue }

            let rawBytes = try Data(contentsOf: sourceURL)
            let finalBytes: Data
            if !renamedAttachments.isEmpty, var text = String(data: rawBytes, encoding: .utf8) {
                for (oldRef, newRef) in renamedAttachments {
                    text = text.replacingOccurrences(of: "(\(oldRef))", with: "(\(newRef))")
                }
                finalBytes = Data(text.utf8)
            } else {
                finalBytes = rawBytes
            }

            let baseStem = (sourceURL.lastPathComponent as NSString).deletingPathExtension
            let sanitizedStem = QuickCaptureWriter.sanitizeFileName(baseStem, fallback: "Captured note")
            let destURL = QuickCaptureWriter.uniqueFileURL(
                in: workspaceInbox,
                baseName: sanitizedStem,
                pathExtension: "md",
                fileManager: fileManager
            )
            try QuickCaptureWriter.writeAtomically(
                data: finalBytes,
                to: destURL,
                coordinateWithFileCoordinator: true
            )
            try? fileManager.removeItem(at: sourceURL)
            ingestedRelativePaths.append("\(inboxFolderName)/\(destURL.lastPathComponent)")
        }

        return ingestedRelativePaths
    }

    private static func existingCaseInsensitiveFolderName(
        named target: String,
        in parent: URL,
        fileManager: FileManager
    ) -> String? {
        guard let entries = try? fileManager.contentsOfDirectory(atPath: parent.path) else {
            return nil
        }
        return entries.first { entry in
            guard entry.caseInsensitiveCompare(target) == .orderedSame else { return false }
            var isDir: ObjCBool = false
            return fileManager.fileExists(atPath: parent.appendingPathComponent(entry).path, isDirectory: &isDir)
                && isDir.boolValue
        }
    }
}
