# HID transport (`dualdesk-transport`)

[English](#english) · [Português (pt-BR)](#português-pt-br)

## English

### What exists

`dualdesk-transport` is the only crate in the workspace that knows about device nodes. `dualdesk-hidpp` stays a pure codec (source scan in `crates/dualdesk-transport/tests/isolation.rs`).

| Piece | Linux | macOS | Proof level |
|---|---|---|---|
| Discovery | sysfs `class/hidraw/*/device/{uevent,report_descriptor}`, VID 046d, Bolt/Unifying receiver vs. paired device (wpid) vs. direct BT/USB | IOHIDManager properties (`VendorID`, `ProductID`, `PrimaryUsagePage`, `LocationID`), no `IOHIDDeviceOpen` | Linux: fake sysfs tree in a temp dir. macOS: type-check on Linux, build + pure tests on CI runners |
| Open | explicit absolute path, present in discovery, Logitech, HID++ descriptor; then `O_RDWR\|O_NONBLOCK\|O_CLOEXEC`, char-device check, `flock(LOCK_EX\|LOCK_NB)` | same approval rule; `IOHIDDeviceOpen(kIOHIDOptionsTypeNone)` (never Seize) | Linux: temp files, a test-owned pty. macOS: never run |
| I/O | `poll` with deadline, non-blocking read/write, EOF/EIO/ENODEV = disconnect | `IOHIDDeviceSetReport` + input-report callback on the current run loop | Linux: socketpair SEQPACKET + pty. macOS: never run |
| `hidpp::Transport` adapter | `ReportTransport`: only well-formed HID++ short/long frames are written; receive wait capped at 2 s; non-HID++ (DJ) reports dropped and counted; replies with a foreign sw_id flagged | same adapter | in-memory script + socketpair with the hidpp fake receiver on a thread |
| CLI | `dualdesk handoff --dry-run PLAN` prints device, slot, channel and hex frames, opens nothing; `dualdesk handoff --apply` always exits 2; `dualdesk hid-list --consent-read` reads `/sys` only | `hid-list` uses sysfs, so it is Linux-only | binary tests with a FIFO as receiver path (opening it would hang the test) |

Limits that matter at the desk:

* `flock` is **advisory**. It makes a second `dualdesk` fail with `Busy`, but Solaar, the legacy `kvm-switch` and anything else that opens hidraw are not stopped by it. hidraw also delivers every input report to every open handle, so a parallel HID++ client sees our replies and we see theirs. The sw_id check only flags this; it does not prevent it.
* `set-current-host` has no reply by design. Success means "frame written"; arrival on the other host stays `unverified`. A link drop (0x41 with link-not-established) only proves the device left this receiver.
* macOS: the adapter was written with a hand-rolled minimal FFI because `io-kit-sys`/`core-foundation` are not in the offline cache. It compiles only on macOS: `rust.yml` builds it and runs the pure tests (`tests/macos_pure.rs`) on macOS arm64 and Intel runners, and it was type-checked on Linux with `RUSTFLAGS="--cfg dualdesk_macos_check"`. It was never executed against a device. Input Monitoring (TCC) may be required and shows up as `PermissionDenied`.

### Example plan

`rust/examples/handoff-plan.json` (channel numbers are placeholders; read them off the devices):

```json
{"version": 1, "target": "mac", "receiver_path": "/dev/hidraw2",
 "devices": {"keyboard": {"slot": 1, "wpid": "B367", "channels": {"linux": 1, "mac": 2}},
             "mouse":    {"slot": 3, "wpid": "B042", "channels": {"linux": 1, "mac": 2}}}}
```

Dry run of that file (real output, abbreviated):

```text
mouse     slot 3 -> channel 2 (host_index 1), delay 0 ms
  get-feature       10 03 00 0A 18 14 00   reply expected
  get-host-info     10 03 ?? 0A 00 00 00   reply expected
  set-current-host  10 03 ?? 1A 01 00 00   no reply
keyboard  slot 1 -> channel 2 (host_index 1), delay 150 ms
  get-feature       10 01 00 0A 18 14 00   reply expected
  get-host-info     10 01 ?? 0A 00 00 00   reply expected
  set-current-host  10 01 ?? 1A 01 00 00   no reply
```

`??` is the ChangeHost (0x1814) feature index, resolved at run time by `get-feature` unless `change_host_index` is in the plan.

### Runbook: assisted physical window

Not performed yet. `--apply` stays blocked (exit 2) until this window has been run once with a person at the desk and its record is added to this file. Nobody runs it unattended.

**Pre-checks** (all read-only; none opens a hidraw node):

1. Close the Solaar GUI and stop the legacy `kvm-switch` daemon. Both keep hidraw handles open and talk HID++ on the same receiver; do not run them in parallel with the window.
   `pgrep -af 'solaar|kvm-switch'` must print nothing.
   `fuser -v /dev/hidraw*` must list no holder (it reads `/proc`, it does not open the nodes).
2. No concurrent DDC: the legacy KVM switches monitor inputs over DDC/CI. `pgrep -af 'ddcutil|kvm-switch'` must print nothing, and no edge trigger may be armed during the window.
3. On the Mac: quit Logi Options+ (`pgrep -l -i 'logioptionsplus'` must print nothing). It also speaks HID++ to the same devices.
4. `dualdesk hid-list --consent-read`: identify the Bolt receiver HID++ node (`role: receiver`, `kind: bolt`, `hidpp: true`) and the paired wpids. Put that exact path in the plan.
5. `dualdesk handoff --dry-run plan.json`: read every frame. Slots, wpids and channels must match what Solaar showed before it was closed.
6. Recovery is reachable: the keyboard Easy-Switch keys and the mouse channel button work, and the monitor OSD can switch inputs by hand.

**The single manual command** (once the gate is lifted; today it exits 2 and opens nothing):

```sh
dualdesk handoff --apply plan.json
```

Expected: the mouse leaves first, the keyboard 150 ms later; output says `requested` and `arrival: unverified`. Confirm arrival by eye on the other host.

**Manual recovery:**

* Keyboard: press the Easy-Switch key of the channel you want (1/2/3). Mouse: press the channel button underneath until the LED shows the channel.
* Video: switch the input on the monitor OSD with its physical buttons. Do not start DDC tools while recovering.
* If a device does not come back: switch it off and on, or unplug and replug the Bolt receiver. Do **not** re-pair during the window.
* Then reopen Solaar/Options+ if wanted, and record what happened here.

## Português (pt-BR)

### O que existe

`dualdesk-transport` é o único crate do workspace que conhece nós de dispositivo. O `dualdesk-hidpp` continua codec puro (varredura de fontes em `crates/dualdesk-transport/tests/isolation.rs`).

| Parte | Linux | macOS | Nível de prova |
|---|---|---|---|
| Descoberta | sysfs `class/hidraw/*/device/{uevent,report_descriptor}`, VID 046d, receptor Bolt/Unifying vs. dispositivo pareado (wpid) vs. BT/USB direto | propriedades do IOHIDManager (`VendorID`, `ProductID`, `PrimaryUsagePage`, `LocationID`), sem `IOHIDDeviceOpen` | Linux: árvore sysfs falsa em diretório temporário. macOS: type-check no Linux, build + testes puros nos runners da CI |
| Abertura | caminho absoluto explícito, presente na descoberta, Logitech, descritor HID++; depois `O_RDWR\|O_NONBLOCK\|O_CLOEXEC`, checagem de char device, `flock(LOCK_EX\|LOCK_NB)` | mesma regra de aprovação; `IOHIDDeviceOpen(kIOHIDOptionsTypeNone)` (nunca Seize) | Linux: arquivos temporários e um pty do teste. macOS: nunca executado |
| E/S | `poll` com prazo, leitura/escrita não bloqueantes, EOF/EIO/ENODEV = desconexão | `IOHIDDeviceSetReport` + callback de relatório no run loop corrente | Linux: socketpair SEQPACKET + pty. macOS: nunca executado |
| Adaptador `hidpp::Transport` | `ReportTransport`: só quadros HID++ curtos/longos bem formados são escritos; espera limitada a 2 s; relatórios não HID++ (DJ) descartados e contados; respostas com sw_id alheio sinalizadas | mesmo adaptador | roteiro em memória + socketpair com o receptor falso do hidpp numa thread |
| CLI | `dualdesk handoff --dry-run PLANO` imprime dispositivo, slot, canal e quadros em hexadecimal, sem abrir nada; `dualdesk handoff --apply` sempre sai com 2; `dualdesk hid-list --consent-read` só lê `/sys` | `hid-list` usa sysfs, então é só Linux | testes do binário com um FIFO como caminho do receptor (abrir travaria o teste) |

Limites que importam na mesa:

* `flock` é **consultivo**. Faz um segundo `dualdesk` falhar com `Busy`, mas não impede Solaar, o `kvm-switch` legado nem nada que abra o hidraw. O hidraw ainda entrega cada relatório a todos os handles abertos: um cliente HID++ paralelo vê nossas respostas e nós vemos as dele. A checagem de sw_id só sinaliza; não impede.
* `set-current-host` não tem resposta por projeto. Sucesso significa "quadro escrito"; a chegada no outro host fica `unverified`. A queda do link (0x41 com link não estabelecido) só prova que o dispositivo saiu deste receptor.
* macOS: o adaptador usa FFI mínima escrita à mão porque `io-kit-sys`/`core-foundation` não estão no cache offline. Compila só em macOS: o `rust.yml` compila e roda os testes puros (`tests/macos_pure.rs`) em runners macOS arm64 e Intel, e passou por type-check em Linux com `RUSTFLAGS="--cfg dualdesk_macos_check"`. Nunca foi executado contra um dispositivo. Pode exigir Monitoramento de Entrada (TCC), que aparece como `PermissionDenied`.

### Plano de exemplo

`rust/examples/handoff-plan.json` (os números de canal são marcadores; leia nos dispositivos). O dry-run desse arquivo está na seção em inglês acima; `??` é o índice da feature ChangeHost (0x1814), resolvido em tempo de execução pelo `get-feature`, a menos que o plano traga `change_host_index`.

### Runbook: janela física assistida

Ainda não realizada. `--apply` continua bloqueado (exit 2) até esta janela ser feita uma vez com alguém na mesa e o registro dela entrar neste arquivo. Ninguém roda isto sem acompanhamento.

**Pré-checagens** (todas somente leitura; nenhuma abre nó hidraw):

1. Feche a GUI do Solaar e pare o daemon `kvm-switch` legado. Os dois mantêm handles hidraw abertos e falam HID++ no mesmo receptor; não rode em paralelo com a janela.
   `pgrep -af 'solaar|kvm-switch'` não pode imprimir nada.
   `fuser -v /dev/hidraw*` não pode listar ninguém (lê `/proc`, não abre os nós).
2. Sem DDC concorrente: o KVM legado troca a entrada do monitor por DDC/CI. `pgrep -af 'ddcutil|kvm-switch'` não pode imprimir nada, e nenhum gatilho de borda pode ficar armado durante a janela.
3. No Mac: feche o Logi Options+ (`pgrep -l -i 'logioptionsplus'` não pode imprimir nada). Ele também fala HID++ com os mesmos dispositivos.
4. `dualdesk hid-list --consent-read`: identifique o nó HID++ do receptor Bolt (`role: receiver`, `kind: bolt`, `hidpp: true`) e os wpids pareados. Coloque esse caminho exato no plano.
5. `dualdesk handoff --dry-run plano.json`: leia cada quadro. Slots, wpids e canais precisam bater com o que o Solaar mostrava antes de ser fechado.
6. A recuperação está ao alcance: as teclas Easy-Switch do teclado e o botão de canal do mouse funcionam, e o OSD do monitor troca a entrada na mão.

**O único comando manual** (quando o gate for liberado; hoje sai com 2 e não abre nada):

```sh
dualdesk handoff --apply plano.json
```

Esperado: o mouse sai primeiro e o teclado 150 ms depois; a saída diz `requested` e `arrival: unverified`. Confirme a chegada olhando o outro host.

**Recuperação manual:**

* Teclado: aperte a tecla Easy-Switch do canal desejado (1/2/3). Mouse: aperte o botão de canal embaixo até o LED mostrar o canal.
* Vídeo: troque a entrada pelo OSD do monitor, nos botões físicos. Não inicie ferramentas DDC durante a recuperação.
* Se um dispositivo não voltar: desligue e ligue, ou tire e recoloque o receptor Bolt. **Não** refaça pareamento durante a janela.
* Depois reabra Solaar/Options+ se quiser e registre aqui o que aconteceu.
