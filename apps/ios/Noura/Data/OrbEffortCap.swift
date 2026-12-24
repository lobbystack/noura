import Foundation

/// TEMPORARY, for TestFlight build 1 only. Remove it for build 2: delete this
/// file, its call in `FFINouraStore` and `OrbEffortCapTests`.
///
/// Computers on 0.7.x refuse an Orb set to Extra high or Max, so an Orb's
/// panel stops at High. An Orb that already has a higher level keeps it, and
/// the picker goes on showing it. Chat offers every level, since its choice
/// stays on this device.
enum OrbEffortCap {
    static let node = "orb-effort"
    static let held: Set<String> = ["xhigh", "max"]

    static func offered(_ choices: [PluginChoiceView], node: String, chosen: String?) -> [PluginChoiceView] {
        guard node == Self.node else { return choices }
        return choices.filter { !held.contains($0.id) || $0.id == chosen }
    }
}
