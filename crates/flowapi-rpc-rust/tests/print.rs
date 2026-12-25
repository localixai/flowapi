//! The Rust printed for each protocol, kept in `tests/out/<case>/` beside what reading it found
//! (`diagnostics.txt`), where the other tests here build it and run its peer; the runtime there (`rpc.rs`, `rpc/`) is
//! a link to the crate's own `src/runtime/`. `FLOWAPI_BLESS=1 cargo test -p flowapi-rpc-rust --test
//! print` writes them anew; a change to one is read in review like code.
//!
//! acp: ACP v2 (`flowapi-rpc`'s `tests/data/acp/v2.unstable.json`), whole. mini: the small protocol
//! and its extension that `flowapi-rpc-ts` prints too (its `tests/cases/mini/`). spec: the methods of
//! JSON-RPC 2.0's own examples (`tests/cases/spec.json`), which `tests/spec.rs` answers. odd: what
//! a protocol may write that ACP does not (`tests/cases/odd.json`).
#![expect(
    clippy::expect_used,
    reason = "a fixture that cannot be read fails the test by panicking"
)]

use flowapi::Documents;
use std::fmt::Write as _;
use std::path::Path;

/// Each case: its name and its documents, the base first, each with its URI and its path.
const CASES: &[(&str, &[(&str, &str)])] = &[
    (
        "acp",
        &[(
            "acp/v2.unstable.json",
            "../flowapi-rpc/tests/data/acp/v2.unstable.json",
        )],
    ),
    (
        "mini",
        &[
            (
                "mini/base.json",
                "../flowapi-rpc-ts/tests/cases/mini/base.json",
            ),
            (
                "mini/ext.json",
                "../flowapi-rpc-ts/tests/cases/mini/ext.json",
            ),
        ],
    ),
    ("spec", &[("spec.json", "tests/cases/spec.json")]),
    ("odd", &[("odd.json", "tests/cases/odd.json")]),
];

/// The files and the findings of a case, as the command prints them.
fn generate(texts: &[(&str, String)]) -> (Vec<flowapi::File>, String) {
    let mut docs = Documents::new();
    let layers: Vec<_> = texts
        .iter()
        .map(|(uri, text)| docs.add(*uri, text).expect("JSON"))
        .collect();
    let (protocol, mut diags) = flowapi_rpc::read(&docs, &layers);
    let (files, found) = flowapi_rpc_rust::generate(&docs, &protocol);
    diags.extend(found);
    let mut text = String::new();
    for d in diags.all() {
        let _ = writeln!(text, "{d}\n  at {}", docs.describe(d.at));
    }
    (files.expect("no error"), text)
}

#[test]
fn protocols_print_as_kept() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bless = std::env::var_os("FLOWAPI_BLESS").is_some();
    let mut changed = Vec::new();
    for (name, case) in CASES {
        let texts: Vec<_> = case
            .iter()
            .map(|(uri, path)| {
                let text = std::fs::read_to_string(root.join(path)).expect("the case");
                (*uri, text)
            })
            .collect();
        let (mut files, found) = generate(&texts);
        // G4: the same input prints the same bytes.
        assert_eq!(files, generate(&texts).0, "{name} printed twice differs");
        files.push(flowapi::File {
            path: String::from("diagnostics.txt"),
            text: found,
        });
        for file in files.iter().filter(|f| !f.path.starts_with("rpc")) {
            let kept = root.join("tests/out").join(name).join(&file.path);
            if bless {
                std::fs::write(&kept, &file.text).expect("a kept file");
            } else if std::fs::read_to_string(&kept).ok().as_ref() != Some(&file.text) {
                changed.push(kept.display().to_string());
            }
        }
    }
    assert!(
        changed.is_empty(),
        "printed otherwise than kept: {changed:#?}"
    );
}

/// A side's and a method's names are the protocol's text: a line break in one leaves no comment, so
/// the module has the items it has with a space there.
#[test]
fn a_name_stays_in_its_comments() {
    let module = |end: &str| {
        let name = |s: &str| format!("{s}{end}pub fn planted() {{}}{end}//");
        let protocol = serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "x-methods": { name("a"): {
                name("ask"): { "request": "#/$defs/P", "result": "#/$defs/P" },
                name("tell"): { "notification": "#/$defs/P" }
            } },
            "$defs": { "P": { "type": "object" } }
        })
        .to_string();
        let (files, _) = generate(&[("p.json", protocol)]);
        files
            .into_iter()
            .find(|f| f.path == "protocol.rs")
            .expect("protocol.rs")
            .text
    };
    let broken = module("\n");
    assert!(
        broken.contains("/// `ask pub fn planted() {} //`\n"),
        "{broken}"
    );
    // The same but for the names sent, in string literals.
    assert_eq!(broken.replace("\\n", " "), module(" "));
}
