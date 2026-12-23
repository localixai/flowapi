//! What each property with a tolerance rule is read as ([`Rule`]), worked out from its schema:
//! what a target is told, so that none works it out again. The marks are what ACP's own Rust
//! types do when they deserialize, and so is what stands in a value's place:
//!
//! - A value refused (`default-on-error`): the schema's own `default` where it writes one; else,
//!   for an optional property, the property left out; else the empty value of the one type the
//!   schema names, `[]` or `{}`. A property that is absent is read as without the rule: a
//!   required one is still an error.
//! - An item refused (`skip-invalid-items`): left out, the others kept in order.
//! - `null` (`default-on-null`): the schema's `default`, or the empty value of its one type.
//!
//! A rule with nothing to stand in the value's place, or `skip-invalid-items` on a schema with no
//! `items` of its own, is a warning, and the property is read strictly.

use crate::model::Rule;
use crate::protocol::Protocol;
use flowapi::graph::Origin;
use flowapi::id::NodeId;
use flowapi::json::{Tree, Value};
use flowapi::{Diagnostics, Documents};

/// How one property is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The property's schema.
    pub schema: Origin,
    /// What a value its schema refuses is read as; `None`: it is an error.
    pub refused: Option<Instead>,
    /// Whether the items of its array their schema refuses are left out.
    pub skip_items: bool,
    /// What `null` is read as, as JSON; `None`: as its schema says.
    pub null: Option<String>,
}

/// What stands in a value's place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instead {
    /// Nothing: the property is left out.
    Absent,
    /// This JSON.
    Value(String),
}

/// How each property with a rule is read, in document order.
#[must_use]
pub fn readings(docs: &Documents<'_>, protocol: &Protocol) -> (Vec<Reading>, Diagnostics) {
    let mut out: Vec<Reading> = Vec::new();
    let mut diags = Diagnostics::default();
    for t in protocol.tolerances() {
        let Some(tree) = docs.get(t.schema.doc).map(|d| &d.tree) else {
            continue;
        };
        let schema = t.schema.node;
        let value = || default_of(tree, schema).or_else(|| empty(tree, schema));
        // The rules of one property stand together.
        if out.last().is_none_or(|r| r.schema != t.schema) {
            out.push(Reading {
                schema: t.schema,
                refused: None,
                skip_items: false,
                null: None,
            });
        }
        let Some(reading) = out.last_mut() else {
            continue;
        };
        let missing = match t.rule {
            Rule::DefaultOnError => {
                reading.refused = match default_of(tree, schema) {
                    Some(json) => Some(Instead::Value(json)),
                    None if !required(tree, t.object.node, &t.property) => Some(Instead::Absent),
                    None => empty(tree, schema).map(Instead::Value),
                };
                reading.refused.is_none()
            }
            Rule::SkipInvalidItems => {
                reading.skip_items = tree.get(schema, "items").is_some();
                !reading.skip_items
            }
            Rule::DefaultOnNull => {
                reading.null = value();
                reading.null.is_none()
            }
        };
        if missing {
            let why = match t.rule {
                Rule::SkipInvalidItems => "its schema has no `items` of its own",
                Rule::DefaultOnError | Rule::DefaultOnNull => {
                    "it has no `default`, and no single type `array` or `object`"
                }
            };
            let message = format!(
                "`{}` is to be read in spite of its value, but {why}; it is read strictly",
                t.property
            );
            diags.warn("rpc.tolerance", docs.loc(t.schema.doc, schema), message);
        }
    }
    (out, diags)
}

/// Whether an object schema requires a property.
fn required(tree: &Tree<'_>, object: NodeId, property: &str) -> bool {
    tree.get(object, "required").is_some_and(|r| {
        (tree.items(r).iter()).any(|&n| tree.as_str(n).is_some_and(|s| s == property))
    })
}

/// The schema's own `default`, as JSON.
fn default_of(tree: &Tree<'_>, schema: NodeId) -> Option<String> {
    tree.get(schema, "default").map(|n| json(tree, n))
}

/// The empty value of the one type the schema names, `null` aside.
fn empty(tree: &Tree<'_>, schema: NodeId) -> Option<String> {
    let t = tree.get(schema, "type")?;
    let names = match tree.value(t) {
        Value::Array(_) => tree.items(t).to_vec(),
        Value::String(_) => vec![t],
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => return None,
    };
    let mut one = None;
    for name in names {
        let name = tree.as_str(name)?;
        if name != "null" && one.replace(name).is_some() {
            return None;
        }
    }
    match one.as_deref() {
        Some("array") => Some(String::from("[]")),
        Some("object") => Some(String::from("{}")),
        Some(_) | None => None,
    }
}

/// What is still to be written of a value.
enum Part {
    Node(NodeId),
    Text(&'static str),
    Key(flowapi::json::Span),
}

/// A value as compact JSON, its tokens as written. The stack is a list, so a value nested as deep
/// as the reader takes is written too (G1).
fn json(tree: &Tree<'_>, node: NodeId) -> String {
    let mut out = String::new();
    let mut left = vec![Part::Node(node)];
    while let Some(part) = left.pop() {
        let node = match part {
            Part::Text(text) => {
                out.push_str(text);
                continue;
            }
            Part::Key(span) => {
                out.push_str(tree.raw(span));
                continue;
            }
            Part::Node(node) => node,
        };
        match tree.value(node) {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if b { "true" } else { "false" }),
            Value::Number(span) | Value::String(span) => out.push_str(tree.raw(span)),
            Value::Array(_) => {
                out.push('[');
                left.push(Part::Text("]"));
                for (n, &item) in tree.items(node).iter().enumerate().rev() {
                    left.push(Part::Node(item));
                    left.extend((n > 0).then_some(Part::Text(",")));
                }
            }
            Value::Object(_) => {
                out.push('{');
                left.push(Part::Text("}"));
                for (n, m) in tree.members(node).iter().enumerate().rev() {
                    left.extend([Part::Node(m.value), Part::Text(":"), Part::Key(m.key)]);
                    left.extend((n > 0).then_some(Part::Text(",")));
                }
            }
        }
    }
    out
}
