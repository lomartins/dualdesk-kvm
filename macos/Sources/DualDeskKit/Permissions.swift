import Foundation

/// macOS privacy permissions the future hardware path will need. The app
/// only reads their state (no prompt) and deep-links to System Settings.
public enum Permission: String, CaseIterable, Identifiable, Sendable {
    case inputMonitoring
    case accessibility
    case bluetooth

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .inputMonitoring: return "Monitoramento de Entrada"
        case .accessibility: return "Acessibilidade"
        case .bluetooth: return "Bluetooth"
        }
    }

    public var purpose: String {
        switch self {
        case .inputMonitoring: return "Ler o receptor Logitech (HID++) para trocar de canal."
        case .accessibility: return "Detectar o cursor na borda da tela."
        case .bluetooth: return "Ver teclado e mouse pareados por Bluetooth."
        }
    }

    /// Privacy pane in System Settings (also valid on macOS 13+).
    public var settingsURL: URL {
        let anchor: String
        switch self {
        case .inputMonitoring: anchor = "Privacy_ListenEvent"
        case .accessibility: anchor = "Privacy_Accessibility"
        case .bluetooth: anchor = "Privacy_Bluetooth"
        }
        // Constant, well-formed URL.
        return URL(string: "x-apple.systempreferences:com.apple.preference.security?\(anchor)")!
    }
}

public enum PermissionState: Equatable, Sendable {
    case granted
    case denied
    case notDetermined
    case restricted
    case unknown

    /// `IOHIDCheckAccess` result: kIOHIDAccessTypeGranted = 0,
    /// kIOHIDAccessTypeDenied = 1, kIOHIDAccessTypeUnknown = 2.
    public init(ioHIDAccess raw: Int) {
        switch raw {
        case 0: self = .granted
        case 1: self = .denied
        case 2: self = .notDetermined
        default: self = .unknown
        }
    }

    /// `AXIsProcessTrusted()` cannot tell "denied" from "never asked".
    public init(accessibilityTrusted: Bool) {
        self = accessibilityTrusted ? .granted : .denied
    }

    /// `CBManager.authorization` raw value: notDetermined = 0,
    /// restricted = 1, denied = 2, allowedAlways = 3.
    public init(bluetoothAuthorization raw: Int) {
        switch raw {
        case 0: self = .notDetermined
        case 1: self = .restricted
        case 2: self = .denied
        case 3: self = .granted
        default: self = .unknown
        }
    }

    public var label: String {
        switch self {
        case .granted: return "Permitido"
        case .denied: return "Não permitido"
        case .notDetermined: return "Ainda não pedido"
        case .restricted: return "Restrito"
        case .unknown: return "Desconhecido"
        }
    }

    public var symbolName: String {
        switch self {
        case .granted: return "checkmark.circle.fill"
        case .denied: return "xmark.circle.fill"
        case .notDetermined: return "questionmark.circle"
        case .restricted: return "lock.circle"
        case .unknown: return "questionmark.circle"
        }
    }

    public var needsAction: Bool { self != .granted }
}

/// Reads one permission's state. The system implementation lives in the app
/// target (IOKit, ApplicationServices, CoreBluetooth); tests use a fake.
public protocol PermissionProbing {
    func state(of permission: Permission) -> PermissionState
}

public struct PermissionRow: Identifiable, Equatable, Sendable {
    public let permission: Permission
    public let state: PermissionState
    public var id: String { permission.id }

    public init(permission: Permission, state: PermissionState) {
        self.permission = permission
        self.state = state
    }
}
