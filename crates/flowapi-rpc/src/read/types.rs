//! The named types: every member of a document's `$defs`, and what a schema says of itself (its
//! description, how settled it is, whether a message may leave it out).

use super::Reader;
use crate::model::{Message, Named, Params, Stability, TypeRef};
use flowapi::Documents;
use flowapi::id::NodeId;
use flowapi::json::Tree;
use flowapi::schema::Resource;
use std::sync::Arc;

/// How ACP marks what is not part of the protocol yet: a description that opens with it.
const UNSTABLE: &str = "**UNSTABLE**";

/// The keys a `params` schema may have and still accept a message without `params`, as the ACP
/// convention decides it: a plain object schema, no `required`, no combinator, no reference.
const PLAIN: [&str; 4] = ["description", "title", "type", "properties"];

impl Reader<'_, '_> {
    /// Each member of the root's `$defs`, a type named by its key.
    pub(crate) fn defs(&mut self) {
        let Some(defs) = self.tree.get(self.root.node, "$defs") else {
            return;
        };
        for (name, node) in self.members(defs) {
            let (base, dialect) = self
                .index
                .scope(self.doc, node)
                .map_or((&*self.root.base, self.root.dialect), |(b, d)| (b, d));
            let schema = Resource {
                doc: self.doc,
                node,
                base: Arc::from(base),
                dialect,
            };
            let Some(ty) = TypeRef::new(self.protocol.types.len()) else {
                return;
            };
            let named = named(self.docs, schema, name, true);
            self.by_node.entry((self.doc, node)).or_insert(ty);
            self.protocol.types.push(named);
        }
    }

    /// Whether a message must send its `params`, of this type.
    pub(crate) fn required(&self, ty: TypeRef) -> bool {
        let Some(named) = self.protocol.types.get(ty.index()) else {
            return true;
        };
        let Some(tree) = self.docs.get(named.schema.doc).map(|d| &d.tree) else {
            return true;
        };
        let node = named.schema.node;
        let object = tree
            .get(node, "type")
            .and_then(|t| tree.as_str(t))
            .is_some_and(|t| t == "object");
        let plain = tree.members(node).iter().all(|m| {
            tree.string(m.key)
                .is_some_and(|k| k.starts_with("x-") || PLAIN.contains(&&*k))
        });
        !(object && plain)
    }

    /// A `params` of a type.
    pub(crate) fn params(&self, ty: TypeRef) -> Params {
        Params::Schema {
            ty,
            required: self.required(ty),
        }
    }
}

/// A named type read from its schema.
pub(crate) fn named(docs: &Documents<'_>, schema: Resource, name: String, defined: bool) -> Named {
    let tree = docs.get(schema.doc).map(|d| &d.tree);
    let docs = tree.and_then(|t| text(t, schema.node, "description"));
    let deprecated = tree
        .and_then(|t| t.get(schema.node, "deprecated").and_then(|n| t.as_bool(n)))
        .unwrap_or(false);
    let stability = if deprecated {
        Stability::Deprecated
    } else if docs
        .as_deref()
        .is_some_and(|d| d.trim_start().starts_with(UNSTABLE))
    {
        Stability::Unstable
    } else {
        Stability::Stable
    };
    Named {
        name,
        schema,
        docs,
        stability,
        defined,
        internal: false,
    }
}

fn text(tree: &Tree<'_>, node: NodeId, key: &str) -> Option<String> {
    Some(tree.as_str(tree.get(node, key)?)?.into_owned())
}

/// The types a message names.
pub(crate) fn of(message: &Message) -> Vec<TypeRef> {
    let params = |p: &Params| match p {
        Params::Absent => None,
        Params::Schema { ty, .. } => Some(*ty),
    };
    match message {
        Message::Request(r) => [params(&r.params), Some(r.result), r.partial]
            .into_iter()
            .flatten()
            .collect(),
        Message::Notification(p) => params(p).into_iter().collect(),
    }
}

/// Whether a message is a request.
pub(crate) fn is_request(message: &Message) -> bool {
    match message {
        Message::Request(_) => true,
        Message::Notification(_) => false,
    }
}
