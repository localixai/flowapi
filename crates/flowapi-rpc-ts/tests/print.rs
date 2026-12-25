//! The TypeScript printed for each protocol, kept in `tests/out/<case>/` beside what reading it
//! found (`diagnostics.txt`); the runtime's files (`runtime/`) are the crate's own `src/runtime/`
//! and are not kept again. `FLOWAPI_BLESS=1 cargo test -p flowapi-rpc-ts --test print` writes them
//! anew; a change to one is read in review like code. `tests/tsc.mjs` type-checks the kept files,
//! holds the compile-fail cases of `tests/compile/` to their errors, and runs the peer.
//!
//! acp: ACP v2 (`flowapi-rpc`'s `tests/data/acp/v2.unstable.json`), whole: four sides' tables,
//! its cancellation and its code, its routing unions left out.
//! mini (`tests/cases/mini/`): a small protocol and an extension over it: params that may be left
//! out, a deprecated and an unstable method, a routing union one type refers to and one none
//! does, `_meta` keys on carriers of both documents, error codes with and without `data`, ACP's
//! cancellation with the code its error object lists.
//! mini-client: the same protocol written for its `client` side alone (`--as client`): the
//! decoders of what a client receives, the constructors of a client's peer.
#![expect(
    clippy::expect_used,
    reason = "a fixture that cannot be read fails the test by panicking"
)]

use flowapi::Documents;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The documents of the mini case, the base first.
const MINI: &[(&str, &str)] = &[
    ("mini/base.json", "tests/cases/mini/base.json"),
    ("mini/ext.json", "tests/cases/mini/ext.json"),
];

/// A case's documents, the base first, each with the URI it is read under and its path from the
/// crate.
type Docs = &'static [(&'static str, &'static str)];

/// Each case: its name, the role it is written for, and its documents.
const CASES: &[(&str, Option<&str>, Docs)] = &[
    (
        "acp",
        None,
        &[(
            "acp/v2.unstable.json",
            "../flowapi-rpc/tests/data/acp/v2.unstable.json",
        )],
    ),
    ("mini", None, MINI),
    ("mini-client", Some("client"), MINI),
];

/// The files and the findings of a case's documents, as the command prints them.
fn generate(texts: &[(String, String)], role: Option<&str>) -> (Vec<flowapi::File>, String) {
    let mut docs = Documents::new();
    let layers: Vec<_> = texts
        .iter()
        .map(|(uri, text)| docs.add(uri.as_str(), text).expect("JSON"))
        .collect();
    let (protocol, mut diags) = flowapi_rpc::read(&docs, &layers);
    let (files, found) = flowapi_rpc_ts::generate(&docs, &protocol, role);
    diags.extend(found);
    let mut text = String::new();
    for d in diags.all() {
        let _ = writeln!(text, "{d}\n  at {}", docs.describe(d.at));
    }
    (files.expect("no error"), text)
}

fn read(case: &[(&str, &str)]) -> Vec<(String, String)> {
    case.iter()
        .map(|(uri, path)| {
            let text = std::fs::read_to_string(root().join(path)).expect("the case");
            ((*uri).to_owned(), text)
        })
        .collect()
}

#[test]
fn protocols_print_as_kept() {
    let bless = std::env::var_os("FLOWAPI_BLESS").is_some();
    let mut changed = Vec::new();
    for (name, role, case) in CASES {
        let texts = read(case);
        let (files, found) = generate(&texts, *role);
        // G4: the same input prints the same bytes.
        assert_eq!(
            files,
            generate(&texts, *role).0,
            "{name} printed twice differs"
        );
        let runtime: Vec<&str> = files
            .iter()
            .filter_map(|f| f.path.strip_prefix("runtime/"))
            .collect();
        assert_eq!(
            runtime,
            [
                "decode.ts",
                "errors.ts",
                "inbound.ts",
                "peer.ts",
                "queue.ts",
                "types.ts"
            ],
            "every file of src/runtime/ is printed, in order"
        );
        let dir = root().join("tests/out").join(name);
        let mut kept = vec![(dir.join("diagnostics.txt"), found)];
        for f in files.iter().filter(|f| !f.path.starts_with("runtime/")) {
            kept.push((dir.join(&f.path), f.text.clone()));
        }
        for (path, text) in kept {
            if bless {
                std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
                std::fs::write(&path, &text).expect("written");
            } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                changed.push(path.display().to_string());
            }
        }
    }
    assert!(
        changed.is_empty(),
        "printed otherwise than kept: {changed:#?}"
    );
}

/// The runtime printed is the crate's `src/runtime/`, file for file.
#[test]
fn the_runtime_is_printed_as_written() {
    let (files, _) = generate(&read(MINI), None);
    for f in files.iter().filter(|f| f.path.starts_with("runtime/")) {
        let written = std::fs::read_to_string(root().join("src").join(&f.path)).expect("a file");
        assert_eq!(f.text, written, "{}", f.path);
    }
}

