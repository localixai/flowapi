//! Every schema of a document walked once for the ACP convention's marks: `x-side` and `x-method`
//! on a `$defs` member (a method's payload), `x-docs-ignore`, the `x-deserialize-*` tolerance
//! rules on the property they govern, and the `x-state` and `x-scope` hints. Any other `x-*` key
//! is a warning: nothing is dropped in silence (G2). The walk keeps its own stack (G1) and goes
//! only where a schema holds schemas, so a property named `x-…` is never taken for a mark.

use super::{Payload, Reader};
use crate::model::{Hint, HintKind, Rule, Tolerance, TypeRef};
use flowapi::id::NodeId;
use flowapi::schema::{Keyword, subschemas};
use std::collections::BTreeMap;

/// The keys the document's root holds for the whole protocol, read elsewhere.
const ROOT_KEYS: [&str; 3] = ["x-methods", "x-meta", "x-errors"];

/// Where a schema sits.
#[derive(Clone)]
enum Place {
    Root,
    /// A member of the root's `$defs`.
    Def,
    /// A property's schema: the object schema that holds it, and its key.
    Property(NodeId, String),
    Inner,
}

/// What a payload's marks said, as they are found.
#[derive(Default)]
struct Marks {
    side: Option<String>,
    method: Option<String>,
    at: Option<NodeId>,
}

impl Reader<'_, '_> {
    /// Walks the document; the payloads found, in document order.
    pub(crate) fn scan(&mut self) -> Vec<Payload> {
        let mut marks: BTreeMap<TypeRef, Marks> = BTreeMap::new();
        let mut stack = vec![(self.root.node, Place::Root, None)];
        while let Some((node, place, within)) = stack.pop() {
            for (key, value) in self.members(node) {
                if key.starts_with("x-") {
                    self.mark(&key, value, node, &place, within, &mut marks);
                }
            }
            let properties = self
                .tree
                .get(node, "properties")
                .map(|p| self.members(p))
                .unwrap_or_default();
            let children = subschemas(self.tree, node, self.root.dialect);
            let root = matches!(place, Place::Root);
            for (keyword, child) in children.into_iter().rev() {
                if root && keyword == Keyword::Defs {
                    let def = self.by_node.get(&(self.doc, child)).copied();
                    stack.push((child, Place::Def, def));
                } else if keyword == Keyword::Properties {
                    let key = properties.iter().find(|(_, v)| *v == child);
                    let key = key.map(|(k, _)| k.clone()).unwrap_or_default();
                    stack.push((child, Place::Property(node, key), within));
                } else {
                    stack.push((child, Place::Inner, within));
                }
            }
        }
        self.payloads(marks)
    }

    fn mark(
        &mut self,
        key: &str,
        value: NodeId,
        node: NodeId,
        place: &Place,
        within: Option<TypeRef>,
        marks: &mut BTreeMap<TypeRef, Marks>,
    ) {
        let def = within.filter(|_| matches!(place, Place::Def));
        match key {
            _ if ROOT_KEYS.contains(&key) && matches!(place, Place::Root) => {}
            "x-side" | "x-method" => {
                let Some(ty) = def else {
                    let message = format!("`{key}` names a method only on a member of `$defs`");
                    return self.warn("rpc.payload", value, message);
                };
                let Some(text) = self.tree.as_str(value) else {
                    return self.error("rpc.payload", value, format!("`{key}` is not a string"));
                };
                let m = marks.entry(ty).or_default();
                m.at = Some(node);
                if key == "x-side" {
                    m.side = Some(text.into_owned());
                } else {
                    m.method = Some(text.into_owned());
                }
            }
            // Outside every named type it marks a schema no output prints (ACP's root message
            // union): there is nothing for it to keep out.
            "x-docs-ignore" => match (def, within, self.tree.as_bool(value)) {
                (Some(ty), _, Some(ignore)) => {
                    if let Some(t) = self.protocol.types.get_mut(ty.index()) {
                        t.internal = ignore;
                    }
                }
                (None, None, Some(_)) => {}
                (_, _, None) | (None, Some(_), Some(_)) => {
                    let message = String::from(
                        "`x-docs-ignore` is `true` or `false` on a member of `$defs`: here it is lost",
                    );
                    self.warn("rpc.mark", value, message);
                }
            },
            "x-deserialize-default-on-error" => {
                self.rule(Rule::DefaultOnError, key, value, place, within)
            }
            "x-deserialize-skip-invalid-items" => {
                self.rule(Rule::SkipInvalidItems, key, value, place, within)
            }
            "x-deserialize-default-on-null" => {
                self.rule(Rule::DefaultOnNull, key, value, place, within)
            }
            "x-state" => self.hint(HintKind::State, value, node, within),
            "x-scope" => self.hint(HintKind::Scope, value, node, within),
            _ => {
                let message =
                    format!("`{key}` is not a key of the ACP convention: no output reads it");
                self.warn("rpc.mark", value, message);
            }
        }
    }

    fn rule(
        &mut self,
        rule: Rule,
        key: &str,
        value: NodeId,
        place: &Place,
        within: Option<TypeRef>,
    ) {
        let on = self.tree.as_bool(value);
        let (Place::Property(object, property), Some(within), Some(on)) = (place, within, on)
        else {
            let message = format!(
                "`{key}` is `true` or `false` on a property's schema inside a named type: here it governs nothing"
            );
            return self.warn("rpc.tolerance", value, message);
        };
        if !on {
            return;
        }
        let schema = self.tree.parent(value).unwrap_or(value);
        self.protocol.tolerances.push(Tolerance {
            rule,
            within,
            object: self.origin(*object),
            property: property.clone(),
            schema: self.origin(schema),
        });
    }

    fn hint(&mut self, kind: HintKind, value: NodeId, node: NodeId, within: Option<TypeRef>) {
        let Some(within) = within else {
            let message =
                String::from("a state hint outside every named type: no message carries it");
            return self.warn("rpc.mark", value, message);
        };
        self.protocol.hints.push(Hint {
            kind,
            within,
            schema: self.origin(node),
            value: self.origin(value),
        });
    }

    /// The payloads: the types with both marks. One without the other is a warning.
    fn payloads(&mut self, marks: BTreeMap<TypeRef, Marks>) -> Vec<Payload> {
        let mut out = Vec::new();
        for (ty, m) in marks {
            let at = m.at.unwrap_or(self.root.node);
            match (m.side, m.method) {
                (Some(side), Some(method)) => out.push(Payload { ty, side, method }),
                (side, method) => {
                    let message = format!(
                        "a payload names its side and its method together: `x-side` is {side:?}, `x-method` is {method:?}"
                    );
                    self.warn("rpc.payload", at, message);
                }
            }
        }
        out
    }
}
