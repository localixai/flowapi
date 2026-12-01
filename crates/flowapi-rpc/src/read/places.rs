//! `x-meta` and `x-errors`, the keys and codes a document adds to a protocol.
//!
//! `x-meta` maps a `_meta` key to its places, `[{ "on", "schema", "in" }]`: `on` says in prose
//! where, `schema` is the value's schema (inline, or a lone `$ref`), `in` names the types (by
//! their `$defs` key, the earliest document's) whose own `_meta` property carries the key.
//! `x-errors` maps a code to `{ "message", "data" }`, `data` the schema of its `data`. A key or a
//! code the protocol has already is an error, as a method defined twice is.

use super::Reader;
use crate::model::{ErrorCode, MetaKey, MetaPlace, TypeRef};
use flowapi::id::NodeId;

impl Reader<'_, '_> {
    /// Reads `x-meta`.
    pub(crate) fn meta(&mut self, list: NodeId) {
        if !self.is_object(list) {
            let message = String::from("`x-meta` is an object of `_meta` keys");
            return self.error("rpc.meta", list, message);
        }
        for (key, places) in self.members(list) {
            if self.protocol.meta.iter().any(|m| m.key == key) {
                let message = format!("the `_meta` key `{key}` is defined already");
                self.error("rpc.duplicate", places, message);
                continue;
            }
            let items = self.tree.items(places).to_vec();
            if items.is_empty() {
                let message = format!("`{key}` is a list of the places it rides on");
                self.error("rpc.meta", places, message);
                continue;
            }
            let places = items
                .into_iter()
                .filter_map(|p| self.place(&key, p))
                .collect();
            self.protocol.meta.push(MetaKey { key, places });
        }
    }

    fn place(&mut self, key: &str, place: NodeId) -> Option<MetaPlace> {
        let on = self.str(place, "on");
        if on.is_none() {
            let message = format!("a place of `{key}` has no `on`, the prose that says where");
            self.warn("rpc.meta", place, message);
        }
        let Some(schema) = self.tree.get(place, "schema") else {
            let message = format!("a place of `{key}` has no `schema`: its value has no type");
            self.error("rpc.meta", place, message);
            return None;
        };
        let value = self.schema(schema, || key.to_owned())?;
        let mut carriers = Vec::new();
        let names = self.tree.get(place, "in");
        for n in names
            .map(|n| self.tree.items(n).to_vec())
            .unwrap_or_default()
        {
            if let Some(ty) = self.carrier(key, n) {
                carriers.push(ty);
            }
        }
        for (k, v) in self.members(place) {
            if !["on", "schema", "in"].contains(&k.as_str()) {
                let message =
                    format!("a place of `{key}` has `{k}`, which no reader of `x-meta` reads");
                self.warn("rpc.meta", v, message);
            }
        }
        Some(MetaPlace {
            on: on.unwrap_or_default(),
            value,
            carriers,
            at: self.origin(place),
        })
    }

    /// A type an `in` names, which must hold a `_meta` property of its own.
    fn carrier(&mut self, key: &str, name: NodeId) -> Option<TypeRef> {
        let Some(text) = self.tree.as_str(name).map(std::borrow::Cow::into_owned) else {
            let message = format!("`in` of `{key}` names types by their `$defs` key, as strings");
            self.error("rpc.meta", name, message);
            return None;
        };
        let Some(ty) = self.protocol.defined(&text) else {
            let message = format!("`{key}` rides on `{text}`, a type the protocol does not define");
            self.error("rpc.meta", name, message);
            return None;
        };
        let has_meta = self.protocol.get(ty).is_some_and(|t| {
            let tree = self.docs.get(t.schema.doc).map(|d| &d.tree);
            tree.and_then(|tree| tree.get(tree.get(t.schema.node, "properties")?, "_meta"))
                .is_some()
        });
        if !has_meta {
            let message =
                format!("`{key}` rides on `{text}`, which has no `_meta` property of its own");
            self.warn("rpc.meta", name, message);
        }
        Some(ty)
    }

    /// Reads `x-errors`.
    pub(crate) fn errors(&mut self, list: NodeId) {
        if !self.is_object(list) {
            let message = String::from("`x-errors` is an object of error codes");
            return self.error("rpc.errors", list, message);
        }
        for (code, entry) in self.members(list) {
            let Ok(number) = code.parse::<i64>() else {
                let message =
                    format!("`{code}` is not an error code: an integer, written as a key");
                self.error("rpc.errors", entry, message);
                continue;
            };
            if self.protocol.errors.iter().any(|e| e.code == number) {
                let message = format!("the error code {number} is defined already");
                self.error("rpc.duplicate", entry, message);
                continue;
            }
            let Some(message) = self.str(entry, "message") else {
                let text = format!("the error code {number} has no `message`, a string");
                self.error("rpc.errors", entry, text);
                continue;
            };
            let data = match self.tree.get(entry, "data") {
                Some(schema) => match self.schema(schema, || format!("error {number} data")) {
                    Some(ty) => Some(ty),
                    None => continue,
                },
                None => None,
            };
            for (k, v) in self.members(entry) {
                if !["message", "data"].contains(&k.as_str()) {
                    let text = format!(
                        "the error code {number} has `{k}`, which no reader of `x-errors` reads"
                    );
                    self.warn("rpc.errors", v, text);
                }
            }
            let at = self.origin(entry);
            self.protocol.errors.push(ErrorCode {
                code: number,
                message,
                data,
                at,
            });
        }
    }
}
