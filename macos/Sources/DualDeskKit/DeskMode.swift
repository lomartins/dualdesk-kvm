import Foundation

/// The three desk profiles of the core (`Mode` in dualdesk-core).
public enum DeskMode: String, CaseIterable, Identifiable, Sendable {
    case allLinux = "all-linux"
    case allMac = "all-mac"
    case split = "split"

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .allLinux: return "Tudo no Linux"
        case .allMac: return "Tudo no Mac (local)"
        case .split: return "Dividido"
        }
    }

    public var symbolName: String {
        switch self {
        case .allLinux: return "display.2"
        case .allMac: return "laptopcomputer"
        case .split: return "rectangle.split.2x1"
        }
    }
}

/// pt-BR one-line summary of a plan, for the profile list.
public enum PlanSummary {
    static func host(_ raw: String?) -> String {
        switch raw {
        case "linux"?: return "Linux"
        case "mac"?: return "Mac"
        case let other?: return other
        case nil: return "?"
        }
    }

    static func peripherals(_ raw: String?) -> String {
        switch raw {
        case "preserve"?: return "mantidos"
        case "linux"?: return "Linux"
        case "mac"?: return "Mac"
        case let other?: return other
        case nil: return "?"
        }
    }

    public static func text(for plan: CorePlan) -> String {
        guard plan.status == "planned" else {
            return "Plano indisponível: \(plan.reason ?? plan.status)"
        }
        let owners = plan.externalOwners ?? [:]
        return "Esquerda: \(host(owners["left"])) · Direita: \(host(owners["right"]))"
            + " · Teclado/mouse: \(peripherals(plan.peripherals))"
    }
}
