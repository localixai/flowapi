//! ACP's messages read by the printed module (`tests/out/acp`), its tolerance rules among them:
//! what a later version adds or a peer gets wrong in one field leaves the rest of the message,
//! and only what the rule covers. Each value read is written back as it was, but for that.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    reason = "a message of another kind fails the test by panicking"
)]

// As it was printed: `print.rs` holds it to its bytes.
#[rustfmt::skip]
#[path = "out/acp/mod.rs"]
mod acp;

use acp::client::Notification;
use acp::types::{SessionUpdate, ToolCallContent};
use acp::{Agent, Client, Event, Failure, Peer, agent, types};
use serde_json::{Value, json};

/// The update a `session/update` of this body is read as.
fn update(body: &Value) -> Result<SessionUpdate, String> {
    let text = json!({
        "jsonrpc": "2.0", "method": "session/update",
        "params": { "sessionId": "s", "update": body }
    });
    let mut client: Peer<Client, Agent, ()> = Peer::new();
    match client.receive(&text.to_string()).next() {
        Some(Event::Notification(Notification::SessionUpdate(n))) => Ok(n.update),
        Some(Event::Issue(issue)) => Err(format!("{issue:?}")),
        other => panic!("not an update: {other:?}"),
    }
}

/// A `tool_call_update` of these fields, written back.
fn tool(fields: Value) -> Value {
    let mut body = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t"});
    if let (Value::Object(to), Value::Object(from)) = (&mut body, fields) {
        to.extend(from);
    }
    let read = update(&body).expect("a tool call");
    assert!(matches!(read, SessionUpdate::ToolCallUpdate(_)), "{read:?}");
    let mut written = serde_json::to_value(&read).expect("JSON");
    let fields = written.as_object_mut().expect("an object");
    fields.remove("sessionUpdate");
    fields.remove("toolCallId");
    written
}

#[test]
fn an_update_goes_to_its_variant() {
    let body = json!({
        "sessionUpdate": "agent_message_chunk", "messageId": "m",
        "content": {"type": "text", "text": "hi"}
    });
    let read = update(&body).expect("a chunk");
    assert!(
        matches!(read, SessionUpdate::AgentMessageChunk(_)),
        "{read:?}"
    );
    assert_eq!(serde_json::to_value(&read).expect("JSON"), body);
}

#[test]
fn a_later_versions_update_is_kept_whole() {
    let body = json!({"sessionUpdate": "from_the_future", "a": [1, {"b": null}]});
    let read = update(&body).expect("any other update");
    assert_eq!(serde_json::to_value(&read).expect("JSON"), body);
}

#[test]
fn a_refused_field_is_left_out_and_the_others_read() {
    let fields = json!({"title": {"no": "title"}, "status": 7, "kind": "edit", "_meta": [1, [2]]});
    assert_eq!(tool(fields), json!({"kind": "edit"}));
    // Absent, `null` and a value are three things.
    let fields = json!({"title": null, "kind": "edit"});
    assert_eq!(tool(fields.clone()), fields);
}

#[test]
fn a_refused_item_is_left_out_and_the_others_kept_in_order() {
    let text = |t: &str| json!({"type": "content", "content": {"type": "text", "text": t}});
    let fields = json!({"content": [
        text("a"), 1, null, {"type": "content"}, {"type": "diff", "changes": {}}, [text("in")], text("b")
    ]});
    assert_eq!(tool(fields), json!({"content": [text("a"), text("b")]}));
    // `null` is of its type; what is no array is refused as a whole.
    assert_eq!(tool(json!({"content": null})), json!({"content": null}));
    assert_eq!(
        tool(json!({"content": {"a": [1, {"b": 2}]}, "kind": "x"})),
        json!({"kind": "x"})
    );
}

#[test]
fn the_text_after_a_refused_value_is_read_from_its_place() {
    // Refused at a key, in the middle of an object and of an array, and at their ends.
    for refused in [
        json!({"plan": {"supported": "yes", "deep": [{"x": [1, 2, {"y": 3}]}]}}),
        json!([[], {}, [[{"a": 1}]]]),
        json!("text"),
        json!(1.5),
        json!(true),
    ] {
        let read = tool(json!({"capabilities": refused, "kind": "last"}));
        assert_eq!(read["kind"], json!("last"), "{refused}");
    }
}

#[test]
fn what_no_rule_covers_is_still_refused() {
    let body = json!({"sessionUpdate": "tool_call_update", "toolCallId": 7});
    assert!(update(&body).is_err());
    let body = json!({"sessionUpdate": "tool_call_update"});
    assert!(update(&body).is_err());
}

#[test]
fn a_required_array_without_its_bad_items() {
    let good = json!({"kind": "added", "path": "/a"});
    let read: Result<ToolCallContent, _> =
        serde_json::from_value(json!({"type": "diff", "changes": "none"}));
    assert!(read.is_err(), "{read:?}");
    let read: Result<ToolCallContent, _> =
        serde_json::from_value(json!({"type": "diff", "changes": [1, good]}));
    assert!(read.is_ok(), "{read:?}");
}

