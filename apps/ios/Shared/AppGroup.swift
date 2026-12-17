import Foundation

/// Shared App Group container identifiers and paths shared between the main
/// Noura app, `NouraShareExtension`, and `NouraWidgets`.
enum NouraAppGroup {
    static let identifier = "group.org.noura.shared"

    static func sharedContainerURL(fileManager: FileManager = .default) -> URL? {
        fileManager.containerURL(forSecurityApplicationGroupIdentifier: identifier)
    }

    /// Directory where the Share Extension stages canonical Markdown captures
    /// and attachments before the main app ingests them into the workspace.
    static func sharedInboxDirectoryURL(fileManager: FileManager = .default) -> URL? {
        sharedContainerURL(fileManager: fileManager)?
            .appendingPathComponent("Inbox", isDirectory: true)
    }

    /// Lightweight read-only cache written by the main app for WidgetKit.
    static func widgetSnapshotURL(fileManager: FileManager = .default) -> URL? {
        sharedContainerURL(fileManager: fileManager)?
            .appendingPathComponent("WidgetSnapshot.json", isDirectory: false)
    }
}
