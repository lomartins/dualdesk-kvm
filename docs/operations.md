# Operator guide

## Install and choose a state owner

Run `pipx install .` from this checkout, not from a package index. Alternatively: `python3 -m venv .venv`, `.venv/bin/python -m pip install .`, `.venv/bin/dualdesk doctor`. Python 3.10+ on Linux or macOS; no runtime dependencies. Building from source may fetch setuptools. A prebuilt wheel can be installed with `pipx install /path/to/dualdesk_kvm-0.1.0a1-py3-none-any.whl`. No system drivers or services are installed. Use global flags **before** the subcommand.

`dualdesk` and `dualdesk plan MODE` do not open the ledger, network or devices unless you explicitly specify `--peer`. `simulate` starts from a synthetic all-Linux fixture, not from the physical desk. The first verified run creates a profile. The owner-only ledger is under `$XDG_STATE_HOME/dualdesk-kvm` (default `~/.local/state/dualdesk-kvm`). Override with `--state-dir DIR`. Keep it on a local filesystem with working `flock`, rename and fsync, not a cloud-sync/network mount. Only the coordinator owns it. `status` may create the directory and lock file; it does not initialize a confirmed profile. `doctor` does not query hardware.

## One coordinator over SSH

Optional for a future, authorized private SSH setup. **Do not enable remote login, open a port, or use an unrestricted account/key for this preview.** No remote setup was performed. Both clients may point to the same coordinator, or one may run locally against its ledger. Without `--peer`, state is local; on transport failure there is no fallback to a new local authority.

1. Use an already authorized private OpenSSH endpoint and a dedicated non-admin coordinator account. Use a separate client key per authorized operator. An authorized key grants the preview operations below, not physical access or independent machine attestation. Leave this feature off if the platform owner cannot approve the key restrictions.
2. On that account, restrict **each** public key to one fixed server-side command using its `authorized_keys` options. Template only (replace the paths and key material privately):

   ```text
   restrict,command="/absolute/path/to/dualdesk --state-dir /private/preview-state --config /private/channels.json rpc" ssh-ed25519 PUBLIC_KEY_MATERIAL
   ```

   The server administrator chooses the immutable command, config and state path; no client-provided paths or command interpolation. Do not add an unforced copy of the same key. The account and its shell environment must not allow a client to override the forced command or Python import paths. Revoke the key to remove access.
3. Obtain the coordinator host key or fingerprint **out of band** and verify the entry in a dedicated `known_hosts` file. Do not trust first-use prompts, an unverified key scan or a peer name. Set the private key to `0600`; the pins must be owner-controlled and not group/world writable. Use absolute paths without whitespace or expansions. Example `peer.json` (placeholders, not installed):

   ```json
   {"host":"desk.example.invalid","user":"preview","identity":"/private/client-key","known_hosts":"/private/desk-known-hosts"}
   ```

4. `dualdesk --peer peer.json status` and `dualdesk --peer peer.json simulate split` are ordinary preview commands. `--config` belongs on the coordinator, not in a remote request. The client ignores user SSH config, disables forwarding/agent use and password fallback, checks host keys strictly and sends the constant `dualdesk-preview-v1`. The receiver rejects other original commands and only accepts bounded v1 JSON: `status`, `doctor`, `plan`, `simulate`, `window`, `event`. No probe, shell, filename, hardware command, bind, file upload or pair operation is exposed. The SSH session is the authentication boundary; a JSON host label is not authentication. Physical apply is unavailable even to the authorized operator. On timeout, query `status`; never retransmit a possibly completed change blindly.

## Arrival hook (off by default)

Copy [the inert example](../examples/channels.json) to a private path for rehearsal. The example is deliberately nonuniform. Set `enabled` to `true` **only in your rehearsal copy**. Map each device's own paired slots (1-based) to `linux` and `mac`; reserve `windows` only if explicitly configured. There is no Windows agent or Windows video profile; an arrival from Windows is rejected. An unused slot has no meaning. No receiver, key or endpoint is ever bound by this package.

The integration point is a *fresh observed keyboard arrival*, not a physical key interception, an HTTP acknowledgement, a `want` message, or an edge gesture. The native Linux v1.1 bus sends `kb_arrived`, `host`, `kb_channel`, `mouse_channel` plus optional fields such as `mouse_online`, `monitor_input` and `monitor_confirmed`; the bus adds `seq` and `ts` and supplies `boot` separately. The native Mac v1.1 arrival sends `kb_arrived`, `host`, `kb_channel`, `mouse_channel` and `mouse_present`; its transport may add agent/name but **does not** provide a native monotonic event sequence/boot/timestamp. Those private and video fields are not copied to state. An unknown/absent or conflicting channel is refused. Do not attach the legacy clients: they still have their own video paths and fallback mappings.

