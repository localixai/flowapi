//! The ACP schemas of `tests/data/acp/` read whole (`tests/data/README.md` says where they come
//! from): every method by its side with its kind and types, the payloads' `x-side` and `x-method`
//! agreeing with where they are listed, `params` optional exactly where v2's own envelope lets it
//! be left out, the `**UNSTABLE**` methods, the routing unions marked internal, every tolerance
//! rule on the property the file puts it on, ACP's cancellation with the code its error object
//! lists, and every named type built by the core's pipeline.
#![expect(
    clippy::expect_used,
    reason = "a test datum that cannot be read fails the test by panicking"
)]

use flowapi::id::DocId;
use flowapi::{Diagnostics, Documents};
use flowapi_rpc::{HintKind, Message, Params, Protocol, Rule, Side, Stability};

/// A protocol's cancellation: its notification, the property naming the request, its code.
fn cancellation(p: &Protocol) -> Option<(&str, &str, Option<i64>)> {
    let c = p.cancellation()?;
    Some((c.method.as_str(), c.id.as_str(), c.code))
}
use std::collections::BTreeMap;
use std::path::Path;

fn text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    std::fs::read_to_string(path).expect("the test data")
}

fn read(docs: &Documents<'_>) -> (Protocol, Diagnostics) {
    flowapi_rpc::read(docs, &[DocId::FIRST])
}

/// The method names each side handles, counted once per name.
fn names_by_side(p: &Protocol) -> BTreeMap<String, usize> {
    let mut names: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for m in p.methods() {
        let side = match &m.side {
            Side::Named(s) => s.clone(),
            Side::Either => String::from("protocol"),
        };
        let list = names.entry(side).or_default();
        if !list.contains(&m.name.as_str()) {
            list.push(&m.name);
        }
    }
    names.into_iter().map(|(k, v)| (k, v.len())).collect()
}

fn counts(pairs: &[(&str, usize)]) -> BTreeMap<String, usize> {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
}

fn type_name(p: &Protocol, params: &Params) -> String {
    match params {
        Params::Absent => String::from("-"),
        Params::Schema { ty, .. } => p.get(*ty).expect("a type").name.clone(),
    }
}

#[test]
fn v2_methods_by_side() {
    let source = text("acp/v2.unstable.json");
    let mut docs = Documents::new();
    docs.add("acp/v2.unstable.json", &source).expect("JSON");
    let (p, diags) = read(&docs);
    assert!(diags.all().is_empty(), "{:#?}", diags.all());
    let expected = [("agent", 24), ("client", 6), ("protocol", 1), ("proxy", 2)];
    assert_eq!(names_by_side(&p), counts(&expected));
    assert_eq!(p.sides(), ["agent", "client", "proxy"]);
    // proxy/successor is a request and a notification: 34 methods under 33 names.
    assert_eq!(p.methods().len(), 34);
    let prompt = p
        .methods()
        .iter()
        .find(|m| m.name == "session/prompt")
        .expect("prompt");
    assert_eq!(prompt.side, Side::Named(String::from("agent")));
    let Message::Request(r) = &prompt.message else {
        panic!("session/prompt is a request")
    };
    assert_eq!(type_name(&p, &r.params), "PromptRequest");
    assert_eq!(p.get(r.result).expect("a type").name, "PromptResponse");
    let cancel = p
        .methods()
        .iter()
        .find(|m| m.name == "$/cancel_request")
        .expect("cancel");
    assert_eq!(cancel.side, Side::Either);
    let Message::Notification(params) = &cancel.message else {
        panic!("$/cancel_request is a notification")
    };
    assert_eq!(type_name(&p, params), "CancelRequestNotification");
    let client = Side::Named(String::from("client"));
    // The client handles its six and either side's one.
    assert_eq!(p.handled_by(&client).count(), 7);
    let successor: Vec<bool> = p
        .methods()
        .iter()
        .filter(|m| m.name == "proxy/successor")
        .map(|m| matches!(m.message, Message::Request(_)))
        .collect();
    assert_eq!(successor, [true, false]);
    // ACP's documented cancellation, its code the one v2's error object lists.
    let expected = ("$/cancel_request", "requestId", Some(-32800));
    assert_eq!(cancellation(&p), Some(expected));
}

#[test]
fn v2_params_optional_where_its_envelope_says() {
    let source = text("acp/v2.unstable.json");
    let mut docs = Documents::new();
    docs.add("acp/v2.unstable.json", &source).expect("JSON");
    let (p, _) = read(&docs);
    let mut optional: Vec<&str> = p
        .methods()
        .iter()
        .filter(|m| {
            let params = match &m.message {
                Message::Request(r) => &r.params,
                Message::Notification(params) => params,
            };
            matches!(
                params,
                Params::Schema {
                    required: false,
                    ..
                }
            )
        })
        .map(|m| m.name.as_str())
        .collect();
    optional.sort_unstable();
    // The four the root's `allOf` envelope lists without `required: ["params"]`.
    let expected = [
        "auth/logout",
        "auth/status",
        "providers/list",
        "session/list",
    ];
    assert_eq!(optional, expected);
}

