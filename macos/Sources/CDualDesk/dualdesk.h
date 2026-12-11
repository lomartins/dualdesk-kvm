/*
 * dualdesk.h: C ABI of the dualdesk-ffi static library (libdualdesk_ffi.a).
 *
 * Hand-written; the source of truth is rust/crates/dualdesk-ffi/src/abi.rs.
 * A copy lives in macos/Sources/CDualDesk/dualdesk.h; `cargo test -p
 * dualdesk-ffi` fails if the two differ or if the declared symbols drift.
 *
 * Every function returns a UTF-8 JSON object owned by Rust. Release it with
 * dd_free_string exactly once. On any failure the JSON is
 *   {"status":"blocked","hardware_confirmed":false,"reason":"..."}
 * A NULL return only means the JSON could not be encoded at all.
 * Nothing in this library touches hardware, and there is no apply.
 * Thread-safe: no global state; the ledger has its own file lock.
 */
#ifndef DUALDESK_H
#define DUALDESK_H

#ifdef __cplusplus
extern "C" {
#endif

/* Ledger status, same JSON as `dualdesk status`. state_dir: NULL for the
 * default ($XDG_STATE_HOME or ~/.local/state)/dualdesk-kvm, else an absolute
 * path. Creates the owner-only directory if missing, like the CLI. */
char *_Nullable dd_status_json(const char *_Nullable state_dir);

/* Plan for mode "all-linux", "all-mac" or "split", same JSON as
 * `dualdesk plan <mode>`. Pure, no I/O. */
char *_Nullable dd_plan_json(const char *_Nullable mode);

/* Releases a string returned above. NULL is a no-op. */
void dd_free_string(char *_Nullable s);

#ifdef __cplusplus
}
#endif

#endif /* DUALDESK_H */
