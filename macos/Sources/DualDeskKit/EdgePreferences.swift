import Foundation

/// Screen edge that should trigger a handoff (`Side` in dualdesk-core).
public enum ScreenEdge: String, CaseIterable, Identifiable, Sendable {
    case left, right, top, bottom

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .left: return "Esquerda"
        case .right: return "Direita"
        case .top: return "Topo"
        case .bottom: return "Base"
        }
    }
}

/// Minimal key-value storage, so tests do not touch `UserDefaults.standard`.
public protocol KeyValueStore {
    func object(forKey key: String) -> Any?
    func set(_ value: Any?, forKey key: String)
}

extension UserDefaults: KeyValueStore {}

/// Edge trigger preferences, stored only on this Mac. The edge detector runs
/// on the Linux side (Hyprland) and reads its own strict config; these
/// values use the same bounds so they can be copied there unchanged.
public struct EdgePreferences: Equatable, Sendable {
    /// Same range and default as `dwell_ms` in dualdesk-core (edge.rs).
    public static let delayRange: ClosedRange<Int> = 150...2000
    public static let defaultDelayMs = 350
    public static let defaultSide: ScreenEdge = .right

    static let sideKey = "edge.side"
    static let delayKey = "edge.delayMs"

    public var side: ScreenEdge
    public var delayMs: Int {
        didSet { delayMs = Self.clamp(delayMs) }
    }

    public init(side: ScreenEdge = EdgePreferences.defaultSide, delayMs: Int = EdgePreferences.defaultDelayMs) {
        self.side = side
        self.delayMs = Self.clamp(delayMs)
    }

    public static func clamp(_ ms: Int) -> Int {
        min(max(ms, delayRange.lowerBound), delayRange.upperBound)
    }

    /// Unknown or missing values fall back to the defaults.
    public static func load(from store: KeyValueStore) -> EdgePreferences {
        let side = (store.object(forKey: sideKey) as? String).flatMap(ScreenEdge.init(rawValue:))
        let delay = store.object(forKey: delayKey) as? Int
        return EdgePreferences(side: side ?? defaultSide, delayMs: delay ?? defaultDelayMs)
    }

    public func save(to store: KeyValueStore) {
        store.set(side.rawValue, forKey: Self.sideKey)
        store.set(delayMs, forKey: Self.delayKey)
    }
}