#[test]
fn v2_stability_and_internal_types() {
    let source = text("acp/v2.unstable.json");
    let mut docs = Documents::new();
    docs.add("acp/v2.unstable.json", &source).expect("JSON");
    let (p, _) = read(&docs);
    let unstable = p
        .methods()
        .iter()
        .filter(|m| m.stability == Stability::Unstable);
    assert_eq!(unstable.count(), 16);
    let fork = p
        .methods()
        .iter()
        .find(|m| m.name == "session/fork")
        .expect("fork");
    assert_eq!(fork.stability, Stability::Unstable);
    let prompt = p
        .methods()
        .iter()
        .find(|m| m.name == "session/prompt")
        .expect("prompt");
    assert_eq!(prompt.stability, Stability::Stable);
    let internal: Vec<&str> = p
        .types()
        .iter()
        .filter(|t| t.internal)
        .map(|t| t.name.as_str())
        .collect();
    let unions = ["Agent", "Client", "Proxy"]
        .iter()
        .flat_map(|s| ["Request", "Response", "Notification"].map(|k| format!("{s}{k}")))
        .collect::<Vec<_>>();
    assert_eq!(internal, unions);
    assert_eq!(p.types().iter().filter(|t| t.defined).count(), 290);
}

#[test]
fn v2_tolerance_rules_on_their_properties() {
    let source = text("acp/v2.unstable.json");
    let mut docs = Documents::new();
    docs.add("acp/v2.unstable.json", &source).expect("JSON");
    let (p, _) = read(&docs);
    let count = |rule| p.tolerances().iter().filter(|t| t.rule == rule).count();
    assert_eq!(count(Rule::DefaultOnError), 368);
    assert_eq!(count(Rule::SkipInvalidItems), 31);
    assert_eq!(count(Rule::DefaultOnNull), 16);
    let tree = &docs.get(DocId::FIRST).expect("a document").tree;
    for t in p.tolerances() {
        // The rule's schema is the property's: `properties.<key>` of the object it names.
        let props = tree.get(t.object.node, "properties").expect("properties");
        assert_eq!(tree.get(props, &t.property), Some(t.schema.node), "{t:?}");
    }
    let skip = p
        .tolerances()
        .iter()
        .find(|t| t.rule == Rule::SkipInvalidItems)
        .expect("one");
    assert_eq!(p.get(skip.within).expect("a type").name, "ToolCallUpdate");
    assert_eq!(skip.property, "content");
    let hints = |kind| p.hints().iter().filter(|h| h.kind == kind).count();
    assert_eq!((hints(HintKind::State), hints(HintKind::Scope)), (34, 6));
}

#[test]
fn v1_methods_from_its_message_unions() {
    let source = text("acp/v1.json");
    let mut docs = Documents::new();
    docs.add("acp/v1.json", &source).expect("JSON");
    let (p, diags) = read(&docs);
    assert!(diags.all().is_empty(), "{:#?}", diags.all());
    let expected = [("agent", 13), ("client", 11), ("protocol", 1)];
    assert_eq!(names_by_side(&p), counts(&expected));
    let requests = p
        .methods()
        .iter()
        .filter(|m| matches!(m.message, Message::Request(_)));
    assert_eq!(requests.count(), 21);
    let update = p
        .methods()
        .iter()
        .find(|m| m.name == "session/update")
        .expect("update");
    assert_eq!(update.side, Side::Named(String::from("client")));
    let Message::Notification(params) = &update.message else {
        panic!("session/update is a notification")
    };
    assert_eq!(type_name(&p, params), "SessionNotification");
    assert!(p.methods().iter().all(|m| m.stability == Stability::Stable));
    assert_eq!(p.tolerances().len(), 284 + 21 + 14);
    let expected = ("$/cancel_request", "requestId", Some(-32800));
    assert_eq!(cancellation(&p), Some(expected));
}

#[test]
fn every_named_type_reaches_the_program() {
    let source = text("acp/v2.unstable.json");
    let mut docs = Documents::new();
    docs.add("acp/v2.unstable.json", &source).expect("JSON");
    let (p, _) = read(&docs);
    let target = flowapi_ts::TypeScript::new("acp.ts");
    let (typed, diags) = flowapi_rpc::program(&docs, &p, &target);
    let typed = typed.unwrap_or_else(|| panic!("{:#?}", diags.all()));
    // Every type is a `$defs` member here, declared under its own key.
    for t in p.types() {
        let r = p.defined(&t.name).expect("a member of `$defs`");
        assert_eq!(typed.name_of(r), Some(t.name.as_str()), "{}", t.name);
    }
    // A reference to a named type is that type: `params` of session/prompt is PromptRequest's id.
    let prompt = p
        .methods()
        .iter()
        .find(|m| m.name == "session/prompt")
        .expect("prompt");
    let Message::Request(r) = &prompt.message else {
        panic!("session/prompt is a request")
    };
    let declared = typed
        .program()
        .decls()
        .iter()
        .find(|d| d.name == "PromptResponse");
    assert_eq!(declared.map(|d| d.ty), typed.type_of(r.result));
}
