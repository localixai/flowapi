//! What the peer does with what is sent and what arrives: ids, answers, giving up, cancelling,
//! batches answered whole, messages that are none, and the end of a connection. The protocol is
//! the small one (`tests/out/mini`), its two sides joined by hand.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "an event of another kind fails the test by panicking"
)]

// As it was printed: `print.rs` holds it to its bytes.
#[rustfmt::skip]
#[path = "out/mini/mod.rs"]
mod mini;

use mini::rpc::{Id, Issue, Key, Sent, Unread};
use mini::{Client, Error, Event, Failure, Peer, Server, client, errors, meta, server, types};
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Got = Result<f64, Failure>;

fn client() -> Peer<Client, Server, Got> {
    Peer::new()
}

fn server() -> Peer<Server, Client, Got> {
    Peer::new()
}

fn add(a: f64, b: f64) -> types::AddParams {
    types::AddParams::new(a, b)
}

fn sum(sum: f64) -> types::AddResult {
    types::AddResult::new(sum)
}

fn ask(peer: &mut Peer<Client, Server, Got>) -> Sent {
    peer.request::<server::MathAdd>(&add(1.0, 2.0), |answer| answer.map(|r| r.sum))
        .expect("JSON")
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON is sent")
}

/// The one request a text holds, and its reply.
fn taken(
    peer: &mut Peer<Server, Client, Got>,
    text: &str,
) -> (types::AddParams, mini::Reply<server::MathAdd>) {
    match peer.receive(text).next() {
        Some(Event::Request(server::Request::MathAdd(params, reply))) => (params, reply),
        other => panic!("not an add: {other:?}"),
    }
}

// req: jsonrpc-2.0.request-object.jsonrpc
// req: jsonrpc-2.0.request-object.jsonrpc.must-exactly-2-0
// req: jsonrpc-2.0.response-object.jsonrpc
// req: jsonrpc-2.0.response-object.jsonrpc.must-exactly-2-0
// req: jsonrpc-2.0.response-object.result
// req: jsonrpc-2.0.response-object.result.required-member-success
// req: jsonrpc-2.0.response-object.id.required-member
#[test]
fn a_request_is_answered_with_its_type() {
    let (mut here, mut there) = (client(), server());
    let sent = ask(&mut here);
    assert_eq!(
        json(&sent.text),
        json!({"jsonrpc": "2.0", "id": 1, "method": "math/add", "params": {"a": 1.0, "b": 2.0}})
    );
    let (params, reply) = taken(&mut there, &sent.text);
    assert_eq!(params, add(1.0, 2.0));
    let answer = reply.result(&sum(3.0));
    let text = there.respond(answer).expect("sent at once");
    let events: Vec<_> = here.receive(&text).collect();
    assert!(
        matches!(events.as_slice(), [Event::Answer(Ok(sum))] if *sum == 3.0),
        "{events:?}"
    );
    assert_eq!(here.in_flight(), 0);
}

// req: jsonrpc-2.0.request-object.id.should-value-normally-not-null-1-numbers — the peer's own
// ids are whole numbers, from 1
#[test]
fn ids_are_whole_numbers_never_used_twice() {
    let mut here = client();
    let ids: Vec<u64> = (0..3).map(|_| ask(&mut here).id).collect();
    assert_eq!(ids, [1, 2, 3]);
}

// req: jsonrpc-2.0.batch.should-client-match-contexts-between-set-request
#[test]
fn a_batch_of_answers_finds_its_requests_by_id() {
    let mut here: Peer<Client, Server, (u64, Got)> = Peer::new();
    for n in 1..=2 {
        let _ = here
            .request::<server::MathAdd>(&add(0.0, 0.0), move |a| (n, a.map(|r| r.sum)))
            .expect("JSON");
    }
    let text = r#"[{"jsonrpc":"2.0","id":2,"result":{"sum":20}},{"jsonrpc":"2.0","id":1,"result":{"sum":10}}]"#;
    let answers: Vec<_> = here
        .receive(text)
        .filter_map(|e| match e {
            Event::Answer(answer) => Some(answer),
            Event::Request(_)
            | Event::Notification(_)
            | Event::Cancelled(_)
            | Event::Send(_)
            | Event::Issue(_) => None,
        })
        .collect();
    assert_eq!(answers, [(2, Ok(20.0)), (1, Ok(10.0))]);
}

