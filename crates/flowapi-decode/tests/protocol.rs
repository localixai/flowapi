//! A protocol's decoders against the ones kept: `tests/protocols/tolerance.json` (each tolerance
//! rule as ACP v2 writes it) kept beside it as `.ts` (`FLOWAPI_BLESS=1` writes it anew; a change
//! is read like a change to code). ACP v2 itself (flowapi-rpc's copy) is printed and every rule
//! it writes found in the output by its marker; flowapi-rpc-ts keeps its printed module.
//!
//! Each run also writes the module (the decoders, the types the TypeScript target prints for the
//! same program, the decoder types of the runtime) into the target's temporary folder, where
//! `tests/decode.mjs` type-checks it and runs the rules' tests.
#![expect(
    clippy::expect_used,
    reason = "a test datum that cannot be read fails the test by panicking"
)]

use flowapi::id::DocId;
use flowapi::{Documents, Target};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The decoders and the types of a protocol, with every diagnostic as a comment after them.
fn generate(text: &str) -> (String, String) {
    let mut docs = Documents::new();
    docs.add("https://example.com/protocol.json", text)
        .expect("JSON");
    let (protocol, read) = flowapi_rpc::read(&docs, &[DocId::FIRST]);
    let target = flowapi_ts::TypeScript::new("types.ts");
    let (typed, built) = flowapi_rpc::program(&docs, &protocol, &target);
    let typed = typed.expect("the protocol's types");
    let types = target
        .emit(typed.program())
        .files
        .into_iter()
        .map(|f| f.text)
        .collect();
    let (decoders, diags) = flowapi_decode::protocol(&docs, &protocol, &typed, None);
    let mut decoders = decoders.unwrap_or_default();
    for d in read.all().iter().chain(built.all()).chain(diags.all()) {
        let _ = writeln!(decoders, "// {d}");
    }
    (decoders, types)
}

/// The kept text, or the text written as it when blessing.
fn keep(path: &Path, text: &str) {
    if std::env::var_os("FLOWAPI_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, text).expect("written");
        return;
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        kept == text,
        "{} differs from what is printed now; FLOWAPI_BLESS=1 writes it anew",
        path.display()
    );
}

/// The module in the target's temporary folder, for tests/decode.mjs.
fn write_module(name: &str, decoders: &str, types: &str) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("flowapi-decode");
    let dir = root.join(name);
    std::fs::create_dir_all(dir.join("runtime")).expect("the folder");
    // Node reads the modules as ES modules without guessing.
    std::fs::write(root.join("package.json"), "{ \"type\": \"module\" }\n").expect("written");
    std::fs::write(dir.join(flowapi_decode::FILE), decoders).expect("written");
    std::fs::write(dir.join("types.ts"), types).expect("written");
    let shape = crate_dir().join("../flowapi-rpc-ts/src/runtime/decode.ts");
    std::fs::copy(shape, dir.join("runtime/decode.ts")).expect("the runtime's decoder types");
}

/// The rules `marker` names in `text`, each counted once per schema place its function stands
/// for: a function merged from equal schemas says how many in its comment (`, and <n> more`).
fn count(text: &str, marker: &str) -> usize {
    let marker = format!("// {marker}");
    text.split("\n/** #")
        .map(|f| {
            let head = f.lines().next().unwrap_or_default();
            let more = head
                .rsplit_once(", and ")
                .and_then(|(_, n)| n.strip_suffix(" more */"))
                .map_or(0, |n| n.parse::<usize>().expect("a count"));
            f.matches(&marker).count() * (1 + more)
        })
        .sum()
}

#[test]
fn tolerance_is_kept() {
    let dir = crate_dir().join("tests/protocols");
    let text = std::fs::read_to_string(dir.join("tolerance.json")).expect("the case");
    let (decoders, types) = generate(&text);
    assert!(!decoders.contains("\n// "), "no diagnostic: {decoders}");
    keep(&dir.join("tolerance.ts"), &decoders);
    write_module("tolerance", &decoders, &types);
    assert_eq!(count(&decoders, "x-deserialize-default-on-error"), 5);
    assert_eq!(count(&decoders, "x-deserialize-skip-invalid-items"), 3);
    assert_eq!(count(&decoders, "x-deserialize-default-on-null"), 1);
}

#[test]
fn acp_v2_holds_every_rule() {
    let path = crate_dir().join("../flowapi-rpc/tests/data/acp/v2.unstable.json");
    let text = std::fs::read_to_string(path).expect("ACP v2");
    let (decoders, types) = generate(&text);
    let errors: Vec<&str> = decoders
        .lines()
        .filter(|l| l.starts_with("// error"))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    write_module("acp", &decoders, &types);
    // flowapi-rpc's count of the rules ACP v2 writes (tests/acp.rs there): each is printed once,
    // in its own function or in the one its equal schemas were merged into.
    assert_eq!(count(&decoders, "x-deserialize-default-on-error"), 368);
    assert_eq!(count(&decoders, "x-deserialize-skip-invalid-items"), 31);
    assert_eq!(count(&decoders, "x-deserialize-default-on-null"), 16);
}
