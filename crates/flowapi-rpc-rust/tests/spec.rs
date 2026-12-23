//! JSON-RPC 2.0's own examples (section 7), word for word: a server of their methods is sent each
//! text of the client's and answers with the server's. An answer is compared as JSON, a batch's
//! answers in any order, as section 6 allows.
#![expect(
    clippy::expect_used,
    reason = "a text that is not JSON fails the test by panicking"
)]

// As it was printed: `print.rs` holds it to its bytes.
#[rustfmt::skip]
/// Taken in as a build script's output is, from `OUT_DIR`; the other tests declare theirs by `mod`.
mod spec {
    include!("out/spec/mod.rs");
}

use serde_json::Value;
use spec::server::{Notification, Request};
use spec::types::Subtract;
use spec::{Event, Other, Peer, Server};

/// What the examples' server sends back to a text; the notifications it took are counted.
fn answers(text: &str) -> (Vec<Value>, usize) {
    let mut peer: Peer<Server, Other, ()> = Peer::new();
    let (mut sent, mut taken) = (Vec::new(), 0);
    let events: Vec<_> = peer.receive(text).collect();
    for event in events {
        let response = match event {
            Event::Request(Request::Subtract(params, reply)) => {
                let (a, b) = match params {
                    Subtract::Array((a, b)) => (a, b),
                    Subtract::Object(by_name) => (by_name.minuend, by_name.subtrahend),
                };
                reply.result(&(a - b))
            }
            Event::Request(Request::Sum(numbers, reply)) => reply.result(&numbers.iter().sum()),
            Event::Request(Request::GetData(_, reply)) => {
                reply.result(&vec![Value::from("hello"), Value::from(5)])
            }
            Event::Notification(
                Notification::Update(_) | Notification::NotifyHello(_) | Notification::NotifySum(_),
            ) => {
                taken += 1;
                continue;
            }
            Event::Send(text) => {
                sent.push(text);
                continue;
            }
            Event::Issue(_) => continue,
            Event::Answer(()) | Event::Cancelled(_) => {
                assert_eq!("an answer or a cancel", "", "the examples hold none");
                continue;
            }
        };
        sent.extend(peer.respond(response));
    }
    let sent = sent
        .iter()
        .map(|t| serde_json::from_str(t).expect("JSON is sent"))
        .collect();
    (sent, taken)
}

/// Numbers as the examples write them: `19.0` is `19`.
fn plain(value: &Value) -> Value {
    match value {
        Value::Number(n) => n
            .as_f64()
            .map_or_else(|| value.clone(), |f| Value::from(format!("{f}"))),
        Value::Array(items) => {
            let mut items: Vec<Value> = items.iter().map(plain).collect();
            items.sort_by_key(Value::to_string);
            Value::from(items)
        }
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), plain(v))).collect(),
        Value::Null | Value::Bool(_) | Value::String(_) => value.clone(),
    }
}

/// `sent` is answered with exactly `expected`, or with nothing.
fn exchange(sent: &str, expected: Option<&str>) {
    let (answers, _) = answers(sent);
    let answers: Vec<Value> = answers.iter().map(plain).collect();
    let expected: Vec<Value> = expected
        .iter()
        .map(|t| plain(&serde_json::from_str(t).expect("the specification's JSON")))
        .collect();
    assert_eq!(answers, expected, "{sent}");
}

