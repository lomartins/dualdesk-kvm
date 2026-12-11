import ApplicationServices
import CoreBluetooth
import DualDeskKit
import IOKit
import IOKit.hid

/// Reads TCC permission state without prompting. The raw-value mapping is in
/// `PermissionState` (DualDeskKit), where it is unit-tested.
struct SystemPermissionProbe: PermissionProbing {
    func state(of permission: Permission) -> PermissionState {
        switch permission {
        case .inputMonitoring:
            let access = IOHIDCheckAccess(kIOHIDRequestTypeListenEvent)
            return PermissionState(ioHIDAccess: Int(access.rawValue))
        case .accessibility:
            return PermissionState(accessibilityTrusted: AXIsProcessTrusted())
        case .bluetooth:
            // Class property: reads the authorization, never creates a manager.
            return PermissionState(bluetoothAuthorization: CBManager.authorization.rawValue)
        }
    }
}
