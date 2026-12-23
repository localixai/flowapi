//! One document of a protocol read over what the documents before it gave: its `$defs` as named
//! types, its marks (`scan.rs`), its methods (`methods.rs`, or `derive.rs` from its message unions
//! when it has no `x-methods`), its `_meta` keys and error codes (`places.rs`). References are
//! resolved by the core's index, so one document names another's types as JSON Schema does.
//! `types.rs` the named types and what a schema says of itself; `cancel.rs` ACP's cancellation.

mod cancel;
mod derive;
mod methods;
mod places;
mod scan;
mod types;

use crate::model::{Message, Method, Side, Stability, TypeRef};
use crate::protocol::Protocol;
use flowapi::graph::Origin;
use flowapi::id::{DocId, NodeId};
use flowapi::json::Tree;
use flowapi::schema::{Index, Resource, Target, scoped};
use flowapi::{Diagnostics, DocKind, Documents};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A type that names its method and side (`x-side`, `x-method`): what a method's message holds.
#[derive(Clone, Debug)]
pub(crate) struct Payload {
    pub(crate) ty: TypeRef,
    pub(crate) side: String,
    pub(crate) method: String,
}

pub(crate) struct Reader<'d, 't> {
    pub(crate) docs: &'d Documents<'t>,
    index: &'d Index,
    pub(crate) doc: DocId,
    pub(crate) tree: &'d Tree<'t>,
    /// The document's root, read in the base its own `$id` sets.
    pub(crate) root: Resource,
    pub(crate) protocol: Protocol,
    pub(crate) diags: Diagnostics,
    /// Each named type by its schema's node, every document's.
    by_node: BTreeMap<(DocId, NodeId), TypeRef>,
}

/// Reads `doc` over `protocol`: the first document read is the base, each later one an extension
/// that may name the base's types and sides but not define its methods, keys or codes again.
#[must_use]
pub(crate) fn layer(
    docs: &Documents<'_>,
    index: &Index,
    protocol: Protocol,
    doc: DocId,
) -> (Protocol, Diagnostics) {
    let mut diags = Diagnostics::default();
    let at = flowapi::Loc { doc, offset: 0 };
    let Some(d) = docs.get(doc) else {
        diags.error("rpc.document", at, format!("no document {}", doc.index()));
        return (protocol, diags);
    };
    let DocKind::Schema(dialect) = d.kind else {
        let message = format!("{} is an OpenAPI description, not a JSON Schema", d.uri);
        diags.error("rpc.document", at, message);
        return (protocol, diags);
    };
    let node = d.tree.root();
    let (base, dialect) = index
        .scope(doc, node)
        .map_or((d.uri.as_str(), dialect), |(b, d)| (b, d));
    let root = Resource {
        doc,
        node,
        base: Arc::from(base),
        dialect,
    };
    let mut r = Reader {
        docs,
        index,
        doc,
        tree: &d.tree,
        root: scoped(&d.tree, &root),
        by_node: by_node(&protocol),
        protocol,
        diags,
    };
    r.protocol.layers.push(doc);
    r.defs();
    let payloads = r.scan();
    let methods = match r.tree.get(node, "x-methods") {
        Some(list) => r.explicit(list, &payloads),
        None => r.derived(&payloads),
    };
    r.add(methods);
    if let Some(meta) = r.tree.get(node, "x-meta") {
        r.meta(meta);
    }
    if let Some(errors) = r.tree.get(node, "x-errors") {
        r.errors(errors);
    }
    r.cancellation();
    (r.protocol, r.diags)
}

/// Warns of what JSON-RPC 2.0 keeps to itself: method names that begin with `rpc.` (sections 4 and
/// 8), and the error codes from -32768 to -32000 it neither defines nor leaves to servers (5.1).
pub(crate) fn reserved(docs: &Documents<'_>, protocol: &Protocol, diags: &mut Diagnostics) {
    for m in protocol.methods() {
        if m.name.starts_with("rpc.") {
            let message = format!(
                "`{}`: JSON-RPC 2.0 keeps the names that begin with `rpc.` to itself",
                m.name
            );
            diags.warn("rpc.reserved", docs.loc(m.at.doc, m.at.node), message);
        }
    }
    for e in protocol.errors() {
        let kept = (-32_768..-32_099).contains(&e.code);
        let defined = e.code == -32_700 || (-32_603..=-32_600).contains(&e.code);
        if kept && !defined {
            let message = format!(
                "the error code {}: JSON-RPC 2.0 keeps -32768 to -32000 to itself, and leaves a protocol -32099 to -32000 of them",
                e.code
            );
            diags.warn("rpc.reserved", docs.loc(e.at.doc, e.at.node), message);
        }
    }
}

fn by_node(protocol: &Protocol) -> BTreeMap<(DocId, NodeId), TypeRef> {
    let types = protocol.types.iter().enumerate();
    types
        .filter_map(|(i, t)| Some(((t.schema.doc, t.schema.node), TypeRef::new(i)?)))
        .collect()
}

impl Reader<'_, '_> {
    pub(crate) fn origin(&self, node: NodeId) -> Origin {
        Origin {
            doc: self.doc,
            node,
        }
    }

    pub(crate) fn error(&mut self, code: &'static str, node: NodeId, message: String) {
        self.diags
            .error(code, self.docs.loc(self.doc, node), message);
    }