**Preview envelope:** use `dualdesk --config private.json window mac SESSION` *before* the synthetic arrival. The response contains a single-use window. At observation time a trusted origin bridge must provide its boot/session, increasing sequence, and observation time; never timestamp an old queued event as new. Feed a single JSON object to `dualdesk --config private.json event` on stdin: `{ "window": "…", "boot": "…", "seq": 1, "ts": 0, "event": {…} }`. `ts` in this schema illustration must be replaced with actual Unix seconds from the observation; Linux's native `seq`/`ts`, when present, must agree. See [the runnable replay](../tools/replay.py) for both directions. A clock mismatch or future timestamp blocks; do not compensate by extending the window. Five seconds, monotonic + wall time, coordinator boot, revision, source session, exact channel map and sequence all gate acceptance. A later window, mode change or coordinator reboot invalidates the old one. A duplicate returns no new movement. A new preflight is not permission to replay an old event. This authenticates an operator's simulated request, **not** a physical keyboard.

## Capabilities

| Path | Linux | macOS | Evidence |
|---|---|---|---|
| Plan, simulate, status, hook, restricted RPC | Offline CLI | Same offline CLI | Local Linux checks and the [CI runner matrix](https://github.com/lomartins/dualdesk-kvm/actions/workflows/test.yml); no physical desk or end-to-end private SSH test |
| Physical input observation | DisplayPort DRM + unique direct AUX child + `ddcutil --brief` | No DDC backend | Linux identity/runner fixtures; no physical GET in this release test |
| Physical external layout observation | Not shipped | CoreGraphics online list, active/asleep/pixel size | Synthetic inventory; native framework needs authorized on-device validation |
| Physical DDC SET, layout attach/detach, internal display actions, HID writes | No | No | No writer backend or bypass; `apply` blocked |
| Deskflow, cursor edges, Open LogitechFlow edge | Not integrated | Not integrated | Independent projects, not production dependencies |
| Windows agent, GUI, background binding | No | No | CLI preview only |

For a **separately approved** local Linux observation, `probe-input --edid-sha256 DIGEST --consent-read` checks a private SHA-256 of the complete, checksummed EDID; requires one external DP identity, resolves its unique direct AUX child, runs one targeted VCP `0x60` GET, and rechecks the route. No cache, fixed bus, generic selector or SET fallback in the adapter. Even a GET can visibly blink. Unexpected output or HPD change blocks. A code is not a computer name: correlate that panel with its OSD; do not reuse another panel’s map. This observer is not a write-safe hotplug exclusion mechanism.

**DDC path and alignment caveats (Linux only).** The observer resolves a DisplayPort connector under `/sys/class/drm` to a single direct AUX child and then runs `ddcutil`; it does not scan I²C buses, cache a bus number or fall back to another route. Whether a given GPU/driver/dock exposes that DRM-to-AUX layout (and whether DDC passes through adapters or MST hubs) is **not verified** here; no GPU vendor, including Intel, is promised. If the path is absent or ambiguous, the probe blocks. The sysfs fixtures are synthetic and show only the expected shape; align them with your own machine by reading, never by copying another desk's numbers. Panel-to-input maps are per panel and are not shipped.

For a separately approved local Mac observation, `probe-layout --display-sha256 DIGEST --consent-read` requires the SHA-256 of the three nonzero CoreGraphics vendor, model and serial numbers encoded as unsigned 32-bit big-endian values in that order. It matches one external display and checks the online inventory twice. No name matching, detach or restore. If enrollment has not independently identified the physical panel, skip the probe. Neither observer sets a profile or certifies image, geometry, mirroring, internal-screen invariance or rollback. No automatic enrollment or new permissions.

## Failure and recovery

To rehearse two faults, use an empty, private directory **per drill**. Both drills intentionally return exit code 2. `status` then returns the exact durable receipt; neither drill is exposed over SSH.

```sh
root=$(mktemp -d)
dualdesk --state-dir "$root/lost" rehearse-failure lost-ack   # rolled-back
dualdesk --state-dir "$root/lost" status
dualdesk --state-dir "$root/plug" rehearse-failure hotplug    # recovery-required
dualdesk --state-dir "$root/plug" status
```

- `planned`: request only. `simulated-verified`: complete model readback. `observed-input` / `observed-layout`: a single observation, **not** a profile. `blocked` (exit 2): no authorization to proceed. `status` returns 0 when a ledger was read, even if it reports a fenced state.
- Each model transition prepares one target layout, selects and reads back that panel’s input, then removes it from the losing layout. Unchanged actions are skipped. Check the entire expected snapshot before and after each action. Only then start the next panel; move peripherals last in a total profile. A real executor would need independent image/layout proof beyond the model.
- On failure, the model checks the generation and the exact observed state before reversing verified differences in reverse order. `rolled-back` means the original model snapshot was recovered, **not** that the requested mode succeeded. A changed generation, unexpected drift, failed compensation or process death yields `recovery-required`. A durable pending marker is written before mutation; no automatic resume. Neither failure reports an active mode. No parallel writes: two graphics adapters do not prove independent compositor transactions, recoverable routes or stable peer sessions.
- If busy, wait for the owner; never unlink the lock file. If fenced or invalid, preserve the owner-only ledger untouched. Start a **new synthetic session** using `dualdesk --state-dir "$NEW_PRIVATE_DIR" simulate split`. This cannot fix a physical desk. If a manual hardware experiment outside this software ever loses the image, stop, use the physical OSD and independent local peripherals, restore the known baseline and verify both external layouts plus the built-in display. Do not issue blind GET/SET loops, reset pairings or restart live services.
