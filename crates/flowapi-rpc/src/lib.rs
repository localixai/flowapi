//! flowapi's JSON-RPC layer, above the core: a protocol read into one model ([`Protocol`]) of its
//! methods by the side that handles them, each a request with a result or a notification, its
//! error codes, its `_meta` keys and the tolerance rules a decoder applies, every one pointing at
//! a named type ([`TypeRef`]). [`program`] builds those types with the core's own pipeline, so a
//! target prints them as it prints a description's, and later outputs print the methods beside
//! them. No I/O (G5): the host gives the documents.
//!
//! [`read`] reads the ACP convention: a JSON Schema 2020-12 document whose `x-methods` lists the
//! methods by side (or whose message unions do, ACP v1), its payloads marked `x-side` and
//! `x-method`, its properties `x-deserialize-*`; an extension in the same convention, with its
//! `x-meta` and `x-errors`, is read over it.

mod model;
mod program;
mod protocol;
mod read;
mod tolerance;

pub use model::{
    Cancellation, ErrorCode, Hint, HintKind, Message, MetaKey, MetaPlace, Method, Named, Params,
    Request, Rule, Side, Stability, Tolerance, TypeRef,
};
pub use program::{Typed, program, program_keeping};
pub use protocol::Protocol;
pub use tolerance::{Instead, Reading, readings};

use flowapi::id::DocId;
use flowapi::{Diagnostics, Documents};

/// Reads a protocol from the documents `layers` names: the base first, then each extension over
/// it, in order. The other documents are what their references reach. Every finding is a
/// diagnostic, and the protocol holds what could be read.
#[must_use]
pub fn read(docs: &Documents<'_>, layers: &[DocId]) -> (Protocol, Diagnostics) {
    let (_, all, mut diags) = flowapi::spec::roots(docs);
    let index = flowapi::spec::index(docs, &all);
    let mut protocol = Protocol::default();
    for &doc in layers {
        let (next, found) = read::layer(docs, &index, protocol, doc);
        protocol = next;
        diags.extend(found);
    }
    read::reserved(docs, &protocol, &mut diags);
    (protocol, diags)
}
