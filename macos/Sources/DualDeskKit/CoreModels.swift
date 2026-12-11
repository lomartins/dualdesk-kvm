import Foundation

/// The JSON documents produced by the Rust core (dualdesk-ffi), same shapes
/// as `dualdesk status` and `dualdesk plan <mode>`. Every refusal is
/// `{"status":"blocked","hardware_confirmed":false,"reason":...}`.

/// Desk owners when the ledger holds a verified simulation.
public struct DeskSnapshot: Decodable, Equatable, Sendable {
    public let left: String?
    public let right: String?
    public let keyboard: String?
    public let mouse: String?

    public init(left: String?, right: String?, keyboard: String?, mouse: String?) {
        self.left = left
        self.right = right
        self.keyboard = keyboard
        self.mouse = mouse
    }
}

/// Ledger status (`dd_status_json`).
public struct CoreStatus: Decodable, Equatable, Sendable {
    /// empty, simulated-verified, recovery-required, rolled-back or blocked.
    public let status: String
    public let mode: String?
    public let revision: Int?
    public let hardwareConfirmed: Bool?
    public let source: String?
    public let desk: DeskSnapshot?
    public let reason: String?

    public init(
        status: String,
        mode: String? = nil,
        revision: Int? = nil,
        hardwareConfirmed: Bool? = false,
        source: String? = nil,
        desk: DeskSnapshot? = nil,
        reason: String? = nil
    ) {
        self.status = status
        self.mode = mode
        self.revision = revision
        self.hardwareConfirmed = hardwareConfirmed
        self.source = source
        self.desk = desk
        self.reason = reason
    }

    /// Local stand-in when the core could not be read at all.
    public static func unavailable(_ reason: String) -> CoreStatus {
        CoreStatus(status: "blocked", hardwareConfirmed: false, reason: reason)
    }

    public var isBlocked: Bool { status == "blocked" }

    /// The mode only counts when the simulation was verified.
    public var verifiedMode: DeskMode? {
        guard status == "simulated-verified", let mode else { return nil }
        return DeskMode(rawValue: mode)
    }
}

/// Plan for one mode (`dd_plan_json`). `live` is always "blocked" today.
public struct CorePlan: Decodable, Equatable, Sendable {
    public let status: String
    public let mode: String?
    public let hardwareConfirmed: Bool?
    public let live: String?
    public let applied: Bool?
    public let externalOwners: [String: String]?
    public let peripherals: String?
    public let requirements: [String]?
    public let reason: String?

    public init(
        status: String,
        mode: String? = nil,
        hardwareConfirmed: Bool? = false,
        live: String? = nil,
        applied: Bool? = nil,
        externalOwners: [String: String]? = nil,
        peripherals: String? = nil,
        requirements: [String]? = nil,
        reason: String? = nil
    ) {
        self.status = status
        self.mode = mode
        self.hardwareConfirmed = hardwareConfirmed
        self.live = live
        self.applied = applied
        self.externalOwners = externalOwners
        self.peripherals = peripherals
        self.requirements = requirements
        self.reason = reason
    }

    public static func unavailable(_ reason: String) -> CorePlan {
        CorePlan(status: "blocked", hardwareConfirmed: false, reason: reason)
    }

    /// True unless the core ever claims a live, applied or confirmed change.
    /// The UI treats anything else as a contract violation.
    public var isSimulationOnly: Bool {
        live != "live" && applied != true && hardwareConfirmed != true
    }
}

/// Decoding that never throws: a missing or malformed document becomes the
/// blocked shape, so the UI has a single path for "core unavailable".
public enum CoreJSON {
    static func decoder() -> JSONDecoder {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }

    public static func status(from json: String?) -> CoreStatus {
        guard let json else { return .unavailable("núcleo Rust não respondeu") }
        guard let value = try? decoder().decode(CoreStatus.self, from: Data(json.utf8)) else {
            return .unavailable("resposta inválida do núcleo")
        }
        return value
    }

    public static func plan(from json: String?) -> CorePlan {
        guard let json else { return .unavailable("núcleo Rust não respondeu") }
        guard let value = try? decoder().decode(CorePlan.self, from: Data(json.utf8)) else {
            return .unavailable("resposta inválida do núcleo")
        }
        return value
    }
}
