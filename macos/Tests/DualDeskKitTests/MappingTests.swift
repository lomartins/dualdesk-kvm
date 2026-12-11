@testable import DualDeskKit
import XCTest

final class DeskIndicatorTests: XCTestCase {
    func testVerifiedModesMapToLocalSplitLinux() {
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.statusAllMac)), .local)
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.statusSplit)), .split)
        XCTAssertEqual(
            DeskIndicator(status: CoreStatus(status: "simulated-verified", mode: "all-linux")),
            .linux
        )
    }

    func testOtherStates() {
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.statusEmpty)), .noSimulation)
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.statusRecovery)), .recovery)
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.statusRolledBack)), .rolledBack)
        XCTAssertEqual(DeskIndicator(status: CoreJSON.status(from: Fixtures.busy)), .unavailable("coordinator busy"))
        XCTAssertEqual(
            DeskIndicator(status: CoreStatus(status: "applied-live")),
            .unavailable("estado desconhecido: applied-live")
        )
        XCTAssertEqual(
            DeskIndicator(status: CoreStatus(status: "simulated-verified", mode: nil)),
            .unavailable("modo desconhecido: nenhum")
        )
    }

    func testIconsAndShortTitles() {
        let cases: [(DeskIndicator, String, String, Bool)] = [
            (.local, "laptopcomputer", "Local", false),
            (.split, "rectangle.split.2x1", "Split", false),
            (.linux, "display.2", "Linux", false),
            (.noSimulation, "display", "—", false),
            (.recovery, "exclamationmark.triangle", "Recuperar", true),
            (.rolledBack, "arrow.uturn.backward.circle", "Revertido", true),
            (.unavailable("x"), "questionmark.circle", "?", true),
        ]
        for (indicator, symbol, short, warning) in cases {
            XCTAssertEqual(indicator.symbolName, symbol)
            XCTAssertEqual(indicator.shortTitle, short)
            XCTAssertEqual(indicator.isWarning, warning)
            XCTAssertFalse(indicator.title.isEmpty)
            XCTAssertFalse(indicator.detail.isEmpty)
        }
        XCTAssertEqual(DeskIndicator.unavailable("coordinator busy").detail, "coordinator busy")
    }
}

final class PermissionStateTests: XCTestCase {
    func testIOHIDAccessMapping() {
        XCTAssertEqual(PermissionState(ioHIDAccess: 0), .granted)
        XCTAssertEqual(PermissionState(ioHIDAccess: 1), .denied)
        XCTAssertEqual(PermissionState(ioHIDAccess: 2), .notDetermined)
        XCTAssertEqual(PermissionState(ioHIDAccess: 99), .unknown)
    }

    func testAccessibilityMapping() {
        XCTAssertEqual(PermissionState(accessibilityTrusted: true), .granted)
        XCTAssertEqual(PermissionState(accessibilityTrusted: false), .denied)
    }

    func testBluetoothMapping() {
        XCTAssertEqual(PermissionState(bluetoothAuthorization: 0), .notDetermined)
        XCTAssertEqual(PermissionState(bluetoothAuthorization: 1), .restricted)
        XCTAssertEqual(PermissionState(bluetoothAuthorization: 2), .denied)
        XCTAssertEqual(PermissionState(bluetoothAuthorization: 3), .granted)
        XCTAssertEqual(PermissionState(bluetoothAuthorization: -1), .unknown)
    }

    func testOnlyGrantedNeedsNoAction() {
        XCTAssertFalse(PermissionState.granted.needsAction)
        for state in [PermissionState.denied, .notDetermined, .restricted, .unknown] {
            XCTAssertTrue(state.needsAction)
            XCTAssertFalse(state.label.isEmpty)
        }
    }

    func testSettingsDeepLinks() {
        XCTAssertEqual(
            Permission.inputMonitoring.settingsURL.absoluteString,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
        )
        XCTAssertEqual(
            Permission.accessibility.settingsURL.absoluteString,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        )
        XCTAssertEqual(
            Permission.bluetooth.settingsURL.absoluteString,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth"
        )
        XCTAssertEqual(Permission.allCases.map(\.title), ["Monitoramento de Entrada", "Acessibilidade", "Bluetooth"])
    }
}

final class EdgePreferencesTests: XCTestCase {
    func testDefaultsMatchCore() {
        let prefs = EdgePreferences.load(from: MemoryStore())
        XCTAssertEqual(prefs.side, .right)
        XCTAssertEqual(prefs.delayMs, 350)
        XCTAssertEqual(EdgePreferences.delayRange, 150...2000)
    }

    func testDelayIsClampedOnInitAndMutation() {
        XCTAssertEqual(EdgePreferences(delayMs: 10).delayMs, 150)
        XCTAssertEqual(EdgePreferences(delayMs: 99_999).delayMs, 2000)
        var prefs = EdgePreferences(side: .left, delayMs: 500)
        prefs.delayMs = 5
        XCTAssertEqual(prefs.delayMs, 150)
        prefs.delayMs = 2001
        XCTAssertEqual(prefs.delayMs, 2000)
    }

    func testRoundTripThroughStore() {
        let store = MemoryStore()
        EdgePreferences(side: .top, delayMs: 800).save(to: store)
        XCTAssertEqual(EdgePreferences.load(from: store), EdgePreferences(side: .top, delayMs: 800))
    }

    func testGarbageInStoreFallsBackToDefaults() {
        let store = MemoryStore()
        store.values = ["edge.side": "diagonal", "edge.delayMs": "fast"]
        XCTAssertEqual(EdgePreferences.load(from: store), EdgePreferences())
        store.values = ["edge.delayMs": 10]
        XCTAssertEqual(EdgePreferences.load(from: store).delayMs, 150)
    }

    func testUserDefaultsConforms() {
        let suite = "dev.luisamartins.dualdesk.tests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        EdgePreferences(side: .bottom, delayMs: 1200).save(to: defaults)
        XCTAssertEqual(EdgePreferences.load(from: defaults), EdgePreferences(side: .bottom, delayMs: 1200))
    }
}
