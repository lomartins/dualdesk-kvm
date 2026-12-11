@testable import DualDeskKit
import XCTest

final class MenuBarModelTests: XCTestCase {
    private let allGranted = FakeProbe(states: [
        .inputMonitoring: .granted, .accessibility: .granted, .bluetooth: .granted,
    ])

    @MainActor
    private func makeModel(
        _ statuses: [String?],
        probe: FakeProbe? = nil,
        store: MemoryStore = MemoryStore()
    ) -> (MenuBarModel, ScriptedClient) {
        let client = ScriptedClient(statuses)
        let model = MenuBarModel(client: client, probe: probe ?? allGranted, store: store, pollInterval: 2)
        return (model, client)
    }

    @MainActor
    func testStartsUnavailableWithPlansLoaded() {
        let (model, client) = makeModel([Fixtures.statusAllMac])
        XCTAssertEqual(client.statusCalls, 0, "no status read before the first refresh")
        XCTAssertTrue(model.status.isBlocked)
        XCTAssertEqual(Set(model.plans.keys), Set(DeskMode.allCases))
        XCTAssertTrue(model.plans.values.allSatisfy { $0.status == "planned" && $0.isSimulationOnly })
        XCTAssertFalse(model.contractViolation)
        XCTAssertEqual(model.pollInterval, 2)
    }

    @MainActor
    func testRefreshMapsStatusToIndicator() async {
        let (model, _) = makeModel([Fixtures.statusSplit, Fixtures.statusAllMac, Fixtures.statusEmpty])
        await model.refresh()
        XCTAssertEqual(model.indicator, .split)
        XCTAssertEqual(model.currentMode, .split)
        XCTAssertNotNil(model.lastRefresh)
        await model.refresh()
        XCTAssertEqual(model.indicator, .local)
        XCTAssertEqual(model.currentMode, .allMac)
        await model.refresh()
        XCTAssertEqual(model.indicator, .noSimulation)
        XCTAssertNil(model.currentMode)
    }

    @MainActor
    func testCoordinatorBusyKeepsLastGoodStatus() async {
        let (model, _) = makeModel([Fixtures.statusSplit, Fixtures.busy, Fixtures.statusAllMac])
        await model.refresh()
        await model.refresh()
        XCTAssertEqual(model.indicator, .split, "a momentary lock must not flash 'unavailable'")
        await model.refresh()
        XCTAssertEqual(model.indicator, .local)
    }

    @MainActor
    func testBusyOnFirstReadIsShown() async {
        let (model, _) = makeModel([Fixtures.busy])
        await model.refresh()
        XCTAssertEqual(model.indicator, .unavailable("coordinator busy"))
    }

    @MainActor
    func testNilAndGarbageFromCoreAreUnavailable() async {
        let (model, _) = makeModel([Fixtures.statusSplit, nil, "not json"])
        await model.refresh()
        await model.refresh()
        XCTAssertEqual(model.indicator, .unavailable("núcleo Rust não respondeu"))
        await model.refresh()
        XCTAssertEqual(model.indicator, .unavailable("resposta inválida do núcleo"))
    }

    @MainActor
    func testPermissionsComeFromProbe() async {
        let probe = FakeProbe(states: [.inputMonitoring: .denied, .accessibility: .granted])
        let (model, _) = makeModel([Fixtures.statusEmpty], probe: probe)
        XCTAssertEqual(model.permissions.map(\.permission), Permission.allCases)
        XCTAssertEqual(model.permissions.map(\.state), [.denied, .granted, .unknown])
    }

    @MainActor
    func testEdgeChangesArePersisted() {
        let store = MemoryStore()
        let (model, _) = makeModel([Fixtures.statusEmpty], store: store)
        XCTAssertTrue(store.values.isEmpty, "loading must not write")
        model.edge.side = .left
        model.edge.delayMs = 9000
        XCTAssertEqual(store.values["edge.side"] as? String, "left")
        XCTAssertEqual(store.values["edge.delayMs"] as? Int, 2000)
        let (reloaded, _) = makeModel([Fixtures.statusEmpty], store: store)
        XCTAssertEqual(reloaded.edge, EdgePreferences(side: .left, delayMs: 2000))
    }

    @MainActor
    func testPollingRefreshesUntilStopped() async throws {
        let client = ScriptedClient([Fixtures.statusSplit])
        let model = MenuBarModel(client: client, probe: allGranted, store: MemoryStore(), pollInterval: 0.5)
        model.start()
        model.start() // idempotent: still one loop
        for _ in 0..<40 where model.indicator != .split {
            try await Task.sleep(nanoseconds: 50_000_000)
        }
        XCTAssertEqual(model.indicator, .split)
        model.stop()
        let calls = client.statusCalls
        try await Task.sleep(nanoseconds: 700_000_000)
        XCTAssertLessThanOrEqual(client.statusCalls, calls + 1, "no polling after stop")
    }

    func testCopyStaysHonest() {
        XCTAssertTrue(AppCopy.simulationNotice.contains("simulação"))
        XCTAssertTrue(AppCopy.simulationNotice.contains("gate de hardware pendente"))
        XCTAssertTrue(AppCopy.applyBlocked.hasPrefix("Bloqueado"))
    }
}
