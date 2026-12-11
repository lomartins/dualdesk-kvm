//! 1:1 port of the former tests/test_hypr.py (edge, 60533b1, SPEC §5). Fake compositor
//! on a temporary Unix socket; no real Hyprland is queried.

use dualdesk_core::hypr::{socket_path, Hypr};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct FakeHyprland {
    path: PathBuf,
    requests: Arc<Mutex<Vec<String>>>,
}

impl FakeHyprland {
    fn start(dir: &Path, replies: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static) -> Self {
        let path = dir.join(".socket.sock");
        let srv = UnixListener::bind(&path).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for conn in srv.incoming() {
                let Ok(mut conn) = conn else { return };
                let mut buf = [0u8; 4096];
                let n = conn.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                log.lock().unwrap().push(req.clone());
                match replies(&req) {
                    Some(body) => {
                        let _ = conn.write_all(&body);
                    }
                    None => std::thread::sleep(Duration::from_secs(2)),
                }
            }
        });
        FakeHyprland { path, requests }
    }
}

#[test]
fn only_read_only_json_queries_are_sent() {
    let tmp = tempfile::tempdir().unwrap();
    let mons = json!([{"name": "SYN-R", "x": 0}]);
    let body = mons.to_string().into_bytes();
    let f = FakeHyprland::start(tmp.path(), move |req| match req {
        "j/cursorpos" => Some(br#"{"x": 3839, "y": 500}"#.to_vec()),
        "j/monitors" => Some(body.clone()),
        _ => Some(b"unexpected".to_vec()),
    });
    let h = Hypr::new(&f.path);
    assert_eq!(h.cursor().unwrap(), (3839, 500));
    assert_eq!(h.monitors().unwrap(), mons);
    assert!(h.query("dispatch").is_err());
    assert!(h.query("keyword").is_err());
    assert_eq!(*f.requests.lock().unwrap(), ["j/cursorpos", "j/monitors"]);
}

#[test]
fn bad_replies_fail_closed() {
    let tmp = tempfile::tempdir().unwrap();
    let bodies: Vec<Vec<u8>> = vec![
        b"not json".to_vec(),
        br#"{"x": "1", "y": 2}"#.to_vec(),
        br#"{"x": 1}"#.to_vec(),
        br#"{"x": 1, "y": 2, "x": 3}"#.to_vec(),
        br#"{"x": NaN, "y": 2}"#.to_vec(),
        b"".to_vec(),
        vec![b'['; 70000],
    ];
    for (i, body) in bodies.into_iter().enumerate() {
        let d = tmp.path().join(i.to_string());
        std::fs::create_dir(&d).unwrap();
        let b = body.clone();
        let f = FakeHyprland::start(&d, move |_| Some(b.clone()));
        assert!(
            Hypr::new(&f.path).cursor().is_err(),
            "{:?}",
            String::from_utf8_lossy(&body[..body.len().min(20)])
        );
    }
}

#[test]
fn silent_compositor_times_out() {
    let tmp = tempfile::tempdir().unwrap();
    let f = FakeHyprland::start(tmp.path(), |_| None);
    let start = std::time::Instant::now();
    assert!(Hypr::with_timeout(&f.path, Duration::from_millis(200))
        .cursor()
        .is_err());
    assert!(start.elapsed() < Duration::from_millis(1500));
}

#[test]
fn socket_path_validation() {
    let tmp = tempfile::tempdir().unwrap();
    let sig = "abc_123";
    let run = tmp.path().join("run");
    std::fs::create_dir_all(run.join("hypr").join(sig)).unwrap();
    let env = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let run_s = run.to_str().unwrap();
    let good = env(&[
        ("XDG_RUNTIME_DIR", run_s),
        ("HYPRLAND_INSTANCE_SIGNATURE", sig),
    ]);
    assert!(socket_path(&good, None).is_err(), "missing");
    let sock = run.join("hypr").join(sig).join(".socket.sock");
    std::fs::write(&sock, "").unwrap();
    assert!(
        socket_path(&good, None).is_err(),
        "regular file, not a socket"
    );
    std::fs::remove_file(&sock).unwrap();
    let _s = UnixListener::bind(&sock).unwrap();
    assert_eq!(socket_path(&good, None).unwrap(), sock);
    let me = rustix_uid();
    assert!(socket_path(&good, Some(me + 1)).is_err(), "foreign owner");
    for bad in [
        env(&[
            ("XDG_RUNTIME_DIR", run_s),
            ("HYPRLAND_INSTANCE_SIGNATURE", "../x"),
        ]),
        env(&[
            ("XDG_RUNTIME_DIR", "relative"),
            ("HYPRLAND_INSTANCE_SIGNATURE", sig),
        ]),
        env(&[("XDG_RUNTIME_DIR", run_s)]),
    ] {
        assert!(socket_path(&bad, None).is_err(), "{bad:?}");
    }
}

fn rustix_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    let tmp = tempfile::tempfile().unwrap();
    tmp.metadata().unwrap().uid()
}