// req: jsonrpc-2.0.request-object.method
// req: jsonrpc-2.0.request-object.params
// req: jsonrpc-2.0.parameter-structures.must-position-params-array-containing-values-server
#[test]
fn positional_parameters() {
    exchange(
        r#"{"jsonrpc": "2.0", "method": "subtract", "params": [42, 23], "id": 1}"#,
        Some(r#"{"jsonrpc": "2.0", "result": 19, "id": 1}"#),
    );
    exchange(
        r#"{"jsonrpc": "2.0", "method": "subtract", "params": [23, 42], "id": 2}"#,
        Some(r#"{"jsonrpc": "2.0", "result": -19, "id": 2}"#),
    );
}

// req: jsonrpc-2.0.parameter-structures.must-name-params-object-member-names-match
// req: jsonrpc-2.0.parameter-structures.must-names-match-exactly-including-case-method
#[test]
fn named_parameters() {
    exchange(
        r#"{"jsonrpc": "2.0", "method": "subtract", "params": {"subtrahend": 23, "minuend": 42}, "id": 3}"#,
        Some(r#"{"jsonrpc": "2.0", "result": 19, "id": 3}"#),
    );
    exchange(
        r#"{"jsonrpc": "2.0", "method": "subtract", "params": {"minuend": 42, "subtrahend": 23}, "id": 4}"#,
        Some(r#"{"jsonrpc": "2.0", "result": 19, "id": 4}"#),
    );
}

// req: jsonrpc-2.0.notification.must-not-server-reply-notification-including-within-batch
#[test]
fn a_notification_is_not_answered() {
    let known = r#"{"jsonrpc": "2.0", "method": "update", "params": [1,2,3,4,5]}"#;
    assert_eq!(answers(known), (vec![], 1));
    let unknown = r#"{"jsonrpc": "2.0", "method": "foobar"}"#;
    assert_eq!(answers(unknown), (vec![], 0));
    // Section 4.1: the client is told of no error either.
    let other_params = r#"{"jsonrpc": "2.0", "method": "update", "params": {"a": 1}}"#;
    assert_eq!(answers(other_params), (vec![], 0));
}

// req: jsonrpc-2.0.error-object.32601
// req: jsonrpc-2.0.response-object.must-rpc-call-made-server-reply-response
#[test]
fn a_method_that_is_not_there() {
    exchange(
        r#"{"jsonrpc": "2.0", "method": "foobar", "id": "1"}"#,
        Some(
            r#"{"jsonrpc": "2.0", "error": {"code": -32601, "message": "Method not found"}, "id": "1"}"#,
        ),
    );
}

// req: jsonrpc-2.0.error-object.32700
// req: jsonrpc-2.0.response-object.id.must-error-detecting-id-request-object-e
#[test]
fn invalid_json() {
    exchange(
        r#"{"jsonrpc": "2.0", "method": "foobar, "params": "bar", "baz]"#,
        Some(
            r#"{"jsonrpc": "2.0", "error": {"code": -32700, "message": "Parse error"}, "id": null}"#,
        ),
    );
    exchange(
        r#"[
  {"jsonrpc": "2.0", "method": "sum", "params": [1,2,4], "id": "1"},
  {"jsonrpc": "2.0", "method"
]"#,
        Some(
            r#"{"jsonrpc": "2.0", "error": {"code": -32700, "message": "Parse error"}, "id": null}"#,
        ),
    );
}

// req: jsonrpc-2.0.error-object.32600
#[test]
fn an_invalid_request() {
    exchange(
        r#"{"jsonrpc": "2.0", "method": 1, "params": "bar"}"#,
        Some(
            r#"{"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null}"#,
        ),
    );
}

// req: jsonrpc-2.0.batch.must-batch-rpc-call-itself-fails-recognized
#[test]
fn an_empty_batch() {
    exchange(
        "[]",
        Some(
            r#"{"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null}"#,
        ),
    );
}

#[test]
fn an_invalid_batch() {
    exchange(
        "[1]",
        Some(
            r#"[
  {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null}
]"#,
        ),
    );
    exchange(
        "[1,2,3]",
        Some(
            r#"[
  {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null},
  {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null},
  {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null}
]"#,
        ),
    );
}

// req: jsonrpc-2.0.batch.should-response-object-exist-each-request-object
#[test]
fn a_batch() {
    exchange(
        r#"[
        {"jsonrpc": "2.0", "method": "sum", "params": [1,2,4], "id": "1"},
        {"jsonrpc": "2.0", "method": "notify_hello", "params": [7]},
        {"jsonrpc": "2.0", "method": "subtract", "params": [42,23], "id": "2"},
        {"foo": "boo"},
        {"jsonrpc": "2.0", "method": "foo.get", "params": {"name": "myself"}, "id": "5"},
        {"jsonrpc": "2.0", "method": "get_data", "id": "9"}
    ]"#,
        Some(
            r#"[
        {"jsonrpc": "2.0", "result": 7, "id": "1"},
        {"jsonrpc": "2.0", "result": 19, "id": "2"},
        {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null},
        {"jsonrpc": "2.0", "error": {"code": -32601, "message": "Method not found"}, "id": "5"},
        {"jsonrpc": "2.0", "result": ["hello", 5], "id": "9"}
    ]"#,
        ),
    );
}

// req: jsonrpc-2.0.batch.must-not-no-response-objects-contained-within-response
#[test]
fn a_batch_of_notifications_is_not_answered() {
    let sent = r#"[
        {"jsonrpc": "2.0", "method": "notify_sum", "params": [1,2,4]},
        {"jsonrpc": "2.0", "method": "notify_hello", "params": [7]}
    ]"#;
    assert_eq!(answers(sent), (vec![], 2));
}
