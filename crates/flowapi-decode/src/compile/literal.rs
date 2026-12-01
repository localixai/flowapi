//! A JSON value written in a schema (`const`, `enum`, `default`) as a JavaScript literal of the
//! same value. JSON's tokens are JavaScript's, with one exception: a key `"__proto__"` in an object
//! literal sets the prototype, so it is written as a computed key. The walk keeps its own stack
//! (G1).

use crate::ir::Lit;
use flowapi::id::NodeId;
use flowapi::json::{Tree, Value};
use std::fmt::Write as _;

/// What is left to write.
enum Step {
    Node(NodeId),
    Text(&'static str),
    Key(String),
}

/// The value at `node` as a literal.
pub(crate) fn literal(tree: &Tree<'_>, node: NodeId) -> Lit {
    let mut text = String::new();
    let mut stack = vec![Step::Node(node)];
    while let Some(step) = stack.pop() {
        match step {
            Step::Text(t) => text.push_str(t),
            Step::Key(k) => text.push_str(&k),
            Step::Node(n) => match tree.value(n) {
                Value::Null => text.push_str("null"),
                Value::Bool(b) => text.push_str(if b { "true" } else { "false" }),
                Value::Number(span) | Value::String(span) => text.push_str(tree.raw(span)),
                Value::Array(_) => {
                    stack.push(Step::Text("]"));
                    for (i, &item) in tree.items(n).iter().enumerate().rev() {
                        stack.push(Step::Node(item));
                        if i > 0 {
                            stack.push(Step::Text(", "));
                        }
                    }
                    text.push('[');
                }
                Value::Object(_) => {
                    stack.push(Step::Text("}"));
                    for (i, m) in tree.members(n).iter().enumerate().rev() {
                        stack.push(Step::Node(m.value));
                        let raw = tree.raw(m.key);
                        let proto = tree.string(m.key).is_some_and(|k| k == "__proto__");
                        let key = if proto {
                            format!("[{raw}]: ")
                        } else {
                            format!("{raw}: ")
                        };
                        stack.push(Step::Key(key));
                        if i > 0 {
                            stack.push(Step::Text(", "));
                        }
                    }
                    text.push('{');
                }
            },
        }
    }
    let compound = matches!(tree.value(node), Value::Array(_) | Value::Object(_));
    let string = match tree.value(node) {
        Value::String(_) => tree.as_str(node).map(|s| s.into_owned()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            None
        }
    };
    Lit {
        text,
        compound,
        string,
    }
}

/// A string as a JavaScript string literal: JSON's escapes, and the two line separators JSON
/// allows bare escaped too, so the text reads the same in any editor.
pub(crate) fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