// req: jsonrpc-2.0.error-object.32603 — what a host that fails answers with
// req: jsonrpc-2.0.error-object.message.should-message-limited-concise-single-sentence
#[test]
fn a_host_that_fails_answers_with_an_internal_error() {
    let (mut here, mut there) = (client(), server());
    let sent = ask(&mut here);
    let (_, reply) = taken(&mut there, &sent.text);
    let error = Error::new(mini::rpc::INTERNAL_ERROR, "Internal error");
    let text = there.respond(reply.error(&error)).expect("sent at once");
    assert_eq!(
        json(&text),
        json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "Internal error"}})
    );
}

// req: jsonrpc-2.0.error-object.code
// req: jsonrpc-2.0.error-object.message
// req: jsonrpc-2.0.error-object.data
// req: jsonrpc-2.0.error-object.must-rpc-call-encounters-error-response-object
// req: jsonrpc-2.0.response-object.error
// req: jsonrpc-2.0.response-object.error.required-member-error
// req: jsonrpc-2.0.response-object.result.must-not-member-exist-error-invoking-method
// req: jsonrpc-2.0.response-object.error.must-not-member-exist-no-error-triggered-during
#[test]
fn an_error_comes_back_with_its_data() {
    let (mut here, mut there) = (client(), server());
    let sent = ask(&mut here);
    let (_, reply) = taken(&mut there, &sent.text);
    let limit = types::Limit::new(2.0);
    let error = errors::OVER_THE_LIMIT.error(&limit).expect("JSON");
    let text = there.respond(reply.error(&error)).expect("sent at once");
    let Some(Event::Answer(Err(Failure::Refused(error)))) = here.receive(&text).next() else {
        panic!("not refused");
    };
    assert_eq!(
        errors::OVER_THE_LIMIT.read(&error).expect("a limit"),
        Some(limit)
    );
    assert_eq!(errors::BUSY.read(&error).expect("another code"), None);
}

// req: jsonrpc-2.0.response-object.must-either-result-member-error-member-included
// req: jsonrpc-2.0.response-object.error.must-value-member-object-defined-section-5
// req: jsonrpc-2.0.error-object.code.must-integer
#[test]
fn an_answer_of_another_type_is_an_answer_that_cannot_be_read() {
    for text in [
        r#"{"jsonrpc":"2.0","id":1,"result":{"sum":"three"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"sum":3},"error":{"code":1,"message":"x"}}"#,
        r#"{"id":1,"result":{"sum":3}}"#,
        // What a server in JavaScript writes for a result that is `undefined`.
        r#"{"jsonrpc":"2.0","id":1}"#,
        r#"[{"jsonrpc":"2.0","id":1}]"#,
    ] {
        let mut here = client();
        let _ = ask(&mut here);
        let events: Vec<_> = here.receive(text).collect();
        assert!(
            matches!(
                events.as_slice(),
                [Event::Answer(Err(Failure::Unreadable(_)))]
            ),
            "{text}: {events:?}"
        );
    }
    // An error with no code is still the end of its request.
    let mut here = client();
    let _ = ask(&mut here);
    let text = r#"{"jsonrpc":"2.0","id":1,"error":"no"}"#;
    let Some(Event::Answer(Err(Failure::Refused(error)))) = here.receive(text).next() else {
        panic!("not refused");
    };
    assert_eq!(error.data, Some(json!("no")));
}

#[test]
fn an_answer_to_nothing_is_told_and_not_answered() {
    let mut here = client();
    let stray = r#"{"jsonrpc":"2.0","id":7,"result":1}"#;
    let events: Vec<_> = here.receive(stray).collect();
    assert!(matches!(events.as_slice(), [Event::Issue(Issue::Answer(id))] if id == "7"));
    // The other side could not read what it was sent: it names no request.
    let unread = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
    let events: Vec<_> = here.receive(unread).collect();
    assert!(matches!(events.as_slice(), [Event::Issue(Issue::Error(e))] if e.code == -32700));
}

// req: jsonrpc-2.0.request-object.id
// req: jsonrpc-2.0.request-object.id.must-identifier-established-client-contain-string-number
// req: jsonrpc-2.0.request-object.must-server-reply-same-value-response-object
// req: jsonrpc-2.0.response-object.id
// req: jsonrpc-2.0.response-object.id.must-same-value-id-member-request-object
#[test]
fn an_id_comes_back_as_it_was_sent() {
    for id in [
        "1",
        "\"1\"",
        "null",
        "-7",
        "1.5",
        "123456789012345678901234567890",
        "\"é\"",
    ] {
        let mut there = server();
        let text = format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"math/add","params":{{"a":1,"b":2}}}}"#
        );
        let (_, reply) = taken(&mut there, &text);
        assert_eq!(reply.id().as_json(), id);
        let answer = there.respond(reply.result(&sum(3.0)));
        let answer = answer.expect("sent at once");
        assert!(answer.contains(&format!("\"id\":{id},")), "{answer}");
    }
    // No other value is an id: the request cannot be told, and is answered with `null`.
    for id in ["true", "[1]", "{}"] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"math/add","params":{{}}}}"#);
        let Some(Event::Send(text)) = server().receive(&text).next() else {
            panic!("not answered");
        };
        assert_eq!(json(&text)["id"], Value::Null);
        assert_eq!(json(&text)["error"]["code"], json!(-32600));
    }
}

