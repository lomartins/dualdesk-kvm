import CDualDesk
import DualDeskKit
import Foundation

/// `CoreClient` over the C ABI of dualdesk-ffi: one in-process call per
/// read, no subprocess. The Rust-owned string is copied into a Swift
/// `String` and freed right away with `dd_free_string`.
struct RustCoreClient: CoreClient {
    /// nil: the core's default state directory, the same one the CLI uses
    /// (`$XDG_STATE_HOME` or `~/.local/state`, then `dualdesk-kvm`).
    /// `DUALDESK_STATE_DIR` (absolute path) overrides it for testing.
    let stateDirectory: String?

    init(stateDirectory: String? = ProcessInfo.processInfo.environment["DUALDESK_STATE_DIR"]) {
        self.stateDirectory = stateDirectory
    }

    func statusJSON() -> String? {
        guard let dir = stateDirectory else {
            return Self.take(dd_status_json(nil))
        }
        return Self.take(dir.withCString { dd_status_json($0) })
    }

    func planJSON(mode: DeskMode) -> String? {
        Self.take(mode.rawValue.withCString { dd_plan_json($0) })
    }

    private static func take(_ raw: UnsafeMutablePointer<CChar>?) -> String? {
        guard let raw else { return nil }
        defer { dd_free_string(raw) }
        return String(cString: raw)
    }
}
