# DualDesk KVM

<img src="assets/brand/png/icon-128.png" alt="DualDesk KVM icon" width="96" align="right">

[Português (Brasil)](docs/pt-BR.md) · [v0.1.0a1 prerelease](https://github.com/lomartins/dualdesk-kvm/releases/tag/v0.1.0a1) · [CLI checks](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) · [MIT](LICENSE)

**Rehearse how two external monitors and shared peripherals move between Linux and macOS.** This Python CLI plans and simulates the transitions. It does not switch hardware, target the built-in display, install a background service, or support a Windows agent.

<a href="demo/demo.mp4"><picture><source type="image/webp" srcset="demo/demo.webp"><img src="demo/demo-50fps.gif" alt="DualDesk KVM animation labeled SIMULATION • NO HARDWARE" width="960"></picture></a>

[Watch the 14-second simulation (MP4, 60 fps)](demo/demo.mp4) · [Still frame](demo/poster.png) · [Demo notes](demo/README.md)

## Profiles

| Profile | Left external | Right external | Peripheral behavior in the model |
|---|---|---|---|
| `all-linux` | Linux | Linux | Keyboard and mouse follow Linux after both displays verify |
| `all-mac` | Mac | Mac | Keyboard and mouse follow Mac after both displays verify |
| `split` | Linux | Mac | Selecting the profile leaves keyboard and mouse where they are |

In `split`, the Easy-Switch simulation moves only the modeled peripheral link: the keyboard arrival can make the mouse follow, but the video does not change. A channel number cannot enter or leave `split`. Each peripheral has its own channel map.

## Try it

From this checkout, with Python 3.10+ and pipx:

```sh
pipx install .
dualdesk                       # offline split plan; writes nothing
dualdesk doctor                # no devices opened
dualdesk simulate all-linux    # saves only synthetic state
dualdesk simulate all-mac
dualdesk simulate split
dualdesk status
python3 tools/replay.py        # two synthetic arrivals, temporary ledger
```

`simulated-verified` means readback matched in the model. `apply` exits 2 without taking action. Separate installations keep separate ledgers unless you point them at the same [explicitly pinned SSH coordinator](docs/operations.md#one-coordinator-over-ssh). Uninstall with `pipx uninstall dualdesk-kvm`; this leaves the ledger in place.

## Install

Today: the Python prerelease wheel (`pipx install ./dualdesk_kvm-0.1.0a1-py3-none-any.whl`) or a Rust build from source on Linux. macOS from source is documented but not yet run on a Mac. Homebrew and `.dmg` are planned and **not available yet**. Details: [Install](docs/install.md) · [Build on macOS](docs/build-macos.md).

## Evidence and limits

The local Linux checks cover the unit tests, installation and replay. [GitHub Actions](https://github.com/lomartins/dualdesk-kvm/actions/workflows/ci.yml) checks the offline CLI on Ubuntu and macOS runners, not a physical desk. The read-only observers use synthetic fixtures in tests. Physical switching is unavailable; hardware compatibility and latency are unverified.

[Operator guide and recovery](docs/operations.md) · [Reproduce the checks](STATUS.md) · [Origins and third-party notices](ORIGINS.md)
