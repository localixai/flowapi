//! A protocol's tolerance rules (ACP's `x-deserialize-*`) as a decoder applies them. A rule is
//! written on a property's schema; it governs that schema wherever it is evaluated.
//!
//! The marks are what ACP's own Rust types do when they deserialize: the schema is generated from
//! them, and each mark is written beside the deserializer that behaves so. ACP's TypeScript SDK
//! does the same by hand. What each rule does, from those two sources:
//!
//! - `x-deserialize-default-on-error`: a value the property's schema refuses is read as the
//!   property's default, and the message is read on. The default is the schema's own `default`
//!   where it writes one (`InitializeResponse.capabilities`: `{}`); otherwise, for an optional
//!   property, the property left out (the Rust field is an `Option`, read as `None`); otherwise
//!   the empty value of the one type the schema names, `[]` or `{}` (the Rust field's `Default`,
//!   as the SDK's `requiredDefaultOnError(…, () => [])`). A property that is absent is read as
//!   without the rule: a required one is still an error.
//! - `x-deserialize-skip-invalid-items`: an item of the array its `items` schema refuses is
//!   dropped, the others kept in order. The array's other keywords (`minItems`, `maxItems`,
//!   `uniqueItems`, `contains`) are checked on the array as sent; a value that is not an array is
//!   refused as without the rule, then `default-on-error` applies if it is there too.
//! - `x-deserialize-default-on-null`: `null` is read as the property's default: its `default`, or
//!   the empty value of its one type (the Rust field's `Default`, never `None`: the SDK's
//!   `defaultOnNull(…, () => [])`). Any other value, and a missing key, is read as without the
//!   rule.
//!
//! A rule with no default to fall back to, or `skip-invalid-items` on a schema without its own
//! `items`, is a warning at generation, and the property is read strictly.

use crate::compile::Compiler;
use crate::ir::{Fallback, Lenient, Lit, Types};
use flowapi::id::{DocId, NodeId};
use flowapi::json::{Tree, Value};
use flowapi::schema::Resource;
use flowapi_rpc::{Protocol, Rule};
use std::collections::HashMap;

/// The rules on each property schema.
#[derive(Debug, Default)]
pub(crate) struct Rules {
    by_schema: HashMap<(DocId, NodeId), Set>,
}

/// The rules on one schema.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Set(u8);

impl Set {
    const ON_ERROR: u8 = 1;
    const SKIP_INVALID: u8 = 2;
    const ON_NULL: u8 = 4;

    fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }
}

impl Rules {
    /// The rules a protocol writes.
    pub(crate) fn of(protocol: &Protocol) -> Self {
        let mut by_schema: HashMap<(DocId, NodeId), Set> = HashMap::new();
        for t in protocol.tolerances() {
            let bit = match t.rule {
                Rule::DefaultOnError => Set::ON_ERROR,
                Rule::SkipInvalidItems => Set::SKIP_INVALID,
                Rule::DefaultOnNull => Set::ON_NULL,
            };
            let set = by_schema.entry((t.schema.doc, t.schema.node)).or_default();
            set.0 |= bit;
        }
        Self { by_schema }
    }

    fn get(&self, doc: DocId, node: NodeId) -> Set {
        self.by_schema
            .get(&(doc, node))
            .copied()
            .unwrap_or_default()
    }
}

impl Compiler<'_, '_> {
    /// Whether the schema being compiled drops the items its `items` refuses.
    pub(crate) fn skips_invalid_items(&self, scope: &Resource) -> bool {
        self.rules()
            .get(scope.doc, scope.node)
            .has(Set::SKIP_INVALID)
    }

    /// What the rules on the schema of property `key` of the object schema `scope` make of a
    /// refused value and of `null`.
    pub(crate) fn lenient(
        &mut self,
        tree: &Tree<'_>,
        scope: &Resource,
        key: &str,
        schema: NodeId,
    ) -> Lenient {
        let set = self.rules().get(scope.doc, schema);
        let mut lenient = Lenient::default();
        if set.has(Set::SKIP_INVALID) && tree.get(schema, "items").is_none() {
            let message = format!(
                "`x-deserialize-skip-invalid-items` on `{key}` needs `items` on the property's \
                 own schema; its items are read strictly"
            );
            self.warn(scope.doc, schema, "decode.tolerance", message);
        }
        if set.has(Set::ON_ERROR) {
            let required = tree.get(scope.node, "required").is_some_and(|r| {
                tree.items(r)
                    .iter()
                    .any(|&n| tree.as_str(n).is_some_and(|s| s == key))
            });
            lenient.on_error = match default_of(tree, schema) {
                Some(lit) => Some(Fallback::Value(lit)),
                None if !required => Some(Fallback::Drop),
                None => empty(tree, schema).map(Fallback::Value),
            };
            if lenient.on_error.is_none() {
                self.no_default(scope, schema, key, "default-on-error");
            }
        }
        if set.has(Set::ON_NULL) {
            lenient.on_null = default_of(tree, schema).or_else(|| empty(tree, schema));
            if lenient.on_null.is_none() {
                self.no_default(scope, schema, key, "default-on-null");
            }
        }
        lenient
    }

    fn no_default(&mut self, scope: &Resource, schema: NodeId, key: &str, rule: &str) {
        let message = format!(
            "`x-deserialize-{rule}` on `{key}` has no default to read in place of the value: no \
             `default`, and no single type `array` or `object`; the property is read strictly"
        );
        self.warn(scope.doc, schema, "decode.tolerance", message);
    }
}

/// The schema's own `default`.
fn default_of(tree: &Tree<'_>, schema: NodeId) -> Option<Lit> {
    tree.get(schema, "default")
        .map(|n| crate::compile::literal_of(tree, n))
}

/// The empty value of the one type the schema names, `null` aside: `[]` or `{}`.
fn empty(tree: &Tree<'_>, schema: NodeId) -> Option<Lit> {
    let t = tree.get(schema, "type")?;
    let names: Vec<NodeId> = match tree.value(t) {
        Value::Array(_) => tree.items(t).to_vec(),
        Value::String(_) => vec![t],
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => return None,
    };
    let mut types = Types::default();
    for n in names {
        types = types.with(tree.as_str(n).and_then(|s| Types::named(&s))?);
    }
    let text = if types.only(Types::ARRAY) || types.only(Types::ARRAY.with(Types::NULL)) {
        "[]"
    } else if types.only(Types::OBJECT) || types.only(Types::OBJECT.with(Types::NULL)) {
        "{}"
    } else {
        return None;
    };
    Some(Lit {
        text: text.to_owned(),
        compound: true,
        string: None,
    })
}
