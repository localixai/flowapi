//! Each finding of the reader, on a small protocol written here: its code, its severity, and the
//! node its offset points at (G8), read as the text there. A base document is read alone, an
//! extension over the base.
#![expect(
    clippy::expect_used,
    reason = "a case that is not JSON fails the test by panicking"
)]

use flowapi::{Documents, Severity};

/// A base: `run` on `agent`, `ask` on `client`, `$/cancel` on either, and a type with no `_meta`.
const BASE: &str = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
"x-methods": {
  "agent": {"run": {"request": "#/$defs/Run", "result": "#/$defs/Ran"}},
  "client": {"ask": {"request": "#/$defs/Ask", "result": "#/$defs/Ran"}},
  "protocol": {"$/cancel": {"notification": "#/$defs/Cancel"}}},
"x-meta": {"base/key": [{"on": "run", "schema": {"type": "string"}, "in": ["Run"]}]},
"x-errors": {"-1": {"message": "base"}},
"$defs": {
  "Run": {"type": "object", "properties": {"_meta": {"type": "object"}}, "required": ["_meta"]},
  "Ran": {"type": "object"},
  "Ask": {"type": "object"},
  "Cancel": {"type": "object"},
  "Plain": {"type": "string"}}}"##;

/// The findings of reading `docs`, each layer in order: code, severity, and the text at the offset.
fn findings(docs: &[&str]) -> Vec<(&'static str, Severity, String)> {
    let mut set = Documents::new();
    let ids: Vec<_> = docs
        .iter()
        .enumerate()
        .map(|(i, text)| set.add(format!("doc{i}.json"), text).expect("JSON"))
        .collect();
    let (_, diags) = flowapi_rpc::read(&set, &ids);
    diags
        .all()
        .iter()
        .map(|d| {
            let text = docs.get(d.at.doc.index()).copied().unwrap_or_default();
            let at: String = text
                .get(d.at.offset as usize..)
                .unwrap_or("")
                .chars()
                .take(24)
                .collect();
            (d.code, d.severity, at)
        })
        .collect()
}

/// One document with `methods` as its `x-methods` and `defs` as its `$defs`.
fn doc(methods: &str, defs: &str) -> String {
    format!(
        r#"{{"$schema": "https://json-schema.org/draft/2020-12/schema", "x-methods": {methods}, "$defs": {defs}}}"#
    )
}

#[track_caller]
fn expect(docs: &[&str], want: &[(&str, Severity, &str)]) {
    let got = findings(docs);
    let ok = got.len() == want.len()
        && got
            .iter()
            .zip(want)
            .all(|((c, s, at), (wc, ws, wat))| c == wc && s == ws && at.starts_with(wat));
    assert!(ok, "want {want:#?}\ngot {got:#?}");
}

use Severity::{Error, Warning};

#[test]
fn the_base_alone_reads_clean() {
    expect(&[BASE], &[]);
}

#[test]
fn a_reference_that_names_nothing() {
    let d = doc(
        r##"{"agent": {"run": {"request": "#/$defs/Nope", "result": "#/$defs/A"}}}"##,
        r#"{"A": {}}"#,
    );
    expect(&[&d], &[("rpc.ref", Error, "\"#/$defs/Nope\"")]);
}

#[test]
fn malformed_entries() {
    let d = doc(
        r##"{"agent": {
        "a": {"request": "#/$defs/A"},
        "b": {"result": "#/$defs/A"},
        "c": {"description": "nothing"},
        "d": {"notification": 7},
        "e": {"notification": "#/$defs/A", "stream": true}},
        "client": []}"##,
        r#"{"A": {}}"#,
    );
    expect(
        &[&d],
        &[
            ("rpc.methods", Error, "{\"request\""),
            ("rpc.methods", Error, "{\"result\""),
            ("rpc.methods", Error, "{\"description\""),
            ("rpc.methods", Error, "7}"),
            ("rpc.methods", Warning, "true}"),
            ("rpc.methods", Error, "[]"),
        ],
    );
}

#[test]
fn payloads_that_disagree_or_are_listed_nowhere() {
    let d = doc(
        r##"{"agent": {"run": {"notification": "#/$defs/Walk"}}}"##,
        r#"{"Walk": {"x-side": "agent", "x-method": "walk"},
            "Lost": {"x-side": "client", "x-method": "lost"},
            "Half": {"x-side": "client"}}"#,
    );
    expect(
        &[&d],
        &[
            ("rpc.payload", Warning, "{\"x-side\": \"client\"}"),
            ("rpc.payload", Warning, "{\"x-side\": \"agent\", \"x-m"),
            ("rpc.unrouted", Warning, "{\"x-side\": \"client\", \"x-"),
        ],
    );
}

#[test]
fn marks_out_of_place_or_unknown() {
    let d = doc(
        "{}",
        r#"{"A": {"x-deserialize-default-on-error": true, "x-colour": "red",
            "properties": {"b": {"x-deserialize-default-on-null": "yes"},
                           "c": {"x-side": "agent"}}}}"#,
    );
    expect(
        &[&d],
        &[
            ("rpc.tolerance", Warning, "true, \"x-colour\""),
            ("rpc.mark", Warning, "\"red\""),
            ("rpc.tolerance", Warning, "\"yes\""),
            ("rpc.payload", Warning, "\"agent\"}}}}"),
        ],
    );
}

