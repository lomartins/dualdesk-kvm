//! Varredura de fontes: só `dualdesk-transport` toca nós de dispositivo e o
//! `dualdesk-hidpp` continua codec puro (sem dependência de SO nem do transporte).

use std::fs;
use std::path::{Path, PathBuf};

/// Tokens de acesso a dispositivo HID (Linux e macOS).
const DEVICE_TOKENS: [&str; 8] = [
    "/dev/hidraw",
    "IOHIDDevice",
    "IOHIDManager",
    "extern \"C\"",
    "rustix::fs::open",
    "OFlags::RDWR",
    "flock(",
    "FlockOperation",
];

/// Mesmo conjunto do teste de isolamento do próprio hidpp, mais o transporte.
const HIDPP_FORBIDDEN: [&str; 12] = [
    "/dev/",
    "std::fs",
    "File::",
    "OpenOptions",
    "std::net",
    "std::process",
    "unsafe {",
    "unsafe fn",
    "rustix",
    "dualdesk_transport",
    "extern \"C\"",
    "IOHID",
];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn hits(tokens: &[&str], only_src: bool) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for c in fs::read_dir(crates()).unwrap() {
        let c = c.unwrap().path();
        rust_sources(&c.join("src"), &mut files);
        if !only_src && c.join("tests").is_dir() {
            rust_sources(&c.join("tests"), &mut files);
        }
    }
    let mut out = Vec::new();
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        let rel = f.strip_prefix(crates()).unwrap().display().to_string();
        for t in tokens {
            if text.contains(t) {
                out.push((rel.clone(), (*t).to_string()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn only_the_transport_crate_sources_touch_hid_devices() {
    let all = hits(&DEVICE_TOKENS, true);
    let outside: Vec<_> = all
        .iter()
        .filter(|(f, _)| !f.starts_with("dualdesk-transport/src/"))
        // dualdesk-ffi/src/abi.rs declares the C ABI *exports* of the menu
        // bar app (#[no_mangle] pub unsafe extern "C" fn dd_*), not imports;
        // its own tests/isolation.rs forbids device access. Only this file
        // and only this token are exempt.
        .filter(|(f, t)| !(f == "dualdesk-ffi/src/abi.rs" && t == "extern \"C\""))
        .collect();
    assert!(
        outside.is_empty(),
        "acesso a dispositivo fora do transporte: {outside:?}"
    );
    assert!(
        all.iter()
            .any(|(f, t)| f.ends_with("hidraw.rs") && t == "OFlags::RDWR"),
        "a varredura precisa enxergar o open real do hidraw: {all:?}"
    );
    assert!(all.iter().any(|(f, _)| f.ends_with("macos.rs")));
}

#[test]
fn discovery_never_opens_device_nodes() {
    let src = fs::read_to_string(crates().join("dualdesk-transport/src/discovery.rs")).unwrap();
    for t in [
        "rustix",
        "OFlags",
        "OpenOptions",
        "write(",
        "dev_root.join(&name)).open",
    ] {
        assert!(!src.contains(t), "discovery.rs contém {t:?}");
    }
}

#[test]
fn hidpp_stays_a_pure_codec() {
    let mut files = Vec::new();
    rust_sources(&crates().join("dualdesk-hidpp/src"), &mut files);
    assert!(!files.is_empty());
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        for t in HIDPP_FORBIDDEN {
            assert!(!text.contains(t), "{} contém {t:?}", f.display());
        }
    }
    let manifest = fs::read_to_string(crates().join("dualdesk-hidpp/Cargo.toml")).unwrap();
    for dep in ["rustix", "dualdesk-transport", "libc", "nix"] {
        assert!(!manifest.contains(dep), "dualdesk-hidpp depende de {dep}");
    }
}

#[test]
fn only_the_cli_depends_on_the_transport() {
    for c in fs::read_dir(crates()).unwrap() {
        let c = c.unwrap().path();
        let name = c.file_name().unwrap().to_string_lossy().into_owned();
        let manifest = fs::read_to_string(c.join("Cargo.toml")).unwrap();
        let depends = manifest.contains("dualdesk-transport = ");
        assert_eq!(
            depends,
            name == "dualdesk-cli",
            "{name}: dependência do transporte"
        );
    }
}
