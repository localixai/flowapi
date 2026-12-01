//! The decoders printed for each JSON Schema document in `tests/schemas/`, against the `.ts` kept
//! beside it. `FLOWAPI_BLESS=1 cargo test -p flowapi-decode --test schemas` writes them anew; a
//! change to one is read in review like a change to code.
#![expect(
    clippy::expect_used,
    reason = "a test datum that cannot be read fails the test by panicking"
)]

use flowapi::Documents;
use std::fmt::Write as _;
use std::path::PathBuf;

fn generate(uri: &str, text: &str) -> String {
    let mut docs = Documents::new();
    docs.add(uri, text).expect("JSON");
    let (named, _, _) = flowapi::spec::roots(&docs);
    let roots: Vec<flowapi_decode::Root> = named
        .into_iter()
        .map(|(name, schema)| flowapi_decode::Root {
            ty: Some(name.clone()),
            name,
            schema,
        })
        .collect();
    let (out, diags) = flowapi_decode::schemas(&docs, &roots, "./types.js");
    let mut text = out.unwrap_or_default();
    for d in diags.all() {
        let _ = writeln!(text, "// {d}");
    }
    text
}

#[test]
fn every_case_is_kept() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/schemas");
    let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the cases")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    cases.sort();
    assert!(!cases.is_empty());
    let mut changed = Vec::new();
    for case in cases {
        let text = std::fs::read_to_string(&case).expect("the case");
        let name = case
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let printed = generate(&format!("https://example.com/{name}"), &text);
        let kept_path = case.with_extension("ts");
        if std::env::var_os("FLOWAPI_BLESS").is_some() {
            std::fs::write(&kept_path, &printed).expect("written");
            continue;
        }
        if std::fs::read_to_string(&kept_path).unwrap_or_default() != printed {
            changed.push(name);
        }
    }
    assert!(
        changed.is_empty(),
        "printed differently now (FLOWAPI_BLESS=1 writes them): {changed:?}"
    );
}

#[test]
fn an_invalid_pattern_is_an_error() {
    let text = r#"{ "$schema": "https://json-schema.org/draft/2020-12/schema",
        "properties": { "a": { "pattern": "\\-[" } }, "patternProperties": { "x{2,1}": true } }"#;
    let printed = generate("https://example.com/x.json", text);
    assert!(
        printed.contains("error[decode.pattern]: `\\-[` is not a regular expression"),
        "{printed}"
    );
    assert!(printed.contains("`x{2,1}` is not"), "{printed}");
}

/// Each pattern of the corpus with whether flowapi takes it, for tests/decode.mjs to hold
/// against the engine's `new RegExp(pattern, 'u')`: `true`, `false`, or `"later"` for a valid
/// pattern refused because the decoders' oldest engine (Node.js 20) does not compile it, which a
/// newer engine may.
#[test]
fn patterns_for_the_engine() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let text = std::fs::read_to_string(dir.join("patterns.json")).expect("the corpus");
    let list: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix('"').map(|l| l.trim_end_matches(',')))
        .filter_map(|l| l.strip_suffix('"'))
        .map(str::to_owned)
        .collect();
    assert!(list.len() > 50);
    let mut out = String::from("[\n");
    for (i, p) in list.iter().enumerate() {
        let schema = format!(
            r#"{{ "$schema": "https://json-schema.org/draft/2020-12/schema", "pattern": "{p}" }}"#
        );
        let printed = generate("https://example.com/p.json", &schema);
        let ok = if !printed.contains("decode.pattern") {
            "true"
        } else if printed.contains("ECMAScript 2025") || printed.contains("Unicode 16") {
            "\"later\""
        } else {
            "false"
        };
        let comma = if i + 1 < list.len() { "," } else { "" };
        let _ = writeln!(out, "  [\"{p}\", {ok}]{comma}");
    }
    out.push_str("]\n");
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("flowapi-decode");
    std::fs::create_dir_all(&tmp).expect("the folder");
    std::fs::write(tmp.join("patterns.json"), out).expect("written");
}

#[test]
fn another_dialect_is_an_error() {
    let text = r##"{ "$schema": "http://json-schema.org/draft-07/schema#", "type": "string" }"##;
    let printed = generate("https://example.com/x.json", text);
    assert!(printed.contains("error[decode.dialect]"), "{printed}");
}
