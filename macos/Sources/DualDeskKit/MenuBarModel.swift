import Foundation

/// State behind the menu bar extra. Polls the ledger status through the
/// `CoreClient` (an in-process FFI call, no process spawn) every
/// `pollInterval` seconds, plus the permission states, which are cheap reads.
@MainActor
public final class MenuBarModel: ObservableObject {
    @Published public private(set) var status: CoreStatus
    @Published public private(set) var indicator: DeskIndicator
    @Published public private(set) var plans: [DeskMode: CorePlan]
    @Published public private(set) var permissions: [PermissionRow]
    @Published public private(set) var lastRefresh: Date? = nil
    @Published public var edge: EdgePreferences {
        didSet {
            if edge != oldValue { edge.save(to: store) }
        }
    }

    public let pollInterval: TimeInterval
    private let client: CoreClient
    private let probe: PermissionProbing
    private let store: KeyValueStore
    private var pollTask: Task<Void, Never>?

    public init(
        client: CoreClient,
        probe: PermissionProbing,
        store: KeyValueStore,
        pollInterval: TimeInterval = 2
    ) {
        self.client = client
        self.probe = probe
        self.store = store
        self.pollInterval = max(pollInterval, 0.5)
        let initial = CoreStatus.unavailable("carregando…")
        self.status = initial
        self.indicator = DeskIndicator(status: initial)
        // Plans are pure functions of the mode: computed once.
        var plans: [DeskMode: CorePlan] = [:]
        for mode in DeskMode.allCases {
            plans[mode] = CoreJSON.plan(from: client.planJSON(mode: mode))
        }
        self.plans = plans
        self.permissions = Permission.allCases.map { PermissionRow(permission: $0, state: probe.state(of: $0)) }
        self.edge = EdgePreferences.load(from: store)
    }

    /// The profile whose verified simulation is in the ledger, if any.
    public var currentMode: DeskMode? { status.verifiedMode }

    /// True if any plan breaks the "simulation only" contract. The core never
    /// does this; the UI shows an error instead of trusting such a document.
    public var contractViolation: Bool {
        status.hardwareConfirmed == true || plans.values.contains { !$0.isSimulationOnly }
    }

    /// Starts polling (idempotent). The first refresh runs immediately.
    public func start() {
        guard pollTask == nil else { return }
        let nanos = UInt64(pollInterval * 1_000_000_000)
        pollTask = Task { [weak self] in
            // Holds `self` strongly only during a refresh, never while sleeping.
            while !Task.isCancelled, self != nil {
                await self?.refresh()
                try? await Task.sleep(nanoseconds: nanos)
            }
        }
    }

    public func stop() {
        pollTask?.cancel()
        pollTask = nil
    }

    /// One poll: ledger status off the main thread, then permissions.
    public func refresh() async {
        let client = self.client
        let json = await Task.detached(priority: .utility) { client.statusJSON() }.value
        apply(status: CoreJSON.status(from: json))
        refreshPermissions()
        lastRefresh = Date()
    }

    public func refreshPermissions() {
        let rows = Permission.allCases.map { PermissionRow(permission: $0, state: probe.state(of: $0)) }
        if rows != permissions { permissions = rows }
    }

    /// Applies a status, publishing only real changes. A "coordinator busy"
    /// refusal means the CLI holds the ledger lock for a moment: keep the
    /// last good status instead of flashing "unavailable".
    public func apply(status new: CoreStatus) {
        if new.isBlocked, new.reason == "coordinator busy", !status.isBlocked {
            return
        }
        if new != status { status = new }
        let next = DeskIndicator(status: new)
        if next != indicator { indicator = next }
    }
}
