//! The input: documents read as JSON, each with its URI and what it is (an OpenAPI description
//! of a given version, or a JSON Schema of a given draft). The host reads the bytes; nothing
//! here touches a file or the network (G5).

mod dialect;
mod pointer;

pub use dialect::{Dialect, Version};
pub use pointer::{node_pointer, resolve_pointer};

use crate::diag::{Diagnostic, Loc, Severity};
use crate::id::{DocId, NodeId};
use crate::json::{self, Tree};
use crate::uri;
use std::collections::HashMap;

/// What a document is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind {
    /// An OpenAPI description, by the version its `openapi` (or `swagger`) field names.
    OpenApi(Version),
    /// A JSON Schema, of the dialect its `$schema` names (2020-12 when it names none).
    Schema(Dialect),
}

/// One document.
#[derive(Debug)]
pub struct Document<'t> {
    /// Its URI: a retrieval URI, a path, or any name the host gives it.
    pub uri: String,
    /// Its JSON.
    pub tree: Tree<'t>,
    /// What it is.
    pub kind: DocKind,
}

/// The documents of one run. The first is the one generated from; the others are what its
/// `$ref`s reach.
#[derive(Debug, Default)]
pub struct Documents<'t> {
    docs: Vec<Document<'t>>,
    /// Each document by its URI's one name ([`uri::name`]), the first added under it; looked up,
    /// never walked (G4).
    names: HashMap<String, DocId>,
}

impl<'t> Documents<'t> {
    /// An empty set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a document and adds it under `uri`.
    ///
    /// # Errors
    ///
    /// When the text is not JSON, or names an OpenAPI version this build does not read.
    pub fn add(&mut self, uri: impl Into<String>, text: &'t str) -> Result<DocId, Diagnostic> {
        let doc = DocId::new(self.docs.len()).unwrap_or(DocId::FIRST);
        let tree = json::parse(text).map_err(|e| Diagnostic {
            severity: Severity::Error,
            code: "json.syntax",
            message: format!("not JSON: expected {}", e.message),
            at: Loc {
                doc,
                offset: e.offset,
            },
        })?;
        let kind = dialect::detect(&tree).map_err(|message| Diagnostic {
            severity: Severity::Error,
            code: "oas.version",
            message,
            at: Loc { doc, offset: 0 },
        })?;
        let uri = uri.into();
        self.names
            .entry(uri::name(&uri).into_owned())
            .or_insert(doc);
        self.docs.push(Document { uri, tree, kind });
        Ok(doc)
    }

    /// A document.
    #[must_use]
    pub fn get(&self, doc: DocId) -> Option<&Document<'t>> {
        self.docs.get(doc.index())
    }

    /// Every document with its id, in the order added.
    pub fn iter(&self) -> impl Iterator<Item = (DocId, &Document<'t>)> {
        self.docs
            .iter()
            .enumerate()
            .filter_map(|(i, d)| Some((DocId::new(i)?, d)))
    }

    /// The document added under `uri`, in any spelling of it ([`uri::name`]).
    #[must_use]
    pub fn find(&self, uri: &str) -> Option<DocId> {
        self.names.get(uri::name(uri).as_ref()).copied()
    }

    /// Where a node is, for a diagnostic.
    #[must_use]
    pub fn loc(&self, doc: DocId, node: NodeId) -> Loc {
        Loc {
            doc,
            offset: self.get(doc).map_or(0, |d| d.tree.offset(node)),
        }
    }

    /// A place as `uri:line:column` and its JSON Pointer, for a person to read.
    #[must_use]
    pub fn describe(&self, at: Loc) -> String {
        let Some(d) = self.get(at.doc) else {
            return String::from("?");
        };
        let before = d.tree.text().get(..at.offset as usize).unwrap_or("");
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        format!("{}:{line}:{column}", d.uri)
    }
}
