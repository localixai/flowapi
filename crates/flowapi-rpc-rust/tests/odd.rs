//! What a protocol may write that ACP does not (`tests/cases/odd.json`): that its module builds is
//! half the test, since its types are named as what is printed around them.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::unwrap_in_result,
    reason = "an event of another kind fails the test by panicking"
)]

// As it was printed: `print.rs` holds it to its bytes.
#[rustfmt::skip]
#[path = "out/odd/mod.rs"]
mod odd;

use odd::a::Notification;
use odd::{Event, Issue, Other, Peer};
use serde_json::{Value, json};

type Here = Peer<odd::A, Other, ()>;

fn sent(text: &str) -> Value {
    match Here::new().receive(text).next() {
        Some(Event::Send(text)) => serde_json::from_str(&text).expect("JSON"),
        other => panic!("not answered: {other:?}"),
    }
}

/// JSON-RPC's params are an object or an array, whatever the method's own type takes and whichever
/// way the text is read.
#[test]
fn params_are_structured_whatever_the_type_takes() {
    for text in [
        r#"{"jsonrpc":"2.0","id":1,"method":"any","params":5}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"any","params":"x"}"#,
        r#"{"params":5,"jsonrpc":"2.0","id":1,"method":"any"}"#,
    ] {
        assert_eq!(sent(text)["error"]["code"], json!(-32600), "{text}");
    }
    for params in ["{}", "[1]"] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"any","params":{params}}}"#);
        let event = Here::new().receive(&text).next();
        assert!(matches!(event, Some(Event::Request(_))), "{event:?}");
    }
}

/// `holds` with these fields, written back.
fn holds(fields: &Value) -> Result<Value, Issue> {
    let text = json!({"jsonrpc": "2.0", "method": "holds", "params": fields}).to_string();
    match Here::new().receive(&text).next() {
        Some(Event::Notification(Notification::Holds(h))) => {
            Ok(serde_json::to_value(h).expect("JSON"))
        }
        Some(Event::Issue(issue)) => Err(issue),
        other => panic!("not taken: {other:?}"),
    }
}

#[test]
fn a_rule_is_kept_by_a_property_merged_from_two() {
    assert_eq!(holds(&json!({"merged": 7})), Ok(json!({})));
    assert_eq!(holds(&json!({"merged": "x"})), Ok(json!({"merged": "x"})));
}

#[test]
fn a_tuple_too_long_is_refused_and_not_cut() {
    assert_eq!(holds(&json!({"pair": [1.0, 2.0, 3.0]})), Ok(json!({})));
    assert_eq!(holds(&json!({"pair": [1.0]})), Ok(json!({})));
    let two = json!({"pair": [1.0, 2.0]});
    assert_eq!(holds(&two), Ok(two.clone()));
}

#[test]
fn a_type_named_as_what_is_printed_around_it_is_read() {
    let text = r#"{"jsonrpc":"2.0","method":"d","params":{"a":[1,2]}}"#;
    let event = Here::new().receive(text).next();
    assert!(
        matches!(event, Some(Event::Notification(Notification::D(_)))),
        "{event:?}"
    );
    assert_eq!(holds(&json!({"d": 7})), Ok(json!({"d": {}})));
}

/// `skip-invalid-items` on what is not always an array is said to be left out when the module is
/// written (`tests/out/odd/diagnostics.txt`), and the property read strictly.
#[test]
fn an_array_among_other_types_is_read_strictly() {
    assert!(holds(&json!({"either": ["a"]})).is_ok());
    assert!(holds(&json!({"either": ["a", 1]})).is_err());
}
