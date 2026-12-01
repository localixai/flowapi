//! `flowapi_rpc`, the third module's export, for a host that has only the module (the npm
//! package's `flowapi rpc`): a JSON-RPC
//! protocol in the ACP convention and its extensions, read as the command's `rpc.rs` reads them
//! (`flowapi_rpc::read`), written as a TypeScript module (`flowapi_rpc_ts::generate`). The host
//! reads the files, every one a reference reaches, and writes what comes back under its folder.
//!
//! ```json
//! { "documents": [{ "uri": "acp.json", "text": "…" }, …],
//!   "layers": ["acp.json", "ext.json"], "as": "client" }
//! { "files": [{ "path": "protocol.ts", "text": "…" }, …], "diagnostics": [] }
//! ```
//!
//! `layers` names the protocol, then each extension over it, in order, by a document's `uri`;
//! `as`, which may be left out, the side the module is written for alone (the command's `--as`);
//! `files` is empty when a diagnostic is an error, or when the request cannot be read (one error).

use crate::answer::{self, Found};
use crate::request::{self, Doc};
use crate::{found, read_all, unread};
use flowapi::Documents;
use flowapi::id::{DocId, NodeId};
use flowapi::json::{self, Tree};
use std::borrow::Cow;

/// Writes the module a request asks for (the module's documentation shows it) and returns the
/// answer as JSON. Never fails: a request that cannot be read is an answer with one error.
#[must_use]
pub fn rpc(request: &[u8]) -> String {
    let Ok(text) = std::str::from_utf8(request) else {
        return answer::refused("the request is not UTF-8");
    };
    let tree = match json::parse(text) {
        Ok(tree) => tree,
        Err(e) => return answer::refused(&format!("the request is not JSON: {}", e.message)),
    };
    let root = tree.root();
    let read = request::documents(&tree, root).and_then(|documents| {
        if documents.is_empty() {
            return Err(String::from("the request has no document"));
        }
        read_rpc(&tree, root, documents)
    });
    match read {
        Ok(r) => write(r),
        Err(message) => answer::refused(&message),
    }
}

/// The documents, the protocol's layers among them by URI, and the side it is written for.
struct RpcRequest<'t> {
    documents: Vec<Doc<'t>>,
    layers: Vec<Cow<'t, str>>,
    role: Option<Cow<'t, str>>,
}

/// Reads `rpc`'s `layers`, each a document's URI; the error says what is wrong.
fn read_rpc<'t>(
    tree: &Tree<'t>,
    root: NodeId,
    documents: Vec<Doc<'t>>,
) -> Result<RpcRequest<'t>, String> {
    let list = tree
        .get(root, "layers")
        .ok_or("the request has no `layers`")?;
    let mut layers = Vec::new();
    for (i, &node) in tree.items(list).iter().enumerate() {
        let uri = tree
            .as_str(node)
            .ok_or_else(|| format!("layer {i} is not a document's URI, a string"))?;
        if !documents.iter().any(|d| d.uri == uri) {
            return Err(format!("layer {i}, `{uri}`, is none of the documents"));
        }
        layers.push(uri);
    }
    if layers.is_empty() {
        return Err(String::from("`layers` names no protocol"));
    }
    let role = match tree.get(root, "as") {
        None => None,
        Some(node) => Some(
            tree.as_str(node)
                .ok_or("`as` is not a side's name, a string")?,
        ),
    };
    Ok(RpcRequest {
        documents,
        layers,
        role,
    })
}

/// The module's files, or the diagnostics that stopped them.
fn write(r: RpcRequest<'_>) -> String {
    let RpcRequest {
        documents,
        layers,
        role,
    } = r;
    let sources = match read_all(documents) {
        Ok(s) => s,
        Err((uri, e)) => return answer::write(&[], &[unread(&uri, &e)]),
    };
    let mut docs = Documents::new();
    let mut ids: Vec<(&str, DocId)> = Vec::new();
    for source in &sources {
        match docs.add(source.uri.as_ref(), source.text.json()) {
            Ok(id) => ids.push((source.uri.as_ref(), id)),
            Err(d) => return answer::write(&[], &[found(&sources, &d)]),
        }
    }
    let layers: Vec<DocId> = layers
        .iter()
        .filter_map(|uri| ids.iter().find(|(u, _)| u == uri).map(|(_, id)| *id))
        .collect();
    let (protocol, mut diags) = flowapi_rpc::read(&docs, &layers);
    let files = if diags.has_errors() {
        None
    } else {
        let (files, more) = flowapi_rpc_ts::generate(&docs, &protocol, role.as_deref());
        diags.extend(more);
        files
    };
    let found: Vec<Found<'_>> = diags.all().iter().map(|d| found(&sources, d)).collect();
    answer::write(&files.unwrap_or_default(), &found)
}