    pub(crate) fn warn(&mut self, code: &'static str, node: NodeId, message: String) {
        self.diags
            .warn(code, self.docs.loc(self.doc, node), message);
    }

    /// A string member of an object.
    pub(crate) fn str(&self, node: NodeId, key: &str) -> Option<String> {
        let value = self.tree.get(node, key)?;
        Some(self.tree.as_str(value)?.into_owned())
    }

    /// An object's members, keys read; one whose key cannot be read is skipped.
    pub(crate) fn members(&self, node: NodeId) -> Vec<(String, NodeId)> {
        let t = self.tree;
        let members = t.members(node).iter();
        members
            .filter_map(|m| Some((t.string(m.key)?.into_owned(), m.value)))
            .collect()
    }

    /// Whether a node is an object.
    pub(crate) fn is_object(&self, node: NodeId) -> bool {
        matches!(self.tree.value(node), flowapi::json::Value::Object(_))
    }

    /// The type a node's schema is, added under `name` when no type is read from it yet; `None`
    /// past `u32::MAX` types.
    pub(crate) fn type_for(
        &mut self,
        schema: Resource,
        name: impl FnOnce() -> String,
    ) -> Option<TypeRef> {
        let key = (schema.doc, schema.node);
        if let Some(&ty) = self.by_node.get(&key) {
            return Some(ty);
        }
        let ty = TypeRef::new(self.protocol.types.len())?;
        let named = types::named(self.docs, schema, name(), false);
        self.protocol.types.push(named);
        self.by_node.insert(key, ty);
        Some(ty)
    }

    /// The type a reference written at the document's root names; one that names nothing is an
    /// error, and `None`.
    pub(crate) fn reference(
        &mut self,
        at: NodeId,
        reference: &str,
        name: impl FnOnce() -> String,
    ) -> Option<TypeRef> {
        let found = self
            .index
            .resolve(self.docs, &self.root.base, reference, self.root.dialect);
        match found {
            Target::Found(schema) => self.type_for(schema, name),
            Target::Missing(uri) => {
                let message = format!("`{reference}` names nothing among the documents: {uri}");
                self.error("rpc.ref", at, message);
                None
            }
        }
    }

    /// The named type a reference written in the schema at `at` names, if it names one already.
    pub(crate) fn named_at(&self, at: NodeId, reference: &str) -> Option<TypeRef> {
        let (base, dialect) = self
            .index
            .scope(self.doc, at)
            .map_or((&*self.root.base, self.root.dialect), |(b, d)| (b, d));
        let here = Resource {
            doc: self.doc,
            node: at,
            base: Arc::from(base),
            dialect,
        };
        let here = scoped(self.tree, &here);
        match self
            .index
            .resolve(self.docs, &here.base, reference, here.dialect)
        {
            Target::Found(schema) => self.by_node.get(&(schema.doc, schema.node)).copied(),
            Target::Missing(_) => None,
        }
    }

    /// The type a schema written inline is, or the one its lone `$ref` names.
    pub(crate) fn schema(
        &mut self,
        node: NodeId,
        name: impl FnOnce() -> String,
    ) -> Option<TypeRef> {
        let lone = self.tree.members(node).len() == 1;
        if let (true, Some(reference)) = (lone, self.str(node, "$ref")) {
            return self.reference(node, &reference, name);
        }
        let schema = Resource {
            doc: self.doc,
            node,
            base: Arc::clone(&self.root.base),
            dialect: self.root.dialect,
        };
        self.type_for(schema, name)
    }

    /// A method from its message, its stability the least settled of its types'.
    pub(crate) fn method(
        &self,
        (name, side): (String, Side),
        message: Message,
        docs: Option<String>,
        at: NodeId,
    ) -> Method {
        let stability = types::of(&message)
            .iter()
            .filter_map(|t| self.protocol.types.get(t.index()))
            .map(|t| t.stability)
            .max()
            .unwrap_or(Stability::Stable);
        Method {
            name,
            side,
            message,
            docs,
            stability,
            at: self.origin(at),
        }
    }

    /// Adds this document's methods. The base names the sides; an extension defines no side, and
    /// no method the protocol has already (one name, one kind, sides that meet).
    pub(crate) fn add(&mut self, methods: Vec<Method>) {
        let base = self.protocol.layers.len() == 1;
        for m in methods {
            if let Side::Named(side) = &m.side
                && !self.protocol.sides.contains(side)
            {
                if base {
                    self.protocol.sides.push(side.clone());
                } else {
                    let known = self.protocol.sides.join(", ");
                    let message = format!(
                        "`{}` is handled by `{side}`, a side the base protocol does not have ({known})",
                        m.name
                    );
                    self.error("rpc.side", m.at.node, message);
                    continue;
                }
            }
            let twice = self.protocol.methods.iter().find(|o| {
                o.name == m.name
                    && o.side.overlaps(&m.side)
                    && types::is_request(&o.message) == types::is_request(&m.message)
            });
            if let Some(o) = twice {
                let first = self.docs.describe(self.docs.loc(o.at.doc, o.at.node));
                let message = format!("`{}` is defined already, at {first}", m.name);
                self.error("rpc.duplicate", m.at.node, message);
                continue;
            }
            self.protocol.methods.push(m);
        }
    }
}
