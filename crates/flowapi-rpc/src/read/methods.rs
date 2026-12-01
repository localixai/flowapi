//! `x-methods`: the methods by the side that handles them, `{ "<side>": { "<method>": entry } }`,
//! `protocol` for either side. An entry is `{ "request", "result" }` or `{ "notification" }` (or
//! both, two methods under one name), each a reference to the payload's schema, with an optional
//! `description`. Each payload's own `x-side` and `x-method` must agree with where it is listed,
//! and a payload listed nowhere is a warning.

use super::{Payload, Reader};
use crate::model::{Message, Method, Request, Side, TypeRef};
use flowapi::id::NodeId;
use std::collections::BTreeSet;

/// The keys of an entry.
const ENTRY: [&str; 4] = ["request", "result", "notification", "description"];

/// What one key of an entry gave: nothing, a type, or a reference already reported.
enum Field {
    Absent,
    Type(TypeRef),
    Broken,
}

/// The side a key of `x-methods` (or an `x-side`) names.
pub(crate) fn side(key: &str) -> Side {
    if key == "protocol" {
        Side::Either
    } else {
        Side::Named(key.to_owned())
    }
}

impl Reader<'_, '_> {
    /// The methods `x-methods` lists, in its order.
    pub(crate) fn explicit(&mut self, list: NodeId, payloads: &[Payload]) -> Vec<Method> {
        let mut out = Vec::new();
        let mut listed = BTreeSet::new();
        if !self.is_object(list) {
            let message = String::from("`x-methods` is an object of sides");
            self.error("rpc.methods", list, message);
        }
        for (key, methods) in self.members(list) {
            if !self.is_object(methods) {
                let message = format!("`x-methods.{key}` is an object of methods");
                self.error("rpc.methods", methods, message);
                continue;
            }
            for (name, entry) in self.members(methods) {
                for (ty, kind) in self.entry(&key, &name, entry, &mut out) {
                    listed.insert(ty);
                    self.agrees(ty, &key, &name, kind, payloads);
                }
            }
        }
        for p in payloads.iter().filter(|p| !listed.contains(&p.ty)) {
            let def = self.protocol.types.get(p.ty.index()).map(|t| t.schema.node);
            let message = format!(
                "a payload of `{}` handled by `{}` that `x-methods` does not list",
                p.method, p.side
            );
            self.warn("rpc.unrouted", def.unwrap_or(list), message);
        }
        out
    }

    /// One entry's methods, pushed to `out`; the payloads it lists, each with its role.
    fn entry(
        &mut self,
        key: &str,
        name: &str,
        entry: NodeId,
        out: &mut Vec<Method>,
    ) -> Vec<(TypeRef, &'static str)> {
        if !self.is_object(entry) {
            let message =
                format!("`{name}` is an object with `request` and `result`, or `notification`");
            self.error("rpc.methods", entry, message);
            return Vec::new();
        }
        for (k, v) in self.members(entry) {
            if !ENTRY.contains(&k.as_str()) {
                let message = format!("`{name}` has `{k}`, which no reader of `x-methods` reads");
                self.warn("rpc.methods", v, message);
            }
        }
        if ENTRY[..3].iter().all(|k| self.tree.get(entry, k).is_none()) {
            let message = format!("`{name}` names neither a request nor a notification");
            self.error("rpc.methods", entry, message);
            return Vec::new();
        }
        let request = self.field(entry, name, "request", "params");
        let result = self.field(entry, name, "result", "result");
        let notification = self.field(entry, name, "notification", "params");
        let docs = self.str(entry, "description");
        let mut listed = Vec::new();
        match (request, result) {
            (Field::Type(params), Field::Type(result)) => {
                let message = Message::Request(Request {
                    params: self.params(params),
                    result,
                    partial: None,
                });
                let docs = docs.clone().or_else(|| self.docs_of(params));
                out.push(self.method((name.to_owned(), side(key)), message, docs, entry));
                listed.extend([(params, "request"), (result, "result")]);
            }
            (Field::Type(_), Field::Absent) => {
                let message =
                    format!("the request `{name}` has no `result`: no answer could be read");
                self.error("rpc.methods", entry, message);
            }
            (Field::Absent, Field::Type(_)) => {
                let message = format!("`{name}` has a `result` but no `request`");
                self.error("rpc.methods", entry, message);
            }
            (Field::Absent, Field::Absent) | (Field::Broken, _) | (_, Field::Broken) => {}
        }
        match notification {
            Field::Type(params) => {
                let message = Message::Notification(self.params(params));
                let docs = docs.or_else(|| self.docs_of(params));
                out.push(self.method((name.to_owned(), side(key)), message, docs, entry));
                listed.push((params, "notification"));
            }
            Field::Absent | Field::Broken => {}
        }
        listed
    }

    /// One reference of an entry.
    fn field(&mut self, entry: NodeId, method: &str, key: &str, role: &str) -> Field {
        let Some(node) = self.tree.get(entry, key) else {
            return Field::Absent;
        };
        let Some(reference) = self.tree.as_str(node).map(std::borrow::Cow::into_owned) else {
            let message = format!("`{method}`'s `{key}` is a reference, a string");
            self.error("rpc.methods", node, message);
            return Field::Broken;
        };
        self.reference(node, &reference, || format!("{method} {role}"))
            .map_or(Field::Broken, Field::Type)
    }

    /// A type's description.
    pub(crate) fn docs_of(&self, ty: TypeRef) -> Option<String> {
        self.protocol.types.get(ty.index())?.docs.clone()
    }

    /// Whether a listed payload's own marks agree with where it is listed.
    fn agrees(&mut self, ty: TypeRef, key: &str, name: &str, kind: &str, payloads: &[Payload]) {
        let Some(p) = payloads.iter().find(|p| p.ty == ty) else {
            return;
        };
        if p.side != key || p.method != name {
            let at = self.protocol.types.get(ty.index()).map(|t| t.schema.node);
            let message = format!(
                "the {kind} of `{name}` handled by `{key}` says it is `{}` handled by `{}`",
                p.method, p.side
            );
            self.warn("rpc.payload", at.unwrap_or(self.root.node), message);
        }
    }
}
