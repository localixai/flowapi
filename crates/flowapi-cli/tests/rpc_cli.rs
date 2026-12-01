//! `flowapi rpc` as the command runs it: the mini protocol of `flowapi-rpc-ts` and its extension
//! written as the module that crate keeps for them (the runtime its `src/runtime/`); the base
//! named two ways is one document; `--as client` writes the module kept for the client alone; an
//! extension that names a side the base has not, or `--as` a side it has not, is an error that
//! writes nothing; a missing `-o` is a usage error.
#![expect(
    clippy::expect_used,
    reason = "a test that cannot set itself up fails by panicking"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn crate_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../flowapi-rpc-ts")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("mini")).expect("a scratch directory");
    for f in ["base.json", "ext.json"] {
        let from = crate_dir().join("tests/cases/mini").join(f);
        std::fs::copy(from, dir.join("mini").join(f)).expect("copied");
    }
    dir
}

fn flowapi(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_flowapi"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the command runs")
}

#[test]
fn writes_the_module_flowapi_rpc_ts_keeps() {
    let dir = scratch("rpc_mini");
    let out = flowapi(
        &dir,
        &[
            "rpc",
            "./mini/base.json",
            "--extend",
            "mini/ext.json",
            "-o",
            "out",
        ],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    for f in ["types.ts", "protocol.ts", "decoders.ts", "index.ts"] {
        let kept = crate_dir().join("tests/out/mini").join(f);
        let kept = std::fs::read_to_string(kept).expect("kept");
        let written = std::fs::read_to_string(dir.join("out").join(f)).expect("written");
        assert_eq!(written, kept, "{f}");
    }
    for f in [
        "decode.ts",
        "errors.ts",
        "inbound.ts",
        "peer.ts",
        "queue.ts",
        "types.ts",
    ] {
        let runtime = std::fs::read_to_string(crate_dir().join("src/runtime").join(f));
        let written = std::fs::read_to_string(dir.join("out/runtime").join(f));
        assert_eq!(written.ok(), runtime.ok(), "runtime/{f}");
    }
}

#[test]
fn as_a_side_writes_the_module_kept_for_it() {
    let dir = scratch("rpc_mini_client");
    let args = [
        "rpc",
        "mini/base.json",
        "--extend",
        "mini/ext.json",
        "-o",
        "out",
        "--as",
        "client",
    ];
    let out = flowapi(&dir, &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    for f in ["types.ts", "protocol.ts", "decoders.ts", "index.ts"] {
        let kept = crate_dir().join("tests/out/mini-client").join(f);
        let kept = std::fs::read_to_string(kept).expect("kept");
        let written = std::fs::read_to_string(dir.join("out").join(f)).expect("written");
        assert_eq!(written, kept, "{f}");
    }
    let out = flowapi(
        &dir,
        &["rpc", "mini/base.json", "-o", "none", "--as", "robot"],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("error[rpc.ts.side]"), "{stderr}");
    assert!(!dir.join("none").exists(), "nothing written");
}

#[test]
fn an_error_writes_nothing() {
    let dir = scratch("rpc_error");
    let ext = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
      "x-methods": {"robot": {"beep": {"notification": "#/$defs/Beep"}}},
      "$defs": {"Beep": {"type": "object"}}}"##;
    std::fs::write(dir.join("mini/robot.json"), ext).expect("written");
    let out = flowapi(
        &dir,
        &[
            "rpc",
            "mini/base.json",
            "--extend",
            "mini/robot.json",
            "-o",
            "out",
        ],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("error[rpc.side]"), "{stderr}");
    assert!(stderr.contains("mini/robot.json:2:"), "{stderr}");
    assert!(!dir.join("out").exists(), "nothing written");
}

#[test]
fn a_directory_is_needed() {
    let dir = scratch("rpc_usage");
    let out = flowapi(&dir, &["rpc", "mini/base.json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("`rpc` needs `-o <dir>`"));
}
