import DualDeskKit
import Foundation

/// Verbatim outputs of the Rust CLI (`dualdesk ...`), which dd_status_json
/// and dd_plan_json reproduce byte for byte (see the parity tests in
/// rust/crates/dualdesk-ffi/tests/abi.rs).
enum Fixtures {
    static let planSplit = #"{"applied":false,"external_owners":{"left":"linux","right":"mac"},"hardware_confirmed":false,"internal":"untouched","layouts":"owner only","live":"blocked","mode":"split","peripherals":"preserve","requirements":["per-panel DDC write/read/return and image","two-host layout detach/restore with internal unchanged","host session, exclusive writer and assisted recovery","device identity, paired channels and arrival verification"],"status":"planned"}"#

    static let planAllMac = #"{"applied":false,"external_owners":{"left":"mac","right":"mac"},"hardware_confirmed":false,"internal":"untouched","layouts":"owner only","live":"blocked","mode":"all-mac","peripherals":"mac","requirements":["per-panel DDC write/read/return and image","two-host layout detach/restore with internal unchanged","host session, exclusive writer and assisted recovery","device identity, paired channels and arrival verification"],"status":"planned"}"#

    static let planAllLinux = #"{"applied":false,"external_owners":{"left":"linux","right":"linux"},"hardware_confirmed":false,"internal":"untouched","layouts":"owner only","live":"blocked","mode":"all-linux","peripherals":"linux","requirements":["per-panel DDC write/read/return and image","two-host layout detach/restore with internal unchanged","host session, exclusive writer and assisted recovery","device identity, paired channels and arrival verification"],"status":"planned"}"#

    static let blockedUnknownProfile = #"{"hardware_confirmed":false,"reason":"unknown profile","status":"blocked"}"#

    static let busy = #"{"hardware_confirmed":false,"reason":"coordinator busy","status":"blocked"}"#

    static let statusEmpty = #"{"desk":null,"hardware_confirmed":false,"last":null,"mode":null,"revision":0,"source":"synthetic","status":"empty"}"#

    static let statusAllMac = #"{"desk":{"keyboard":"mac","left":"mac","mouse":"mac","right":"mac"},"hardware_confirmed":false,"last":{"attempted":["left.mac","left.input","left.linux","right.mac","right.input","right.linux","keyboard","mouse"],"restored":[],"status":"simulated-verified"},"mode":"all-mac","revision":1,"source":"synthetic","status":"simulated-verified"}"#

    static let statusSplit = #"{"desk":{"keyboard":"linux","left":"linux","mouse":"linux","right":"mac"},"hardware_confirmed":false,"last":{"attempted":["right.mac","right.input","right.linux"],"restored":[],"status":"simulated-verified"},"mode":"split","revision":1,"source":"synthetic","status":"simulated-verified"}"#

    static let statusRolledBack = #"{"desk":null,"hardware_confirmed":false,"last":{"attempted":["left.mac","left.input","left.linux","right.mac","right.input"],"restored":["right.input","right.mac","left.linux","left.input","left.mac"],"status":"rolled-back"},"mode":null,"revision":1,"source":"synthetic","status":"rolled-back"}"#

    static let statusRecovery = #"{"desk":null,"hardware_confirmed":false,"last":{"attempted":["left.mac"],"restored":[],"status":"recovery-required"},"mode":null,"revision":1,"source":"synthetic","status":"recovery-required"}"#

    static func plan(for mode: DeskMode) -> String {
        switch mode {
        case .allLinux: return planAllLinux
        case .allMac: return planAllMac
        case .split: return planSplit
        }
    }
}

/// Returns scripted status documents in order (the last one repeats).
final class ScriptedClient: CoreClient, @unchecked Sendable {
    private let lock = NSLock()
    private var statuses: [String?]
    private(set) var statusCalls = 0

    init(_ statuses: [String?]) {
        self.statuses = statuses
    }

    func statusJSON() -> String? {
        lock.lock()
        defer { lock.unlock() }
        statusCalls += 1
        if statuses.count > 1 {
            return statuses.removeFirst()
        }
        return statuses.first ?? nil
    }

    func planJSON(mode: DeskMode) -> String? {
        Fixtures.plan(for: mode)
    }
}

struct FakeProbe: PermissionProbing {
    var states: [Permission: PermissionState]

    func state(of permission: Permission) -> PermissionState {
        states[permission] ?? .unknown
    }
}

final class MemoryStore: KeyValueStore {
    var values: [String: Any] = [:]

    func object(forKey key: String) -> Any? {
        values[key]
    }

    func set(_ value: Any?, forKey key: String) {
        values[key] = value
    }
}