/// ACP's cancellation is the model's, as its reader set it, with ACP's code; a protocol with none
/// gives the peer none (it cancels locally and sends nothing) and lets the host name the code.
#[test]
fn the_cancellation_is_the_models() {
    let (files, _) = generate(&read(CASES[0].2), None);
    let module = &files
        .iter()
        .find(|f| f.path == "protocol.ts")
        .expect("protocol.ts")
        .text;
    assert!(
        module.contains(
            "export const protocol: ProtocolDescriptor = {\n  cancel: { method: \"$/cancel_request\", id: \"requestId\", code: -32800 },\n"
        ),
        "{module}"
    );
    let lone = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
      "x-methods": {"server": {"ping": {"request": "#/$defs/Ping", "result": "#/$defs/Ping"}}},
      "$defs": {"Ping": {"type": "object", "properties": {"n": {"type": "integer"}}, "required": ["n"]}}}"##;
    let (files, found) = generate(&[(String::from("lone.json"), lone.to_owned())], None);
    assert!(found.is_empty(), "{found}");
    let module = &files
        .iter()
        .find(|f| f.path == "protocol.ts")
        .expect("protocol.ts")
        .text;
    assert!(
        module.contains("export const protocol: ProtocolDescriptor = {\n  notifications: {\n    \"server\": [],\n  },\n};"),
        "{module}"
    );
    assert!(module.contains("  cancel: never;"), "{module}");
    assert!(!module.contains("cancelled?: never"), "{module}");
}

/// ACP v2 for its client alone: the decoders of what a client receives (an agent's
/// `session/update`, the result of `session/prompt`), none of what only an agent reads (the
/// params of `session/prompt`), and fewer bytes than for every side; a side ACP has not is an
/// error that prints nothing.
#[test]
fn a_role_keeps_what_it_receives() {
    let texts = read(CASES[0].2);
    let decoders = |role| {
        let (files, _) = generate(&texts, role);
        files
            .into_iter()
            .find(|f| f.path == "decoders.ts")
            .expect("decoders.ts")
            .text
    };
    let (every, client) = (decoders(None), decoders(Some("client")));
    for kept in ["decodeUpdateSessionNotification:", "decodePromptResponse:"] {
        assert!(client.contains(kept), "{kept}");
    }
    assert!(every.contains("decodePromptRequest:"));
    assert!(!client.contains("decodePromptRequest:"));
    assert!(client.len() < every.len());
    let mut docs = Documents::new();
    let layers: Vec<_> = texts
        .iter()
        .map(|(uri, text)| docs.add(uri.as_str(), text).expect("JSON"))
        .collect();
    let (protocol, _) = flowapi_rpc::read(&docs, &layers);
    let (files, found) = flowapi_rpc_ts::generate(&docs, &protocol, Some("robot"));
    assert!(files.is_none());
    assert!(found.has_errors(), "{found:?}");
}

/// A side receives the error responses of the requests it sends, so a role keeps the decoder of
/// every error code's `data`, and `ReceivedCarriers` names only the carriers it receives.
#[test]
fn a_role_decodes_error_data() {
    let texts = read(MINI);
    let file = |role, path: &str| {
        let (files, _) = generate(&texts, role);
        files
            .into_iter()
            .find(|f| f.path == path)
            .expect("file")
            .text
    };
    let decoders = file(Some("client"), "decoders.ts");
    assert!(decoders.contains("decodeLimit:"), "error data of -32001");
    let protocol = file(Some("client"), "protocol.ts");
    assert!(
        protocol
            .contains("ReceivedCarriers = Pick<MetaCarriers, \"ConfirmParams\" | \"AddResult\">;")
    );
    assert!(!protocol.contains("\"AddParams\" |"));
}

/// A side's name is the protocol's text: in a comment, none of it ends the comment, whichever side
/// the module is written for.
#[test]
fn a_sides_name_stays_in_its_comments() {
    let side = "agent*/ planted() /*{SIDE}{WHAT}";
    let protocol = format!(
        r##"{{"$schema": "https://json-schema.org/draft/2020-12/schema",
          "x-methods": {{"{side}": {{"ping": {{"request": "#/$defs/P", "result": "#/$defs/P"}}}}}},
          "$defs": {{"P": {{"type": "object"}}}}}}"##
    );
    for role in [None, Some(side)] {
        let (files, _) = generate(&[(String::from("p.json"), protocol.clone())], role);
        let module = &files
            .iter()
            .find(|f| f.path == "protocol.ts")
            .expect("protocol.ts")
            .text;
        assert!(
            module
                .contains("/** The requests the `agent*\\/ planted() /*{SIDE}{WHAT}` side handles"),
            "{module}"
        );
        // Outside a string, nothing ends a comment before the name's own code.
        let code = module.replace(&format!("\"{side}\""), "SIDE");
        assert!(!code.contains("*/ planted()"), "{code}");
        assert_eq!(
            code.contains("As extends SIDE,"),
            role.is_some(),
            "the side as the constructors take it: {code}"
        );
    }
}
