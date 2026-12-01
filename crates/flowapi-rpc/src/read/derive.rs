//! The methods of a document with no `x-methods` (ACP v1), found in its message unions: an object
//! schema whose `properties` holds `params` lists the payloads of requests when it also holds
//! `id`, of notifications when not; one whose `properties` holds `result` lists the payloads of
//! results. Each payload's `x-side` and `x-method` say which method it is. The unions are the
//! root's branches and each `$defs` member's, read through `allOf`, `anyOf` and `oneOf` without
//! following a reference; the walks keep their own stacks (G1).

use super::methods::side;
use super::{Payload, Reader};
use crate::model::{Message, Method, Request, TypeRef};
use flowapi::id::NodeId;
use flowapi::schema::{Keyword, subschemas};
use std::collections::BTreeSet;

/// The role a payload has in its method.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Request,
    Result,
    Notification,
}

/// One method's payloads, as they are found.
struct Found {
    side: String,
    name: String,
    at: NodeId,
    request: Option<TypeRef>,
    result: Option<TypeRef>,
    notification: Option<TypeRef>,
}

impl Reader<'_, '_> {
    /// The methods the message unions list, in the order first found.
    pub(crate) fn derived(&mut self, payloads: &[Payload]) -> Vec<Method> {
        let mut found: Vec<Found> = Vec::new();
        let mut seen = BTreeSet::new();
        for (ty, role, at) in self.unions() {
            let Some(p) = payloads.iter().find(|p| p.ty == ty) else {
                continue;
            };
            seen.insert(ty);
            let i = found
                .iter()
                .position(|f| f.side == p.side && f.name == p.method);
            let i = i.unwrap_or_else(|| {
                found.push(Found {
                    side: p.side.clone(),
                    name: p.method.clone(),
                    at,
                    request: None,
                    result: None,
                    notification: None,
                });
                found.len().saturating_sub(1)
            });
            let Some(f) = found.get_mut(i) else { continue };
            let slot = match role {
                Role::Request => &mut f.request,
                Role::Result => &mut f.result,
                Role::Notification => &mut f.notification,
            };
            match *slot {
                Some(other) if other != ty => {
                    let message = format!(
                        "`{}` handled by `{}` has two payloads for one role",
                        f.name, f.side
                    );
                    self.error("rpc.duplicate", at, message);
                }
                Some(_) | None => *slot = Some(ty),
            }
        }
        for p in payloads.iter().filter(|p| !seen.contains(&p.ty)) {
            let at = self.protocol.types.get(p.ty.index()).map(|t| t.schema.node);
            let message = format!(
                "a payload of `{}` handled by `{}` that no message union lists",
                p.method, p.side
            );
            self.warn("rpc.unrouted", at.unwrap_or(self.root.node), message);
        }
        found.into_iter().flat_map(|f| self.methods_of(f)).collect()
    }

    fn methods_of(&mut self, f: Found) -> Vec<Method> {
        let mut out = Vec::new();
        match (f.request, f.result) {
            (Some(params), Some(result)) => {
                let message = Message::Request(Request {
                    params: self.params(params),
                    result,
                    partial: None,
                });
                let docs = self.docs_of(params);
                out.push(self.method((f.name.clone(), side(&f.side)), message, docs, f.at));
            }
            (Some(_), None) | (None, Some(_)) => {
                let message = format!(
                    "`{}` handled by `{}` has a request or a result without the other",
                    f.name, f.side
                );
                self.error("rpc.methods", f.at, message);
            }
            (None, None) => {}
        }
        if let Some(params) = f.notification {
            let message = Message::Notification(self.params(params));
            let docs = self.docs_of(params);
            out.push(self.method((f.name, side(&f.side)), message, docs, f.at));
        }
        out
    }

    /// Every payload a message union lists, with its role and where it is listed.
    fn unions(&self) -> Vec<(TypeRef, Role, NodeId)> {
        let mut starts = vec![self.root.node];
        if let Some(defs) = self.tree.get(self.root.node, "$defs") {
            starts.extend(self.members(defs).into_iter().map(|(_, n)| n));
        }
        let mut out = Vec::new();
        for start in starts {
            for schema in self.branches(start) {
                let Some(props) = self.tree.get(schema, "properties") else {
                    continue;
                };
                let call = self.tree.get(props, "id").is_some();
                let lists = [
                    (
                        "params",
                        if call {
                            Role::Request
                        } else {
                            Role::Notification
                        },
                    ),
                    ("result", Role::Result),
                ];
                for (key, role) in lists {
                    let Some(value) = self.tree.get(props, key) else {
                        continue;
                    };
                    for (holder, reference) in self.refs(value) {
                        if let Some(ty) = self.named_at(holder, &reference) {
                            out.push((ty, role, holder));
                        }
                    }
                }
            }
        }
        out
    }

    /// A schema and every schema its `allOf`, `anyOf` and `oneOf` hold, at any depth.
    fn branches(&self, start: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            out.push(node);
            let children = subschemas(self.tree, node, self.root.dialect);
            stack.extend(
                children
                    .into_iter()
                    .rev()
                    .filter(|(k, _)| matches!(k, Keyword::AllOf | Keyword::AnyOf | Keyword::OneOf))
                    .map(|(_, n)| n),
            );
        }
        out
    }

    /// The `$ref`s of a schema's branches, each with the schema that holds it.
    fn refs(&self, schema: NodeId) -> Vec<(NodeId, String)> {
        self.branches(schema)
            .into_iter()
            .filter_map(|n| Some((n, self.str(n, "$ref")?)))
            .collect()
    }
}