// req: jsonrpc-2.0.parameter-structures.must-present-parameters-rpc-call-provided-structured
// req: jsonrpc-2.0.request-object.params.may-member-omitted
// req: jsonrpc-2.0.error-object.32602
// req: jsonrpc-2.0.parameter-structures.may-absence-expected-names-result-error-being
#[test]
fn params_are_an_object_or_an_array_or_left_out() {
    // `math/stats` may be sent none.
    let mut here = client();
    let sent = here
        .request::<server::MathStats>(&None, |answer| answer.map(|_| 0.0))
        .expect("JSON");
    assert_eq!(
        json(&sent.text),
        json!({"jsonrpc": "2.0", "id": 1, "method": "math/stats"})
    );
    for text in [
        sent.text.as_str(),
        r#"{"jsonrpc":"2.0","id":1,"method":"math/stats","params":null}"#,
    ] {
        let event = server().receive(text).next();
        assert!(
            matches!(
                event,
                Some(Event::Request(server::Request::MathStats(None, _)))
            ),
            "{event:?}"
        );
    }
    let code = |params: &str| {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"math/add"{params}}}"#);
        match server().receive(&text).next() {
            Some(Event::Send(text)) => json(&text)["error"]["code"].clone(),
            other => panic!("not refused: {other:?}"),
        }
    };
    assert_eq!(code(r#","params":1"#), json!(-32600));
    assert_eq!(code(r#","params":{"a":1}"#), json!(-32602));
    assert_eq!(code(""), json!(-32602));
}

#[test]
fn a_request_given_up_on_is_cancelled_and_its_late_answer_is_no_surprise() {
    let (mut here, mut there) = (client(), server());
    let sent = ask(&mut here);
    let (_, reply) = taken(&mut there, &sent.text);
    let (got, tell) = here.give_up(sent.id).expect("it is in flight");
    assert_eq!(got, Err(Failure::GivenUp));
    assert_eq!(here.give_up(sent.id), None);
    let tell = tell.expect("the protocol has a cancel");
    assert_eq!(
        json(&tell),
        json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 1}})
    );
    let Some(Event::Cancelled(id)) = there.receive(&tell).next() else {
        panic!("not cancelled");
    };
    assert_eq!(&id, reply.id());
    let error = errors::REQUEST_CANCELLED.error(&()).expect("JSON");
    let text = there.respond(reply.error(&error)).expect("sent at once");
    assert_eq!(
        json(&text),
        json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32800, "message": "Request cancelled"}})
    );
    assert!(here.receive(&text).next().is_none());
    // It is answered now: there is nothing left to cancel.
    assert!(there.receive(&tell).next().is_none());
}

// req: jsonrpc-2.0.batch.may-response-objects-being-returned-batch-call
// req: jsonrpc-2.0.batch.may-server-process-batch-rpc-call-set
#[test]
fn a_batch_is_answered_once_all_of_it_is() {
    let mut there = server();
    let text = r#"[
        {"jsonrpc":"2.0","id":"a","method":"math/add","params":{"a":1,"b":2}},
        {"jsonrpc":"2.0","id":"b","method":"nothing"},
        {"jsonrpc":"2.0","method":"math/reset","params":{"to":0}},
        {"jsonrpc":"2.0","id":"c","method":"math/add","params":{"a":3,"b":4}}
    ]"#;
    let mut replies = Vec::new();
    let mut resets = 0;
    for event in there.receive(text) {
        match event {
            Event::Request(server::Request::MathAdd(params, reply)) => {
                replies.push((params, reply))
            }
            Event::Notification(server::Notification::MathReset(_)) => resets += 1,
            other @ (Event::Request(_)
            | Event::Answer(_)
            | Event::Cancelled(_)
            | Event::Send(_)
            | Event::Issue(_)) => panic!("not of the batch: {other:?}"),
        }
    }
    assert_eq!((replies.len(), resets), (2, 1));
    let mut sent = Vec::new();
    // Answered out of order.
    for (params, reply) in replies.into_iter().rev() {
        let answer = reply.result(&sum(params.a + params.b));
        sent.push(there.respond(answer));
    }
    assert_eq!(sent.first(), Some(&None));
    let all = json(sent.pop().flatten().expect("the batch's answers").as_str());
    let ids: Vec<&Value> = all
        .as_array()
        .expect("a batch")
        .iter()
        .map(|a| &a["id"])
        .collect();
    assert_eq!(ids, [&json!("b"), &json!("c"), &json!("a")]);
}

