import Foundation

/// Fixed pt-BR copy shared by the views and checked by the tests.
public enum AppCopy {
    /// Shown at the top of the window: the app must never look like a
    /// working KVM switch while `apply` is blocked in the core.
    public static let simulationNotice =
        "Prévia de simulação · gate de hardware pendente. Este app não troca monitores, teclado nem mouse."

    public static let applyBlocked =
        "Bloqueado: gate físico de hardware pendente (docs/hid-transport.md)."

    public static let edgeNote =
        "Salvo só neste Mac. O detector de borda roda no Linux (Hyprland) com a própria configuração; copie estes valores para lá."

    public static let permissionsNote =
        "O app só lê o estado destas permissões; nada é usado enquanto o gate de hardware estiver pendente."

    public static let contractViolation =
        "Erro: o núcleo alegou controle de hardware. Ignorado; isso não deveria acontecer."
}