#[test]
fn malformed_error_codes() {
    let d = r#"{"$schema": "https://json-schema.org/draft/2020-12/schema",
        "x-errors": {"abc": {"message": "m"}, "-2": {"data": {}}, "-3": {"message": "m", "why": 1}}}"#;
    expect(
        &[d],
        &[
            ("rpc.errors", Error, "{\"message\": \"m\"}"),
            ("rpc.errors", Error, "{\"data\""),
            ("rpc.errors", Warning, "1}}}"),
        ],
    );
}

/// req: jsonrpc-2.0.request-object.method.must-not-method-names-begin-word-rpc-followed
/// req: jsonrpc-2.0.extensions.must-not-method-names-begin-rpc-reserved-system
/// req: jsonrpc-2.0.error-object.32000-to-32099
#[test]
fn what_json_rpc_keeps_to_itself() {
    let d = doc(
        r##"{"agent": {"rpc.discover": {"notification": "#/$defs/N"}, "rpcs": {"notification": "#/$defs/N"}}}"##,
        r##"{"N": {"type": "object"}}"##,
    )
    .replacen(
        '{',
        r##"{"x-errors": {"-32768": {"message": "a"}, "-32700": {"message": "b"}, "-32100": {"message": "c"}, "-32099": {"message": "d"}, "-31000": {"message": "e"}},"##,
        1,
    );
    expect(
        &[&d],
        &[
            ("rpc.reserved", Warning, "{\"notification\""),
            ("rpc.reserved", Warning, "{\"message\": \"a\"}"),
            ("rpc.reserved", Warning, "{\"message\": \"c\"}"),
        ],
    );
}

#[test]
fn a_layer_that_is_not_a_json_schema() {
    let d = r#"{"openapi": "3.1.0", "info": {"title": "t", "version": "1"}, "paths": {}}"#;
    expect(&[d], &[("rpc.document", Error, "{\"openapi\"")]);
}

#[test]
fn unions_with_a_request_and_no_result() {
    let d = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema", "$defs": {
        "Calls": {"properties": {"id": {}, "params": {"anyOf": [{"$ref": "#/$defs/Run"}]}}},
        "Run": {"x-side": "agent", "x-method": "run"}}}"##;
    expect(&[d], &[("rpc.methods", Error, "{\"$ref\"")]);
}

#[test]
fn an_extension_defines_again_what_the_base_has() {
    let ext = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
        "x-methods": {
          "agent": {"run": {"request": "#/$defs/E", "result": "#/$defs/E"}},
          "client": {"$/cancel": {"notification": "#/$defs/E"}},
          "server": {"serve": {"notification": "#/$defs/E"}}},
        "x-meta": {"base/key": [{"on": "x", "schema": {}}]},
        "x-errors": {"-1": {"message": "again"}},
        "$defs": {"E": {}}}"##;
    expect(
        &[BASE, ext],
        &[
            ("rpc.duplicate", Error, "{\"request\": \"#/$defs/E\""),
            ("rpc.duplicate", Error, "{\"notification\": \"#/$d"),
            ("rpc.side", Error, "{\"notification\": \"#/$d"),
            ("rpc.duplicate", Error, "[{\"on\": \"x\""),
            ("rpc.duplicate", Error, "{\"message\": \"again\"}"),
        ],
    );
}

#[test]
fn meta_places_that_name_no_carrier() {
    let ext = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
        "x-meta": {"ext/key": [{"schema": {"$ref": "#/$defs/V"}, "in": ["Nope", "Plain", 3]}],
                   "ext/none": []},
        "$defs": {"V": {}}}"##;
    expect(
        &[BASE, ext],
        &[
            ("rpc.meta", Warning, "{\"schema\""),
            ("rpc.meta", Error, "\"Nope\""),
            ("rpc.meta", Warning, "\"Plain\""),
            ("rpc.meta", Error, "3]"),
            ("rpc.meta", Error, "[]"),
        ],
    );
}

#[test]
fn a_dangling_reference_inside_a_payload_fails_the_program() {
    let ext = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema",
        "x-methods": {"agent": {"go": {"notification": "#/$defs/Go"}}},
        "$defs": {"Go": {"properties": {"s": {"$ref": "doc0.json#/$defs/Nope"}}}}}"##;
    let mut docs = Documents::new();
    let b = docs.add("doc0.json", BASE).expect("JSON");
    let e = docs.add("doc1.json", ext).expect("JSON");
    let (p, diags) = flowapi_rpc::read(&docs, &[b, e]);
    assert!(diags.all().is_empty(), "{:#?}", diags.all());
    let target = flowapi_ts::TypeScript::new("p.ts");
    let (typed, diags) = flowapi_rpc::program(&docs, &p, &target);
    assert!(typed.is_none());
    let codes: Vec<&str> = diags.all().iter().map(|d| d.code).collect();
    assert_eq!(codes, ["schema.ref"]);
}

/// ACP's cancel notification whose params do not name the request by `requestId` is a warning at
/// the method, and the protocol has no cancellation.
#[test]
fn a_cancel_without_its_request_id() {
    let text = doc(
        r##"{"protocol": {"$/cancel_request": {"notification": "#/$defs/Cancel"}}}"##,
        r#"{"Cancel": {"type": "object", "properties": {"id": {"type": "string"}}}}"#,
    );
    expect(
        &[&text],
        &[("rpc.cancel", Warning, "{\"notification\": \"#/$d")],
    );
}
