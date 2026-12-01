//! `tests/data/ext/localix.json`, an extension in the ACP convention, read over ACP v2: its
//! methods added on the base's sides with their `description`, a payload naming a base type by a
//! reference into the base document, its `_meta` keys on the base types whose `_meta` carries them
//! (one value a lone `$ref`, one inline), its error codes with and without `data`, its tolerance
//! rules, and every type of both documents built into one program.
#![expect(
    clippy::expect_used,
    reason = "a test datum that cannot be read fails the test by panicking"
)]

use flowapi::Documents;
use flowapi_rpc::{Message, Params, Rule, Side, Stability};
use std::path::Path;

fn text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    std::fs::read_to_string(path).expect("the test data")
}

#[test]
fn an_extension_over_acp_v2() {
    let (base, ext) = (text("acp/v2.unstable.json"), text("ext/localix.json"));
    let mut docs = Documents::new();
    let b = docs.add("acp/v2.unstable.json", &base).expect("JSON");
    let e = docs.add("ext/localix.json", &ext).expect("JSON");
    let (p, diags) = flowapi_rpc::read(&docs, &[b, e]);
    assert!(diags.all().is_empty(), "{:#?}", diags.all());
    assert_eq!(p.layers(), [b, e]);
    assert_eq!(p.sides(), ["agent", "client", "proxy"]);
    assert_eq!(p.methods().len(), 34 + 4);
    let added: Vec<(&str, &Side)> = p
        .methods()
        .iter()
        .filter(|m| m.at.doc == e)
        .map(|m| (m.name.as_str(), &m.side))
        .collect();
    let (agent, client) = (Side::Named("agent".into()), Side::Named("client".into()));
    let expected = [
        ("_ai.localix/files/read", &agent),
        ("_ai.localix/sessions/watch", &agent),
        ("_ai.localix/access/ask", &client),
        ("_ai.localix/files/changed", &client),
    ];
    assert_eq!(added, expected);

    let read = p
        .methods()
        .iter()
        .find(|m| m.name == "_ai.localix/files/read")
        .expect("read");
    let docs_text = read.docs.as_deref().unwrap_or_default();
    assert!(docs_text.starts_with("One file:"), "{docs_text}");
    let Message::Request(r) = &read.message else {
        panic!("files/read is a request")
    };
    let Params::Schema { ty, required } = r.params else {
        panic!("files/read sends params")
    };
    assert_eq!(p.get(ty).expect("a type").name, "FilesReadParams");
    assert!(required, "FilesReadParams has `required`");

    let watch = p
        .methods()
        .iter()
        .find(|m| m.name == "_ai.localix/sessions/watch")
        .expect("watch");
    assert_eq!(watch.stability, Stability::Unstable);
    // No `description` on the entry: its params' description.
    assert!(
        watch
            .docs
            .as_deref()
            .is_some_and(|d| d.contains("Watches every session"))
    );
    let changed = p
        .methods()
        .iter()
        .find(|m| m.name == "_ai.localix/files/changed")
        .expect("one");
    assert!(matches!(changed.message, Message::Notification(_)));

    let rules: Vec<(String, Rule)> = p
        .tolerances()
        .iter()
        .filter(|t| t.object.doc == e)
        .map(|t| {
            (
                format!("{}.{}", p.get(t.within).expect("a type").name, t.property),
                t.rule,
            )
        })
        .collect();
    let expected = [
        (String::from("FilesReadResult.text"), Rule::DefaultOnNull),
        (String::from("AccessAskParams.asks"), Rule::SkipInvalidItems),
        (String::from("AccessAskResult.allow"), Rule::DefaultOnError),
    ];
    assert_eq!(rules, expected);
}

#[test]
fn its_meta_keys_and_error_codes() {
    let (base, ext) = (text("acp/v2.unstable.json"), text("ext/localix.json"));
    let mut docs = Documents::new();
    let b = docs.add("acp/v2.unstable.json", &base).expect("JSON");
    let e = docs.add("ext/localix.json", &ext).expect("JSON");
    let (p, _) = flowapi_rpc::read(&docs, &[b, e]);
    let name = |ty| p.get(ty).expect("a type").name.clone();
    let keys: Vec<&str> = p.meta().iter().map(|m| m.key.as_str()).collect();
    assert_eq!(keys, ["ai.localix/daemon", "ai.localix/protocol"]);
    let daemon = &p.meta()[0].places[0];
    assert_eq!(name(daemon.value), "DaemonMeta");
    let on: Vec<String> = daemon.carriers.iter().map(|&t| name(t)).collect();
    assert_eq!(on, ["InitializeResponse"]);
    let carrier = p.get(daemon.carriers[0]).expect("a type");
    assert_eq!(carrier.schema.doc, b, "a carrier is the base's type");
    let protocol = &p.meta()[1].places[0];
    // An inline value schema is a type named after its key.
    let value = p.get(protocol.value).expect("a type");
    assert_eq!(
        (value.name.as_str(), value.defined),
        ("ai.localix/protocol", false)
    );
    let on: Vec<String> = protocol.carriers.iter().map(|&t| name(t)).collect();
    assert_eq!(on, ["AgentCapabilities", "ClientCapabilities"]);

    let codes: Vec<(i64, Option<String>)> = p
        .errors()
        .iter()
        .map(|c| (c.code, c.data.map(name)))
        .collect();
    assert_eq!(
        codes,
        [(-32003, Some("AccessRefusal".into())), (-32011, None)]
    );
}

#[test]
fn both_documents_types_in_one_program() {
    let (base, ext) = (text("acp/v2.unstable.json"), text("ext/localix.json"));
    let mut docs = Documents::new();
    let b = docs.add("acp/v2.unstable.json", &base).expect("JSON");
    let e = docs.add("ext/localix.json", &ext).expect("JSON");
    let (p, _) = flowapi_rpc::read(&docs, &[b, e]);
    let target = flowapi_ts::TypeScript::new("protocol.ts");
    let (typed, diags) = flowapi_rpc::program(&docs, &p, &target);
    let typed = typed.unwrap_or_else(|| panic!("{:#?}", diags.all()));
    // The extension's `../acp/v2.unstable.json#/$defs/SessionId` resolved: the core reported no
    // reference that names nothing, and nothing else.
    assert!(diags.all().is_empty(), "{:#?}", diags.all());
    for name in [
        "PromptRequest",
        "FilesReadParams",
        "DaemonMeta",
        "SessionId",
    ] {
        let ty = p.defined(name).expect("defined");
        assert_eq!(typed.name_of(ty), Some(name));
    }
    let inline = p.meta()[1].places[0].value;
    assert_eq!(typed.name_of(inline), Some("AiLocalixProtocol"));
    let watch = p.defined("SessionsWatchParams").expect("defined");
    assert_eq!(p.get(watch).map(|t| t.schema.doc), Some(e));
}
