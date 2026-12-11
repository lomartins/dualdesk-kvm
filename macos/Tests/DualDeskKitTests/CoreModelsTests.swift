@testable import DualDeskKit
import XCTest

final class CoreModelsTests: XCTestCase {
    func testDecodesPlanForEveryMode() {
        for mode in DeskMode.allCases {
            let plan = CoreJSON.plan(from: Fixtures.plan(for: mode))
            XCTAssertEqual(plan.status, "planned")
            XCTAssertEqual(plan.mode, mode.rawValue)
            XCTAssertEqual(plan.live, "blocked")
            XCTAssertEqual(plan.applied, false)
            XCTAssertEqual(plan.hardwareConfirmed, false)
            XCTAssertEqual(plan.requirements?.count, 4)
            XCTAssertTrue(plan.isSimulationOnly)
        }
        let split = CoreJSON.plan(from: Fixtures.planSplit)
        XCTAssertEqual(split.externalOwners, ["left": "linux", "right": "mac"])
        XCTAssertEqual(split.peripherals, "preserve")
    }

    func testDecodesBlockedPlan() {
        let plan = CoreJSON.plan(from: Fixtures.blockedUnknownProfile)
        XCTAssertEqual(plan.status, "blocked")
        XCTAssertEqual(plan.reason, "unknown profile")
        XCTAssertEqual(PlanSummary.text(for: plan), "Plano indisponível: unknown profile")
    }

    func testDecodesStatuses() {
        let empty = CoreJSON.status(from: Fixtures.statusEmpty)
        XCTAssertEqual(empty.status, "empty")
        XCTAssertNil(empty.mode)
        XCTAssertNil(empty.desk)
        XCTAssertEqual(empty.revision, 0)
        XCTAssertEqual(empty.hardwareConfirmed, false)
        XCTAssertNil(empty.verifiedMode)

        let mac = CoreJSON.status(from: Fixtures.statusAllMac)
        XCTAssertEqual(mac.status, "simulated-verified")
        XCTAssertEqual(mac.verifiedMode, .allMac)
        XCTAssertEqual(mac.source, "synthetic")
        XCTAssertEqual(mac.desk, DeskSnapshot(left: "mac", right: "mac", keyboard: "mac", mouse: "mac"))

        let split = CoreJSON.status(from: Fixtures.statusSplit)
        XCTAssertEqual(split.verifiedMode, .split)
        XCTAssertEqual(split.desk?.right, "mac")
        XCTAssertEqual(split.desk?.keyboard, "linux")

        XCTAssertEqual(CoreJSON.status(from: Fixtures.statusRecovery).status, "recovery-required")
        XCTAssertEqual(CoreJSON.status(from: Fixtures.statusRolledBack).status, "rolled-back")
    }

    func testMissingOrInvalidDocumentsBecomeBlocked() {
        let missing = CoreJSON.status(from: nil)
        XCTAssertTrue(missing.isBlocked)
        XCTAssertEqual(missing.reason, "núcleo Rust não respondeu")

        for bad in ["", "{", "[]", "{\"mode\":\"split\"}", "{\"status\":3}"] {
            let s = CoreJSON.status(from: bad)
            XCTAssertTrue(s.isBlocked, bad)
            XCTAssertEqual(s.reason, "resposta inválida do núcleo", bad)
            XCTAssertTrue(CoreJSON.plan(from: bad).status == "blocked", bad)
        }
    }

    func testModeOnlyCountsWhenVerified() {
        let pending = CoreStatus(status: "recovery-required", mode: "split")
        XCTAssertNil(pending.verifiedMode)
        let unknown = CoreStatus(status: "simulated-verified", mode: "all-windows")
        XCTAssertNil(unknown.verifiedMode)
    }

    func testPlanThatClaimsHardwareIsNotSimulationOnly() {
        XCTAssertFalse(CorePlan(status: "planned", hardwareConfirmed: true, live: "blocked", applied: false).isSimulationOnly)
        XCTAssertFalse(CorePlan(status: "planned", hardwareConfirmed: false, live: "blocked", applied: true).isSimulationOnly)
        XCTAssertFalse(CorePlan(status: "planned", hardwareConfirmed: false, live: "live", applied: false).isSimulationOnly)
    }

    func testPlanSummaryIsPortuguese() {
        XCTAssertEqual(
            PlanSummary.text(for: CoreJSON.plan(from: Fixtures.planSplit)),
            "Esquerda: Linux · Direita: Mac · Teclado/mouse: mantidos"
        )
        XCTAssertEqual(
            PlanSummary.text(for: CoreJSON.plan(from: Fixtures.planAllMac)),
            "Esquerda: Mac · Direita: Mac · Teclado/mouse: Mac"
        )
    }
}
