import Foundation

/// Display language choice matching `app_core::LanguageChoice`.
enum AppLanguage: String, CaseIterable, Identifiable, Sendable {
    case system
    case en
    case fr
    case es

    var id: String { rawValue }

    /// Resolves `.system` against preferred system languages, falling back to English.
    var resolvedCode: String {
        switch self {
        case .en: return "en"
        case .fr: return "fr"
        case .es: return "es"
        case .system:
            return Self.resolveSystemCode(from: Locale.preferredLanguages)
        }
    }

    static func resolveSystemCode(from preferred: [String]) -> String {
        for tag in preferred {
            let lower = tag.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if lower == "fr" || lower.hasPrefix("fr-") || lower.hasPrefix("fr_") {
                return "fr"
            }
            if lower == "es" || lower.hasPrefix("es-") || lower.hasPrefix("es_") {
                return "es"
            }
            if lower == "en" || lower.hasPrefix("en-") || lower.hasPrefix("en_") {
                return "en"
            }
        }
        return "en"
    }

    var locale: Locale {
        switch self {
        case .system:
            return Locale(identifier: resolvedCode)
        case .en:
            return Locale(identifier: "en")
        case .fr:
            return Locale(identifier: "fr")
        case .es:
            return Locale(identifier: "es")
        }
    }

    var bundle: Bundle {
        let code = resolvedCode
        if let path = Bundle.main.path(forResource: code, ofType: "lproj"),
           let localized = Bundle(path: path) {
            return localized
        }
        if let path = Bundle.main.path(forResource: "en", ofType: "lproj"),
           let english = Bundle(path: path) {
            return english
        }
        return .main
    }

    /// Native language name, or localized "System default" label.
    var title: String {
        switch self {
        case .system:
            return L10n.tr("System default")
        case .en:
            return "English"
        case .fr:
            return "Français"
        case .es:
            return "Español"
        }
    }
}

/// Thread-safe runtime lookup against the active `.lproj` bundle compiled from
/// `Localizable.xcstrings`, allowing instant in-app language switching.
enum L10n {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var _current: AppLanguage = .system

    static var current: AppLanguage {
        lock.lock()
        defer { lock.unlock() }
        return _current
    }

    static var locale: Locale {
        current.locale
    }

    static func setCurrent(_ language: AppLanguage) {
        lock.lock()
        _current = language
        lock.unlock()
    }

    static func tr(_ key: String, lang: AppLanguage? = nil) -> String {
        let active = lang ?? current
        return active.bundle.localizedString(forKey: key, value: key, table: nil)
    }

    /// A count with its noun, from the key for one or the key for any other.
    static func count(_ count: Int, one: String, other: String) -> String {
        // French also counts zero as one.
        let isOne = count == 1 || (count == 0 && locale.identifier.hasPrefix("fr"))
        return format(isOne ? one : other, count)
    }

    static func format(_ key: String, _ args: CVarArg..., lang: AppLanguage? = nil) -> String {
        let active = lang ?? current
        let template = tr(key, lang: active)
        return String(format: template, locale: active.locale, arguments: args)
    }
}
