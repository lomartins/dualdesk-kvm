import AppKit
import DualDeskKit
import SwiftUI

/// Icon + short text in the menu bar (e.g. "Local", "Split").
struct MenuBarLabel: View {
    @ObservedObject var model: MenuBarModel

    var body: some View {
        HStack(spacing: 3) {
            Image(systemName: model.indicator.symbolName)
            Text(model.indicator.shortTitle)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("DualDesk: " + model.indicator.title))
    }
}

struct MenuContentView: View {
    @ObservedObject var model: MenuBarModel

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            StatusHeader(indicator: model.indicator, contractViolation: model.contractViolation)
            SimulationNotice()
            Divider()
            ProfilesSection(plans: model.plans, current: model.currentMode)
            Divider()
            EdgeSection(edge: $model.edge)
            Divider()
            PermissionsSection(rows: model.permissions)
            Divider()
            Footer(lastRefresh: model.lastRefresh) {
                Task { await model.refresh() }
            }
        }
        .padding(14)
        .frame(width: 360)
        .onAppear { model.refreshPermissions() }
    }
}

struct StatusHeader: View {
    let indicator: DeskIndicator
    let contractViolation: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: indicator.symbolName)
                .font(.title2)
                .foregroundStyle(indicator.isWarning ? Color.orange : Color.accentColor)
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(indicator.title)
                    .font(.headline)
                Text(indicator.detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                if contractViolation {
                    Text(AppCopy.contractViolation)
                        .font(.caption)
                        .foregroundStyle(.red)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

struct SimulationNotice: View {
    var body: some View {
        Label {
            Text(AppCopy.simulationNotice)
                .font(.caption)
                .fixedSize(horizontal: false, vertical: true)
        } icon: {
            Image(systemName: "lock.fill")
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.yellow.opacity(0.15), in: RoundedRectangle(cornerRadius: 8))
    }
}

struct SectionTitle: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.subheadline.weight(.semibold))
    }
}

struct ProfilesSection: View {
    let plans: [DeskMode: CorePlan]
    let current: DeskMode?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Perfis")
            ForEach(DeskMode.allCases) { mode in
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: mode.symbolName)
                        .frame(width: 20)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(mode.title)
                        Text(PlanSummary.text(for: plans[mode] ?? CorePlan.unavailable("sem plano")))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 4)
                    if mode == current {
                        Image(systemName: "checkmark")
                            .foregroundStyle(Color.accentColor)
                            .help("Última simulação verificada")
                    }
                }
            }
            Button("Aplicar no hardware") {}
                .disabled(true)
                .help(AppCopy.applyBlocked)
            Text(AppCopy.applyBlocked)
                .font(.caption)
                .foregroundStyle(.secondary)
        }
    }
}

struct EdgeSection: View {
    @Binding var edge: EdgePreferences

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Gatilho de borda")
            Picker("Borda", selection: $edge.side) {
                ForEach(ScreenEdge.allCases) { side in
                    Text(side.title).tag(side)
                }
            }
            .pickerStyle(.segmented)
            Stepper(value: $edge.delayMs, in: EdgePreferences.delayRange, step: 50) {
                Text("Atraso: \(edge.delayMs) ms")
            }
            Text(AppCopy.edgeNote)
                .font(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

struct PermissionsSection: View {
    let rows: [PermissionRow]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Permissões")
            ForEach(rows) { row in
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: row.state.symbolName)
                        .foregroundStyle(Self.color(for: row.state))
                        .frame(width: 20)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(row.permission.title)
                        Text(row.state.label + " · " + row.permission.purpose)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 4)
                    if row.state.needsAction {
                        Button("Abrir Ajustes") {
                            _ = NSWorkspace.shared.open(row.permission.settingsURL)
                        }
                        .controlSize(.small)
                    }
                }
            }
            Text(AppCopy.permissionsNote)
                .font(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    static func color(for state: PermissionState) -> Color {
        switch state {
        case .granted: return .green
        case .denied: return .red
        case .restricted: return .orange
        case .notDetermined, .unknown: return .secondary
        }
    }
}

struct Footer: View {
    let lastRefresh: Date?
    let refresh: () -> Void

    var body: some View {
        HStack {
            if let lastRefresh {
                Text("Atualizado às \(lastRefresh, style: .time)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            Button("Atualizar", action: refresh)
                .controlSize(.small)
            Button("Sair") {
                NSApplication.shared.terminate(nil)
            }
            .controlSize(.small)
        }
    }
}
