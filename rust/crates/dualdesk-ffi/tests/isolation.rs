//! Source scan: dualdesk-ffi exports a C ABI but never reaches hardware.
//! Its `extern "C"` items are exports (`#[no_mangle] pub unsafe extern "C"
//! fn dd_*`), never import blocks, and it links neither the HID transport
//! nor the HID++ codec.

use std::fs;
use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in fs::read_dir(manifest_dir().join("src")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            // Code only: comments may name what the code must not do.
            let code: String = fs::read_to_string(&p)
                .unwrap()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .map(|l| format!("{l}\n"))
                .collect();
            out.push((name, code));
        }
    }
    out.sort();
    out
}

#[test]
fn no_device_or_process_access_in_sources() {
    const FORBIDDEN: [&str; 12] = [
        "/dev/",
        "IOHID",
        "IOKit",
        "hidraw",
        "rustix",
        "OFlags",
        "flock(",
        "std::process",
        "std::net",
        "Command::",
        "dualdesk_transport",
        "dualdesk_hidpp",
    ];
    let files = sources();
    assert!(files.len() >= 2);
    for (name, text) in &files {
        for t in FORBIDDEN {
            assert!(!text.contains(t), "src/{name} contains {t:?}");
        }
    }
}

#[test]
fn extern_c_only_exports_dd_functions_from_abi_rs() {
    for (name, text) in sources() {
        let n = text.matches("extern \"C\"").count();
        if name != "abi.rs" {
            assert_eq!(n, 0, "src/{name} must not use extern \"C\"");
            continue;
        }
        assert!(!text.contains("extern \"C\" {"), "no foreign import blocks");
        let exports = text.matches("pub unsafe extern \"C\" fn dd_").count();
        assert_eq!(n, 3, "abi.rs: three exports, nothing else");
        assert_eq!(exports, 3);
        assert_eq!(text.matches("#[no_mangle]").count(), 3);
    }
}

#[test]
fn links_only_the_core() {
    let manifest: String = fs::read_to_string(manifest_dir().join("Cargo.toml"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect();
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|s| s.split("\n[").next())
        .expect("[dependencies] section");
    for forbidden in [
        "dualdesk-transport",
        "dualdesk-hidpp",
        "dualdesk-cli",
        "rustix",
        "libc",
    ] {
        assert!(
            !deps.contains(forbidden),
            "dualdesk-ffi must not depend on {forbidden}"
        );
    }
    assert!(deps.contains("dualdesk-core"));
}
