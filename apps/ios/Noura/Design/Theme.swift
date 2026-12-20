import SwiftUI
import UIKit

extension UIColor {
    convenience init(hex: UInt32, alpha: CGFloat = 1) {
        self.init(
            red: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: alpha
        )
    }
}

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(uiColor: UIColor(hex: hex, alpha: CGFloat(opacity)))
    }

    /// A color that resolves differently in light and dark appearance.
    init(light: UInt32, dark: UInt32, lightAlpha: CGFloat = 1, darkAlpha: CGFloat = 1) {
        self.init(uiColor: UIColor { traits in
            traits.userInterfaceStyle == .dark
                ? UIColor(hex: dark, alpha: darkAlpha)
                : UIColor(hex: light, alpha: lightAlpha)
        })
    }
}

/// Design tokens for the native shell. System semantic colors carry most of the
/// interface; these tokens add Noura's brand and plugin accents in both
/// appearances.
enum Theme {
    static let brand = Color(light: 0x6663D8, dark: 0x9B98FF)

    /// Background for code-like snippets, inline chips, and quiet tiles.
    static let subtleFill = Color(light: 0xF1EFFF, dark: 0x1E1E2A, lightAlpha: 0.9, darkAlpha: 0.9)

    /// Hairline used for card outlines where a system separator is too faint.
    static let cardStroke = Color(light: 0x262228, dark: 0xFFFFFF, lightAlpha: 0.06, darkAlpha: 0.08)

    static let cardBackground = Color(uiColor: .secondarySystemGroupedBackground)
    static let groupedBackground = Color(uiColor: .systemGroupedBackground)

    static func tint(named name: String) -> Color {
        switch name {
        case "indigo": return Color(light: 0x5B58D6, dark: 0xA3A0FF)
        case "orange": return Color(light: 0xC6612A, dark: 0xFFA36E)
        case "green": return Color(light: 0x2C8B5E, dark: 0x63D49D)
        case "teal": return Color(light: 0x1E8585, dark: 0x5FD0CF)
        case "lavender": return Color(light: 0x7A6BE0, dark: 0xB8ADFF)
        case "amber": return Color(light: 0xAE771F, dark: 0xF0BE5A)
        default: return brand
        }
    }

    static func tint(for route: PluginRoute) -> Color {
        tint(named: route.tint)
    }
}

/// Shared icon tile for plugin rows, modelled on iOS Settings icons.
struct PluginIconTile: View {
    let symbol: String
    let tint: Color
    var size: CGFloat = 30
    var assetName: String? = nil

    var body: some View {
        RoundedRectangle(cornerRadius: size * 0.27, style: .continuous)
            .fill(tint.opacity(0.16))
            .frame(width: size, height: size)
            .overlay {
                if let assetName {
                    Image(assetName)
                        .renderingMode(.template)
                        .resizable()
                        .scaledToFit()
                        .frame(width: size * 0.62, height: size * 0.62)
                        .foregroundStyle(tint)
                } else {
                    Image(systemName: symbol)
                        .font(.system(size: size * 0.5, weight: .semibold))
                        .foregroundStyle(tint)
                }
            }
            .accessibilityHidden(true)
    }
}

/// A compact status chip for project state or a quiet inline label.
struct StatusChip: View {
    let title: String
    var tint: Color = .secondary
    var filled: Bool = false

    var body: some View {
        Text(title)
            .font(.caption.weight(.semibold))
            .foregroundStyle(filled ? Color.white : tint)
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(
                Capsule(style: .continuous)
                    .fill(filled ? tint : tint.opacity(0.13))
            )
    }
}
