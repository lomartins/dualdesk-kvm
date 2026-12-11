import Foundation

/// What the menu bar shows (icon + short text), derived from the ledger
/// status alone. It describes the last *simulated* state; nothing here
/// observes or controls real monitors or peripherals.
public enum DeskIndicator: Equatable, Sendable {
    /// Verified simulation of `all-mac`: everything on this Mac.
    case local
    /// Verified simulation of `split`: left panel Linux, right panel Mac.
    case split
    /// Verified simulation of `all-linux`.
    case linux
    /// Empty ledger: nothing simulated yet.
    case noSimulation
    /// A transition was interrupted; run `dualdesk status` and recover.
    case recovery
    /// The last simulation failed and was rolled back.
    case rolledBack
    /// The core refused or could not be read.
    case unavailable(String)

    public init(status: CoreStatus) {
        switch status.status {
        case "simulated-verified":
            switch status.verifiedMode {
            case .allMac?: self = .local
            case .split?: self = .split
            case .allLinux?: self = .linux
            case nil: self = .unavailable("modo desconhecido: \(status.mode ?? "nenhum")")
            }
        case "empty": self = .noSimulation
        case "recovery-required": self = .recovery
        case "rolled-back": self = .rolledBack
        case "blocked": self = .unavailable(status.reason ?? "bloqueado")
        default: self = .unavailable("estado desconhecido: \(status.status)")
        }
    }

    /// SF Symbol, available on macOS 13.
    public var symbolName: String {
        switch self {
        case .local: return "laptopcomputer"
        case .split: return "rectangle.split.2x1"
        case .linux: return "display.2"
        case .noSimulation: return "display"
        case .recovery: return "exclamationmark.triangle"
        case .rolledBack: return "arrow.uturn.backward.circle"
        case .unavailable: return "questionmark.circle"
        }
    }

    /// Short text next to the menu bar icon.
    public var shortTitle: String {
        switch self {
        case .local: return "Local"
        case .split: return "Split"
        case .linux: return "Linux"
        case .noSimulation: return "—"
        case .recovery: return "Recuperar"
        case .rolledBack: return "Revertido"
        case .unavailable: return "?"
        }
    }

    public var title: String {
        switch self {
        case .local: return "Local: tudo no Mac"
        case .split: return "Split: esquerda Linux, direita Mac"
        case .linux: return "Tudo no Linux"
        case .noSimulation: return "Nenhuma simulação ainda"
        case .recovery: return "Recuperação necessária"
        case .rolledBack: return "Última simulação revertida"
        case .unavailable: return "Núcleo indisponível"
        }
    }

    public var detail: String {
        switch self {
        case .local, .split, .linux:
            return "Estado da última simulação verificada no ledger."
        case .noSimulation:
            return "Rode \"dualdesk simulate <modo>\" no Terminal para pré-visualizar."
        case .recovery:
            return "Uma transição ficou pendente. Consulte \"dualdesk status\" no Terminal."
        case .rolledBack:
            return "A simulação falhou e foi desfeita."
        case .unavailable(let reason):
            return reason
        }
    }

    /// Needs the user's attention (tinted icon).
    public var isWarning: Bool {
        switch self {
        case .recovery, .rolledBack, .unavailable: return true
        case .local, .split, .linux, .noSimulation: return false
        }
    }
}
