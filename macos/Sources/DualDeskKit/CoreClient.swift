import Foundation

/// Access to the Rust core. The app implements it over the C ABI of
/// dualdesk-ffi (no process spawning); tests use a fake. Calls are cheap,
/// synchronous and must be safe from any thread.
public protocol CoreClient: Sendable {
    /// `dd_status_json`: ledger status JSON, nil if the core returned nothing.
    func statusJSON() -> String?
    /// `dd_plan_json`: plan JSON for `mode`, nil if the core returned nothing.
    func planJSON(mode: DeskMode) -> String?
}
