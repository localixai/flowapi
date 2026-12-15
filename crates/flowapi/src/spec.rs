//! What a description names: for an OpenAPI description, its components' schemas (Swagger
//! 2.0's `definitions`) and its operations; for a JSON Schema document, its root, or each member
//! of its `$defs` when the root holds nothing else (a bundle, as MCP's `schema.json` is).

mod operations;

pub use operations::{
    Body, Field, Location, Media, Operation, Param, Payload, Response, Serialization, Style, follow,
};

use crate::diag::Diagnostics;
use crate::id::{DocId, NodeId};
use crate::json::Tree;
use crate::schema::{Index, Resource};
use crate::source::{Dialect, DocKind, Documents, Version};
use std::borrow::Cow;
use std::sync::Arc;

/// The named schemas of the first document, each with what it is read by; and every schema root
/// of every document, for the index.
#[must_use]
pub fn roots(docs: &Documents<'_>) -> (Vec<(String, Resource)>, Vec<Resource>, Diagnostics) {
    let mut named = Vec::new();
    let mut all = Vec::new();
    for (doc, d) in docs.iter() {
        let tree = &d.tree;
        let root = tree.root();
        match d.kind {
            DocKind::Schema(dialect) => {
                let r = Resource {
                    doc,
                    node: root,
                    base: Arc::from(d.uri.as_str()),
                    dialect,
                };
                if doc == DocId::FIRST {
                    match bundle(tree, root) {
                        // Each definition is read in the root's scope: its `$id`, when it has one.
                        Some(defs) => {
                            let id = tree.get(root, "$id").and_then(|n| tree.as_str(n));
                            let base = id.map_or_else(
                                || Arc::clone(&r.base),
                                |id| Arc::from(crate::uri::resolve(&d.uri, &id)),
                            );
                            let scope = Resource { base, ..r };
                            named.extend(members(tree, defs, &scope));
                        }
                        None => named.push((String::from("Root"), r.clone())),
                    }
                }
                all.push(r);
            }
            DocKind::OpenApi(version) => {
                let base: Arc<str> =
                    Arc::from(self_uri(docs, doc).unwrap_or_else(|| d.uri.clone()));
                let dialect = default_dialect(docs, doc, version);
                // Swagger 2.0 names its schemas under `definitions`.
                let schemas = if version == Version::V20 {
                    tree.get(root, "definitions")
                } else {
                    tree.get(root, "components")
                        .and_then(|c| tree.get(c, "schemas"))
                };
                let parent = Resource {
                    doc,
                    node: root,
                    base,
                    dialect,
                };
                let found = schemas.map_or_else(Vec::new, |s| members(tree, s, &parent));
                if doc == DocId::FIRST {
                    named.extend(found.iter().cloned());
                }
                all.extend(found.into_iter().map(|(_, r)| r));
            }
        }
    }
    (named, all, Diagnostics::default())
}

/// Each member of the object `node` as a schema named by its key, read as `parent` is.
fn members(tree: &Tree<'_>, node: NodeId, parent: &Resource) -> Vec<(String, Resource)> {
    let name = |key| {
        tree.string(key)
            .map_or_else(|| tree.raw(key).to_owned(), Cow::into_owned)
    };
    let schema = |value| Resource {
        node: value,
        ..parent.clone()
    };
    (tree.members(node).iter())
        .map(|m| (name(m.key), schema(m.value)))
        .collect()
}

/// The definitions of a JSON Schema root that holds nothing else (its identity, dialect and words
/// for a reader aside), as MCP's `schema.json` is: the root accepts any value, so the description
/// names its definitions instead. `$defs` is read before draft-07's `definitions`.
fn bundle(tree: &Tree<'_>, root: NodeId) -> Option<NodeId> {
    let defs = (tree.get(root, "$defs")).or_else(|| tree.get(root, "definitions"))?;
    let only = tree.members(root).iter().all(|m| {
        tree.string(m.key).is_some_and(|k| {
            matches!(
                &*k,
                "$schema"
                    | "$id"
                    | "$vocabulary"
                    | "$comment"
                    | "$defs"
                    | "definitions"
                    | "title"
                    | "description"
            )
        })
    });
    (only && !tree.members(defs).is_empty()).then_some(defs)
}

/// What a description names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Description {
    /// The named schemas: each component's, or a JSON Schema document's root as `Root`.
    pub named: Vec<(String, Resource)>,
    /// Every schema root of every document, for the index.
    pub all: Vec<Resource>,
    /// The first document's operations.
    pub operations: Vec<Operation>,
}

/// Reads what the documents name.
#[must_use]
pub fn read(docs: &Documents<'_>) -> (Description, Diagnostics) {
    let (named, mut all, mut diags) = roots(docs);
    let mut operations = Vec::new();
    if let Some(d) = docs.get(DocId::FIRST)
        && let DocKind::OpenApi(version) = d.kind
    {
        let base = self_uri(docs, DocId::FIRST).unwrap_or_else(|| d.uri.clone());
        let dialect = default_dialect(docs, DocId::FIRST, version);
        operations = operations::read(docs, &base, dialect, version, &mut diags);
        for op in &operations {
            let schemas = op.params.iter().filter_map(|p| p.schema.as_ref());
            let bodies = op
                .body
                .iter()
                .flat_map(|b| b.content.iter())
                .flat_map(Media::schemas);
            let responses = op
                .responses
                .iter()
                .flat_map(|r| r.content.iter())
                .flat_map(Media::schemas);
            let headers = op
                .responses
                .iter()
                .flat_map(|r| r.headers.iter())
                .filter_map(|h| h.schema.as_ref());
            all.extend(
                schemas
                    .chain(bodies)
                    .chain(responses)
                    .chain(headers)
                    .cloned(),
            );
        }
    }
    (
        Description {
            named,
            all,
            operations,
        },
        diags,
    )
}

/// Every schema resource and anchor of the documents.
#[must_use]
pub fn index(docs: &Documents<'_>, all: &[Resource]) -> Index {
    let mut index = Index::build(docs, all);
    for (doc, d) in docs.iter() {
        if let (DocKind::OpenApi(version), Some(own)) = (d.kind, self_uri(docs, doc)) {
            let dialect = default_dialect(docs, doc, version);
            let root = Resource {
                doc,
                node: d.tree.root(),
                base: Arc::from(own.as_str()),
                dialect,
            };
            index.alias(&own, root);
        }
    }
    index
}

/// OpenAPI 3.2's `$self`, resolved against the document's own URI.
#[must_use]
pub fn self_uri(docs: &Documents<'_>, doc: DocId) -> Option<String> {
    let d = docs.get(doc)?;
    let own = d
        .tree
        .get(d.tree.root(), "$self")
        .and_then(|n| d.tree.as_str(n))?;
    Some(crate::uri::resolve(&d.uri, &own))
}

/// The dialect a description's Schema Objects are read by: 2.0's or 3.0's own, or
/// `jsonSchemaDialect`, or JSON Schema 2020-12 with the OpenAPI vocabulary.
fn default_dialect(docs: &Documents<'_>, doc: DocId, version: Version) -> Dialect {
    match version {
        Version::V20 => return Dialect::Swagger20,
        Version::V30 => return Dialect::Oas30,
        Version::V31 | Version::V32 => {}
    }
    docs.get(doc)
        .and_then(|d| {
            d.tree
                .get(d.tree.root(), "jsonSchemaDialect")
                .and_then(|n| d.tree.as_str(n))
        })
        .and_then(|uri| Dialect::from_uri(&uri))
        .unwrap_or(Dialect::Draft2020)
}
