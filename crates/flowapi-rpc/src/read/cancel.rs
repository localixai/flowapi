//! ACP's cancellation, as ACP documents it ("Request Cancellation" in its protocol docs, linked
//! from `$defs/CancelRequestNotification`): either side cancels a request it made by the
//! `protocol` side's notification `$/cancel_request`, naming it by `requestId`, and the request is
//! answered with -32800 (`$defs/ErrorCode`: "request cancellation uses -32800 from the range LSP
//! reserves"). Which code means cancelled is that documented constant; the reader keeps it only
//! where the document's own error object lists it, found by structure: a response schema with an
//! `error` beside its `id`, that error's schema, its `code`'s schema, the `const` of each member.

use super::Reader;
use crate::model::{Cancellation, Message, Params, Side};
use flowapi::id::NodeId;
use flowapi::json::Value;
use std::collections::BTreeSet;

/// The notification, by ACP's convention.
const METHOD: &str = "$/cancel_request";
/// Its params' property naming the request.
const ID: &str = "requestId";
/// The code of a cancelled request, by ACP's `$defs/ErrorCode` description.
const CANCELLED: i64 = -32800;

impl Reader<'_, '_> {
    /// Sets the protocol's cancellation when this document defines ACP's cancel notification on
    /// either side and its params hold `requestId`; a cancel notification without it is a
    /// warning, and no cancellation.
    pub(crate) fn cancellation(&mut self) {
        if self.protocol.cancellation.is_some() {
            return;
        }
        let found = self.protocol.methods.iter().find(|m| {
            m.name == METHOD
                && m.side == Side::Either
                && m.at.doc == self.doc
                && matches!(m.message, Message::Notification(_))
        });
        let Some(m) = found else {
            return;
        };
        let at = m.at;
        let holds_id = match &m.message {
            Message::Notification(Params::Schema { ty, .. }) => {
                self.protocol.types.get(ty.index()).is_some_and(|t| {
                    let tree = self.docs.get(t.schema.doc).map(|d| &d.tree);
                    tree.and_then(|tree| tree.get(t.schema.node, "properties").map(|p| (tree, p)))
                        .is_some_and(|(tree, p)| tree.get(p, ID).is_some())
                })
            }
            Message::Notification(Params::Absent) | Message::Request(_) => false,
        };
        if !holds_id {
            let message = format!(
                "`{METHOD}`'s params have no `{ID}`: the protocol's cancellation is not read"
            );
            self.warn("rpc.cancel", at.node, message);
            return;
        }
        let code = self.error_codes().contains(&CANCELLED).then_some(CANCELLED);
        self.protocol.cancellation = Some(Cancellation {
            method: METHOD.to_owned(),
            id: ID.to_owned(),
            code,
            at,
        });
    }

    /// The codes the document's error object lists: for each object schema whose `properties`
    /// hold `id` and `error` (a response with an error), the `const` of each member of its error's
    /// `code` schema.
    fn error_codes(&self) -> BTreeSet<i64> {
        let mut out = BTreeSet::new();
        for i in 0..self.tree.len() {
            let Some(node) = NodeId::new(i) else {
                continue;
            };
            let Some(props) = self.tree.get(node, "properties") else {
                continue;
            };
            let (Some(_), Some(error)) =
                (self.tree.get(props, "id"), self.tree.get(props, "error"))
            else {
                continue;
            };
            let code = self
                .target(error)
                .and_then(|e| self.tree.get(e, "properties"))
                .and_then(|p| self.tree.get(p, "code"))
                .and_then(|c| self.target(c));
            if let Some(code) = code {
                out.extend(self.consts(code));
            }
        }
        out
    }

    /// The schema a lone reference names: `$ref`, or an `allOf` of one `$ref`, as ACP writes a
    /// reference with a description beside it; in this document only.
    fn target(&self, node: NodeId) -> Option<NodeId> {
        let holder = match self.tree.get(node, "allOf") {
            Some(all) => match self.tree.items(all) {
                [one] => *one,
                _ => return None,
            },
            None => node,
        };
        let reference = self.str(holder, "$ref")?;
        let ty = self.named_at(holder, &reference)?;
        let schema = &self.protocol.types.get(ty.index())?.schema;
        (schema.doc == self.doc).then_some(schema.node)
    }

    /// The integer `const` of each member of a schema's `anyOf` or `oneOf`.
    fn consts(&self, node: NodeId) -> Vec<i64> {
        let members = ["anyOf", "oneOf"]
            .iter()
            .filter_map(|k| self.tree.get(node, k))
            .flat_map(|list| self.tree.items(list).iter().copied());
        members
            .filter_map(|m| self.tree.get(m, "const"))
            .filter_map(|c| match self.tree.value(c) {
                Value::Number(span) => self.tree.raw(span).parse::<i64>().ok(),
                Value::Null
                | Value::Bool(_)
                | Value::String(_)
                | Value::Array(_)
                | Value::Object(_) => None,
            })
            .collect()
    }
}
