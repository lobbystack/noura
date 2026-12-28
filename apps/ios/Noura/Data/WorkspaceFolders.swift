import SwiftUI
import UniformTypeIdentifiers

/// The workspace folders outside Noura's own, which the person chose. iOS
/// lets the app back into one through its bookmark, which also follows the
/// folder when someone moves or renames it.
struct WorkspaceFolders {
    private struct Saved: Codable {
        var path: String
        var bookmark: Data
    }

    /// A folder that isn't where it was.
    struct Move: Equatable {
        let from: String
        let to: String
    }

    let documents: URL
    private let list: URL

    init(documents: URL, appData: URL) {
        self.documents = documents
        self.list = appData.appendingPathComponent("workspace-folders.json")
    }

    /// Opens every chosen folder to the app for as long as it runs, and tells
    /// which ones moved. A folder that is gone keeps its bookmark, since it
    /// may come back.
    func open() -> [Move] {
        var moves: [Move] = []
        let saved = read()
        let current = saved.map { folder -> Saved in
            var isStale = false
            guard let url = try? URL(resolvingBookmarkData: folder.bookmark, bookmarkDataIsStale: &isStale),
                  url.startAccessingSecurityScopedResource() || Self.isReadable(url) else { return folder }
            let isMoved = !Self.isSame(url.path, folder.path)
            // Moved into iCloud Drive or another service, it's out of reach.
            if isMoved, !isOnThisDevice(url) { return folder }
            if isMoved { moves.append(Move(from: folder.path, to: url.path)) }
            guard isMoved || isStale else { return folder }
            return Saved(path: url.path, bookmark: (try? url.bookmarkData()) ?? folder.bookmark)
        }
        if zip(saved, current).contains(where: { $0.path != $1.path || $0.bookmark != $1.bookmark }) {
            try? write(current)
        }
        return moves
    }

    /// Keeps the app's access to `folder`, which the person just chose.
    func keep(_ folder: URL) throws {
        guard !isOurs(folder) else { return }
        guard folder.startAccessingSecurityScopedResource() || Self.isReadable(folder) else {
            throw NouraStoreError.kernel(L10n.format("Noura couldn't open “%@”.", folder.lastPathComponent))
        }
        let saved = Saved(path: folder.path, bookmark: try folder.bookmarkData())
        try write(read().filter { !Self.isSame($0.path, folder.path) } + [saved])
    }

    /// Lets go of a folder that didn't open.
    func forget(_ folder: URL) {
        try? write(read().filter { !Self.isSame($0.path, folder.path) })
        folder.stopAccessingSecurityScopedResource()
    }

    /// Whether `path` is a folder the person chose outside Noura's own.
    func isChosen(_ path: String) -> Bool {
        read().contains { Self.isSame($0.path, path) }
    }

    /// Whether `folder` is on this device. iCloud Drive and the other
    /// services keep files that aren't downloaded, and change them without
    /// asking Noura. Some keep them where On My iPhone keeps its own, with
    /// nothing on the folder that says so. So Noura takes a folder only when
    /// iOS names On My iPhone as the service it belongs to.
    func isOnThisDevice(_ folder: URL) -> Bool {
        if isOurs(folder) { return !Self.hasCloudFiles(folder) }
        guard !FileManager.default.isUbiquitousItem(at: folder), Self.isLocalPlace(folder),
              let bookmark = try? folder.bookmarkData(),
              Self.service(in: bookmark) == "com.apple.FileProvider.LocalStorage" else { return false }
        return !Self.hasCloudFiles(folder)
    }

    /// The Documents folder of an app, or a file service's storage.
    private static func isLocalPlace(_ folder: URL) -> Bool {
        let parts = folder.resolvingSymlinksInPath().pathComponents
        guard let containers = parts.lastIndex(of: "Containers"), parts.count > containers + 4 else { return false }
        switch (parts[containers + 1], parts[containers + 2]) {
        case ("Data", "Application"): return parts[containers + 4] == "Documents"
        case ("Shared", "AppGroup"): return parts[containers + 4] == "File Provider Storage"
        default: return false
        }
    }

    /// The file service iOS wrote into a bookmark, as in
    /// `fp:/<signature>/com.apple.FileProvider.LocalStorage//fid=48`. Apple
    /// doesn't document it, so a bookmark without it names none.
    static func service(in bookmark: Data) -> String? {
        guard let start = bookmark.range(of: Data("fp:/".utf8), options: .backwards)?.upperBound,
              let signature = bookmark[start...].firstIndex(of: UInt8(ascii: "/")) else { return nil }
        let rest = bookmark[bookmark.index(after: signature)...]
        guard let end = rest.firstIndex(of: UInt8(ascii: "/")) else { return nil }
        return String(data: rest[..<end], encoding: .utf8)
    }

    /// Whether a file somewhere in `folder` isn't downloaded: the system
    /// marks it, or a placeholder stands in for it.
    static func hasCloudFiles(_ folder: URL) -> Bool {
        let dataless: UInt32 = 0x4000_0000
        guard let paths = FileManager.default.enumerator(atPath: folder.path) else { return false }
        for case let path as String in paths {
            let name = (path as NSString).lastPathComponent
            if name.hasPrefix("."), name.hasSuffix(".icloud") { return true }
            var info = stat()
            if lstat(folder.appendingPathComponent(path).path, &info) == 0, info.st_flags & dataless != 0 { return true }
        }
        return false
    }

    private func isOurs(_ folder: URL) -> Bool {
        let (own, path) = (Self.plain(documents.path), Self.plain(folder.path))
        return path == own || path.hasPrefix(own + "/")
    }

    private static func isReadable(_ folder: URL) -> Bool {
        (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) != nil
    }

    private static func isSame(_ left: String, _ right: String) -> Bool { plain(left) == plain(right) }

    /// iOS writes `/private/var` as `/var` too.
    private static func plain(_ path: String) -> String {
        let path = URL(fileURLWithPath: path).standardizedFileURL.path
        return path.hasPrefix("/private/") ? String(path.dropFirst("/private".count)) : path
    }

    private func read() -> [Saved] {
        guard let data = try? Data(contentsOf: list) else { return [] }
        return (try? JSONDecoder().decode([Saved].self, from: data)) ?? []
    }

    private func write(_ folders: [Saved]) throws {
        try JSONEncoder().encode(folders).write(to: list, options: .atomic)
    }
}

extension View {
    /// Apple's folder window, where the person chooses a workspace's folder or
    /// makes one. It opens on Noura's own folder.
    func workspaceFolderPicker(isPresented: Binding<Bool>, onChosen: @escaping (URL) -> Void) -> some View {
        fileImporter(isPresented: isPresented, allowedContentTypes: [.folder]) { result in
            if case .success(let folder) = result { onChosen(folder) }
        }
        .fileDialogDefaultDirectory(FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first)
    }
}
