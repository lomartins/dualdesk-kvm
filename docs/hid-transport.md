# HID transport (`dualdesk-transport`)

## What exists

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

## Example plan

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

## Runbook: assisted physical window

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

