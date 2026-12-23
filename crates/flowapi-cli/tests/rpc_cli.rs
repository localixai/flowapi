//! `flowapi rpc` as the command runs it: the mini protocol of `flowapi-rpc-ts` and its extension
//! written as the module that crate keeps for them (the runtime its `src/runtime/`), and with
//! `--target rust` as `flowapi-rpc-rust`'s; the base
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

#[test]
fn a_rust_module_is_the_one_flowapi_rpc_rust_keeps() {
    let dir = scratch("rpc_mini_rust");
    let args = [
        "rpc",
        "mini/base.json",
        "--extend",
        "mini/ext.json",
        "-o",
        "out",
        "--target",
        "rust",
    ];
    let out = flowapi(&dir, &args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../flowapi-rpc-rust/tests/out/mini");
    for f in [
        "mod.rs",
        "protocol.rs",
        "types.rs",
        "rpc.rs",
        "rpc/direct.rs",
        "rpc/error.rs",
        "rpc/event.rs",
        "rpc/known.rs",
        "rpc/peer.rs",
        "rpc/side.rs",
        "rpc/wire.rs",
    ] {
        let kept = std::fs::read_to_string(kept.join(f)).expect("kept");
        let written = std::fs::read_to_string(dir.join("out").join(f)).expect("written");
        // The runtime is kept as its source, which says of itself no more than what it is.
        let kept = if f.starts_with("rpc") {
            format!(
                "// Generated by flowapi from a JSON-RPC protocol. Do not edit: generate again.\n\n{kept}"
            )
        } else {
            kept
        };
        assert_eq!(written, kept, "{f}");
    }
    let written = std::fs::read_dir(dir.join("out/rpc")).expect("the peer");
    assert_eq!(written.count(), 7, "no file but the ones above");
    let out = flowapi(&dir, &[&args[..], &["--as", "client"]].concat());
    assert_eq!(out.status.code(), Some(2));
}

/// A program that names a few methods has them, what they send, and nothing of the others; the names
/// are those of the whole.
#[test]
fn a_rust_module_may_be_of_some_methods_alone() {
    let dir = scratch("rpc_mini_rust_only");
    let run = |more: &[&str]| {
        let args = [
            "rpc",
            "mini/base.json",
            "--extend",
            "mini/ext.json",
            "-o",
            "out",
        ];
        flowapi(&dir, &[&args[..], more].concat())
    };
    let only = ["--only", "math/add", "--only", "log/line"];
    let out = run(&[&["--target", "rust"], &only[..]].concat());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    let read = |f: &str| std::fs::read_to_string(dir.join("out").join(f)).expect("written");
    let protocol = read("protocol.rs");
    for there in ["\"math/add\"", "\"log/line\"", "$/cancel_request"] {
        assert!(protocol.contains(there), "{there}");
    }
    assert!(!protocol.contains("math/stats"));
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../flowapi-rpc-rust/tests/out/mini");
    let whole = std::fs::read_to_string(kept.join("types.rs")).expect("kept");
    let types = read("types.rs");
    let named = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|l| l.starts_with("pub "));
        lines.map(str::to_owned).collect()
    };
    let (some, all) = (named(&types), named(&whole));
    assert!(some.iter().any(|l| l == "pub struct AddParams {"));
    assert!(some.iter().all(|l| all.contains(l)), "{some:#?}");
    assert!(some.len() < all.len());

    let out = run(&["--target", "rust", "--only", "math/sub"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr.contains("no method `math/sub`"), "{stderr}");
    assert_eq!(run(&only).status.code(), Some(2), "TypeScript has no part");
}
