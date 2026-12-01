//! What one side of a protocol decodes, and nothing else: a module for one role prints decoders
//! only for what that side receives. It receives the params of every request and notification it
//! handles (its own and either side's), the result of every request it sends (one another side or
//! either side handles), the `data` of every error code (any response to a request it sends may
//! be an error), and the value of each `_meta` key on a type it receives. A type it
//! receives is one those payloads reach through their schemas, so the `_meta` keys are found by
//! compiling the payloads and asking which carriers were reached, again for what the keys' values
//! reach, until nothing is added. Every type the documents name that those reach keeps its
//! `decode<Name>`.

use crate::compile::{self, Compiled};
use crate::tolerance::Rules;
use flowapi::Documents;
use flowapi::schema::{Index, Resource};
use flowapi_rpc::{Message, Params, Protocol, Side, TypeRef};

/// The types `side` holds a decoder for, sorted: what it receives and the named types they reach.
pub(crate) fn received(
    docs: &Documents<'_>,
    index: &Index,
    rules: &Rules,
    protocol: &Protocol,
    side: &str,
) -> Vec<TypeRef> {
    let mut out = payloads(protocol, side);
    loop {
        let compiled = reach(docs, index, rules, protocol, &out);
        let before = out.len();
        for key in protocol.meta() {
            for place in &key.places {
                let carried = place
                    .carriers
                    .iter()
                    .any(|&c| reached(protocol, &compiled, c));
                if carried && !out.contains(&place.value) {
                    out.push(place.value);
                }
            }
        }
        if out.len() == before {
            for t in protocol.types().iter().filter(|t| t.defined) {
                let named = protocol.defined(&t.name);
                if let Some(r) = named.filter(|&r| reached(protocol, &compiled, r)) {
                    out.push(r);
                }
            }
            out.sort();
            out.dedup();
            return out;
        }
    }
}

/// The params of what `side` handles, the results of what it sends and the `data` of every error
/// code.
fn payloads(protocol: &Protocol, side: &str) -> Vec<TypeRef> {
    let own = Side::Named(side.to_owned());
    let mut out = Vec::new();
    for m in protocol.methods() {
        let handles = m.side.overlaps(&own);
        let params = match &m.message {
            Message::Request(r) => {
                // A request another side handles, or either side, is one this side may send.
                if m.side != own {
                    out.push(r.result);
                    out.extend(r.partial);
                }
                &r.params
            }
            Message::Notification(p) => p,
        };
        if let (true, Params::Schema { ty, .. }) = (handles, params) {
            out.push(*ty);
        }
    }
    // The error codes are the protocol's, not a method's: every error response this side gets
    // carries the `data` of its code.
    out.extend(protocol.errors().iter().filter_map(|e| e.data));
    out
}

/// The payloads compiled, for the schemas they reach.
fn reach(
    docs: &Documents<'_>,
    index: &Index,
    rules: &Rules,
    protocol: &Protocol,
    roots: &[TypeRef],
) -> Compiled {
    let named: Vec<(String, Resource)> = roots
        .iter()
        .filter_map(|&r| protocol.get(r))
        .map(|t| (t.name.clone(), t.schema.clone()))
        .collect();
    compile::compile(docs, index, rules, &named).0
}

fn reached(protocol: &Protocol, compiled: &Compiled, ty: TypeRef) -> bool {
    protocol
        .get(ty)
        .is_some_and(|t| compiled.reaches(&t.schema))
}
