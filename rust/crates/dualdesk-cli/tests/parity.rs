//! Equivalência de JSON com a implementação Python da mesma worktree: os
//! mesmos comandos, em diretórios de estado novos, devem imprimir o mesmo
//! JSON (formato de estado estável). Pula se python3 não existir.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn run(python: bool, state: &Path, args: &[&str]) -> (i32, Value) {
    let mut c = if python {
        let mut c = Command::new("python3");
        c.args(["-B", "-m", "dualdesk"]).current_dir(root());
        c
    } else {
        Command::new(env!("CARGO_BIN_EXE_dualdesk"))
    };
    c.arg("--state-dir")
        .arg(state)
        .args(args)
        .env_remove("SSH_ORIGINAL_COMMAND");
    let o = c.output().unwrap();
    let text = String::from_utf8(o.stdout).unwrap();
    (
        o.status.code().unwrap_or(-1),
        serde_json::from_str(&text).unwrap_or_else(|_| panic!("{text:?}")),
    )
}

#[test]
fn rust_and_python_print_the_same_state_json() {
    if Command::new("python3").arg("-V").output().is_err()
        || !root().join("dualdesk/__main__.py").exists()
    {
        eprintln!("skip: python3 or Python package missing");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let scripts: Vec<Vec<Vec<&str>>> = vec![
        vec![
            vec![],
            vec!["plan", "all-mac"],
            vec!["plan", "split"],
            vec!["apply", "all-linux"],
            vec!["status"],
        ],
        vec![
            vec!["simulate", "split"],
            vec!["status"],
            vec!["simulate", "all-mac"],
            vec!["simulate", "all-linux"],
            vec!["status"],
        ],
        vec![
            vec!["rehearse-failure", "lost-ack"],
            vec!["status"],
            vec!["simulate", "split"],
        ],
        vec![vec!["rehearse-failure", "hotplug"], vec!["status"]],
    ];
    let mut compared = 0;
    for (i, script) in scripts.iter().enumerate() {
        let (py, rs) = (
            t.path().join(format!("py{i}")),
            t.path().join(format!("rs{i}")),
        );
        for args in script {
            let a = run(true, &py, args);
            let b = run(false, &rs, args);
            assert_eq!(a, b, "{args:?}");
            compared += 1;
        }
    }
    assert_eq!(compared, 15);
}