#[test]
fn a_result_is_read_with_its_defaults() {
    let mut client: Peer<Client, Agent, Result<types::InitializeResponse, Failure>> = Peer::new();
    let params: types::InitializeRequest = serde_json::from_value(json!({
        "protocolVersion": 2, "clientCapabilities": {}, "clientInfo": {"name": "c", "version": "1"},
        "capabilities": {}, "info": {"name": "c", "version": "1"}
    }))
    .expect("a request");
    let sent = client
        .request::<agent::Initialize>(&params, |answer| answer)
        .expect("JSON");
    // `capabilities` that cannot be read are the schema's own default, `{}`; `authMethods` keeps the
    // methods it can read.
    let answer = json!({
        "jsonrpc": "2.0", "id": sent.id,
        "result": {
            "protocolVersion": 2, "info": {"name": "a", "version": "1"},
            "capabilities": 5, "authMethods": [{}, 3]
        }
    });
    let Some(Event::Answer(Ok(result))) = client.receive(&answer.to_string()).next() else {
        panic!("not answered");
    };
    let written = serde_json::to_value(&result).expect("JSON");
    assert_eq!(written["capabilities"], json!({}));
    assert_eq!(written["authMethods"], json!([]));
}

/// A default in `null`'s place: `default-on-null`.
#[test]
fn null_is_the_empty_array() {
    let read: types::AuthMethodTerminal = serde_json::from_value(json!({
        "methodId": "m", "name": "n", "type": "terminal", "args": null, "env": [{"name": "A", "value": "1"}]
    }))
    .expect("a method");
    assert_eq!(read.args, Some(Vec::new()));
    assert_eq!(read.env.map(|e| e.len()), Some(1));
}

/// The text ends inside a field a rule covers: it is an error of the text, not of the field.
#[test]
fn a_text_cut_short_is_no_refused_field() {
    let whole =
        r#"{"toolCallId":"t","content":[{"type":"content"}],"title":{"a":[1,2]},"kind":"x"}"#;
    assert!(serde_json::from_str::<types::ToolCallUpdate>(whole).is_ok());
    for end in 1..whole.len() {
        let cut = whole.get(..end).expect("ASCII");
        assert!(
            serde_json::from_str::<types::ToolCallUpdate>(cut).is_err(),
            "{cut}"
        );
    }
}

/// A message on its own is read in one pass where it can be; the same message in a batch is read
/// after its envelope. Both ways give the same event, whatever the message.
#[test]
fn both_ways_of_reading_give_the_same() {
    let good = json!({"sessionId": "s", "update": {
        "sessionUpdate": "tool_call_update", "toolCallId": "t", "title": 7, "content": [1]
    }});
    let bad = json!({"sessionId": "s", "update": {"sessionUpdate": "tool_call_update"}});
    let mut texts = Vec::new();
    for params in [
        good.to_string(),
        bad.to_string(),
        String::from("null"),
        String::from("1"),
    ] {
        for method in [
            "session/update",
            "session/none",
            "$/cancel_request",
            "session\\/update",
        ] {
            texts.extend([
                format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#),
                format!(r#"{{"params":{params},"method":"{method}","jsonrpc":"2.0"}}"#),
                format!(r#"{{"jsonrpc":"1.0","method":"{method}","params":{params}}}"#),
                format!(r#"{{"method":"{method}","params":{params}}}"#),
                format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#),
                format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params},"id":1}}"#),
                format!(r#"{{"jsonrpc":"2.0","x":[1],"method":"{method}","params":{params},"result":1}}"#),
                format!(r#"{{"jsonrpc":"2.0","method":"{method}","method":"{method}","params":{params}}}"#),
                format!(r#"{{"jsonrpc":"2.0","id":7,"result":{params}}}"#),
                format!(r#"{{"jsonrpc":"2.0","id":7,"result":1,"method":"{method}","params":{params}}}"#),
                format!(r#"{{"jsonrpc":"2.0","id":7,"result":{params},"error":{{"code":1,"message":""}}}}"#),
            ]);
        }
    }
    let ask = json!({"sessionId": "s", "title": "t", "options": [],
        "subject": {"type": "x"}, "toolCall": {"toolCallId": "t"}});
    texts.push(format!(
        r#"{{"jsonrpc":"2.0","id":"a","method":"session/request_permission","params":{ask}}}"#
    ));
    let seen = |text: &str| {
        let mut client: Peer<Client, Agent, ()> = Peer::new();
        let events: Vec<String> = client
            .receive(text)
            .map(|e| match e {
                Event::Send(text) => text,
                Event::Request(_)
                | Event::Notification(_)
                | Event::Answer(())
                | Event::Cancelled(_)
                | Event::Issue(_) => format!("{e:?}"),
            })
            .collect();
        events
    };
    let mut kinds = std::collections::BTreeSet::new();
    for text in &texts {
        let alone = seen(text);
        let batched: Vec<String> = seen(&format!("[{text}]"))
            .into_iter()
            .map(
                |e| match e.strip_prefix('[').and_then(|e| e.strip_suffix(']')) {
                    Some(answer) => answer.to_owned(),
                    None => e,
                },
            )
            .collect();
        assert_eq!(alone, batched, "{text}");
        kinds.extend(alone.iter().map(|e| e.chars().take(12).collect::<String>()));
    }
    // Taken, refused and told: each way out was tried.
    assert!(kinds.len() >= 4, "{kinds:?}");
}