#[test]
fn a_notification_that_cannot_be_taken_is_told() {
    let mut there = server();
    let unknown = r#"{"jsonrpc":"2.0","method":"math/none"}"#;
    let events: Vec<_> = there.receive(unknown).collect();
    assert!(
        matches!(events.as_slice(), [Event::Issue(Issue::Notification { method, why: Unread::Method })] if method == "math/none"),
        "{events:?}"
    );
    let params = r#"{"jsonrpc":"2.0","method":"math/reset","params":{"to":"zero"}}"#;
    let events: Vec<_> = there.receive(params).collect();
    assert!(
        matches!(
            events.as_slice(),
            [Event::Issue(Issue::Notification {
                why: Unread::Params(_),
                ..
            })]
        ),
        "{events:?}"
    );
}

#[test]
fn the_end_answers_what_is_in_flight_in_order() {
    let mut here: Peer<Client, Server, u64> = Peer::new();
    for n in 0..3 {
        let _ = here
            .request::<server::MathAdd>(&add(0.0, 0.0), move |answer| {
                assert_eq!(answer, Err(Failure::Closed));
                n
            })
            .expect("JSON");
    }
    assert_eq!(here.close().collect::<Vec<_>>(), [0, 1, 2]);
}

#[test]
fn a_meta_key_has_its_type() {
    let mut map = BTreeMap::new();
    meta::ExtTrace::set(&mut map, &String::from("t1")).expect("JSON");
    assert_eq!(map.get("ext/trace"), Some(&json!("t1")));
    assert_eq!(
        meta::ExtTrace::get(&map).expect("a string"),
        Some(String::from("t1"))
    );
    assert_eq!(meta::ExtVersion::get(&map).expect("nothing"), None);
    map.insert(String::from("ext/version"), json!("one"));
    assert!(meta::ExtVersion::get(&map).is_err());
}

#[test]
fn a_notification_reaches_its_side() {
    let there = server();
    let line = types::LogLine::new(String::from("\"params\":null}"));
    let text = there.notify::<client::LogLine>(&line).expect("JSON");
    let event = client().receive(&text).next();
    assert!(
        matches!(&event, Some(Event::Notification(client::Notification::LogLine(l))) if *l == line),
        "{event:?}"
    );
}

/// A peer, its replies and its answers go to another thread.
#[test]
fn its_parts_can_be_sent_to_a_thread() {
    fn sent<T: Send + 'static>() {}
    sent::<Peer<Client, Server, Got>>();
    sent::<mini::Reply<server::MathAdd>>();
    sent::<mini::Response>();
    sent::<Event<client::Request, client::Notification, Got>>();
    sent::<(Error, Id)>();
}

/// serde reads an array as a struct's members by position; JSON-RPC has no such message.
#[test]
fn an_array_is_no_message_and_no_error() {
    let text = r#"[["2.0",1,"math/add",{"a":1,"b":2}]]"#;
    let Some(Event::Send(text)) = server().receive(text).next() else {
        panic!("not answered");
    };
    assert_eq!(json(&text)[0]["error"]["code"], json!(-32600));
    let mut here = client();
    let _ = ask(&mut here);
    let text = r#"{"jsonrpc":"2.0","id":1,"error":[-32001,"x"]}"#;
    let Some(Event::Answer(Err(Failure::Refused(error)))) = here.receive(text).next() else {
        panic!("not refused");
    };
    assert_eq!(
        (error.code, error.data),
        (-32603, Some(json!([-32001, "x"])))
    );
}

#[test]
fn a_cancel_that_names_no_request_is_told() {
    for params in ["", r#","params":{}"#, r#","params":{"requestId":{}}"#] {
        let text = format!(r#"{{"jsonrpc":"2.0","method":"$/cancel_request"{params}}}"#);
        let event = server().receive(&text).next();
        assert!(
            matches!(event, Some(Event::Issue(Issue::Notification { .. }))),
            "{event:?}"
        );
    }
}
