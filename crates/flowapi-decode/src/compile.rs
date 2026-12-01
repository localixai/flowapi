//! Schemas compiled into [`Node`]s, read from the documents through the core's schema layer:
//! each key read as a [`Keyword`] in its dialect, a reference resolved by the core's index. The
//! lowered types are wider than their schemas on purpose; a decoder must not be, so it is built
//! from the schema text, every keyword given a [`Role`](role::Role).
//!
//! A schema is compiled once, however many places reach it; the work is a stack, not recursion
//! (G1). The named schemas come first, so each keeps its name, and every other schema is named
//! after the first named one that reaches it.

mod dynamic;
mod keywords;
mod literal;
mod regex;
mod role;
mod unicode;

pub(crate) use literal::{literal as literal_of, quote};

use crate::ir::{Body, Checks, Id, Node};
use crate::tolerance::Rules;
use flowapi::id::{DocId, NodeId};
use flowapi::json::{Tree, Value};
use flowapi::schema::{Index, Keyword, Resource, scoped};
use flowapi::source::node_pointer;
use flowapi::{Diagnostics, Dialect, Documents};
use std::collections::HashMap;
use std::sync::Arc;

/// Every schema reached from the named ones.
#[derive(Debug)]
pub(crate) struct Compiled {
    pub(crate) nodes: Vec<Node>,
    /// The name of each node's function: `<name>$` for a named schema, `<owner>$<n>` for the
    /// others, so none is a type's name or a runtime helper's.
    pub(crate) names: Vec<String>,
    /// The named schemas, in the order given.
    pub(crate) roots: Vec<(String, Id)>,
    /// For each `$dynamicAnchor` name a `$dynamicRef` reaches: the resources holding an anchor of
    /// that name, each with its schema.
    pub(crate) anchors: Vec<(String, Vec<(u32, Id)>)>,
    /// Every schema reached, by where it is: looked up, never walked into output (G4).
    pub(crate) reached: HashMap<(DocId, NodeId), Id>,
}

impl Compiled {
    /// Whether a schema is among those reached.
    pub(crate) fn reaches(&self, r: &Resource) -> bool {
        self.reached.contains_key(&(r.doc, r.node))
    }

    /// A node.
    pub(crate) fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.get(id.index())
    }

    /// The name of a node's function.
    pub(crate) fn name(&self, id: Id) -> &str {
        self.names.get(id.index()).map_or("", String::as_str)
    }

    /// The schema a reference to `id` reaches: `id`, past the schemas that only refer to another
    /// (`$ref`, or `allOf` of one). A cycle of them, or one longer than 64, is left at `id`.
    pub(crate) fn past_aliases(&self, id: Id) -> Id {
        let mut at = id;
        for _ in 0..64 {
            match self.node(at).map(|n| &n.body) {
                Some(Body::Checks(c)) => match c.alias() {
                    Some(next) if next != id => at = next,
                    Some(_) | None => return at,
                },
                Some(Body::Any | Body::Never) | None => return at,
            }
        }
        id
    }

    /// Whether a `$dynamicRef` resolves through the dynamic scope: then every function keeps its
    /// resource on the scope while it runs.
    pub(crate) fn dynamic(&self) -> bool {
        self.anchors.iter().any(|(_, list)| !list.is_empty())
            || self
                .nodes
                .iter()
                .any(|n| matches!(&n.body, Body::Checks(c) if !c.dynamic.is_empty()))
    }
}

/// The compiler's state.
pub(crate) struct Compiler<'a, 't> {
    docs: &'a Documents<'t>,
    index: &'a Index,
    rules: &'a Rules,
    nodes: Vec<Node>,
    names: Vec<String>,
    memo: HashMap<(DocId, NodeId), Id>,
    stack: Vec<(Id, Resource)>,
    owner: String,
    count: usize,
    diags: Diagnostics,
    /// Each schema resource's base URI, by its index.
    bases: Vec<Arc<str>>,
    base_ids: HashMap<Arc<str>, u32>,
    /// The `$dynamicAnchor` names a `$dynamicRef` reaches.
    dynamic_names: Vec<String>,
}

/// Compiles the named schemas and every schema they reach.
pub(crate) fn compile(
    docs: &Documents<'_>,
    index: &Index,
    rules: &Rules,
    roots: &[(String, Resource)],
) -> (Compiled, Diagnostics) {
    let mut c = Compiler {
        docs,
        index,
        rules,
        nodes: Vec::new(),
        names: Vec::new(),
        memo: HashMap::new(),
        stack: Vec::new(),
        owner: String::new(),
        count: 0,
        diags: Diagnostics::default(),
        bases: Vec::new(),
        base_ids: HashMap::new(),
        dynamic_names: Vec::new(),
    };
    let mut named = Vec::new();
    for (name, r) in roots {
        let fresh = !c.memo.contains_key(&(r.doc, r.node));
        c.owner.clone_from(name);
        if let Some(id) = c.reach(r.clone()) {
            if fresh && let Some(n) = c.names.get_mut(id.index()) {
                *n = format!("{name}$");
            }
            named.push((name.clone(), id));
        }
    }
    // Each named schema's stack is walked before the next one's, so inner schemas are numbered
    // after their owner.
    let pending: Vec<(Id, Resource)> = std::mem::take(&mut c.stack);
    for (id, r) in pending {
        let owner = c.name_of(id);
        c.owner.clear();
        c.owner.push_str(owner.trim_end_matches('$'));
        c.count = 0;
        c.stack.push((id, r));
        c.drain();
    }
    let anchors = c.anchors();
    let compiled = Compiled {
        nodes: c.nodes,
        names: c.names,
        roots: named,
        anchors,
        reached: c.memo,
    };
    (compiled, c.diags)
}

impl Compiler<'_, '_> {
    fn name_of(&self, id: Id) -> String {
        self.names.get(id.index()).cloned().unwrap_or_default()
    }

    /// Compiles every schema waiting.
    fn drain(&mut self) {
        while let Some((id, r)) = self.stack.pop() {
            self.compile_node(id, &r);
        }
    }

    /// The node of a schema, compiled later if it is new.
    pub(super) fn reach(&mut self, r: Resource) -> Option<Id> {
        if let Some(&id) = self.memo.get(&(r.doc, r.node)) {
            return Some(id);
        }
        let id = Id::new(self.nodes.len())?;
        let docs = self.docs;
        let tree = &docs.get(r.doc)?.tree;
        let pointer = node_pointer(tree, r.node);
        let resource = self.resource(scoped(tree, &r).base);
        self.nodes.push(Node {
            pointer,
            resource,
            copies: 0,
            body: Body::Any,
        });
        self.count += 1;
        self.names.push(format!("{}${}", self.owner, self.count));
        self.memo.insert((r.doc, r.node), id);
        self.stack.push((id, r));
        Some(id)
    }

    /// A schema held by the one read in `scope`.
    pub(super) fn child(&mut self, scope: &Resource, node: NodeId) -> Option<Id> {
        self.reach(Resource {
            doc: scope.doc,
            node,
            base: Arc::clone(&scope.base),
            dialect: scope.dialect,
        })
    }

    fn compile_node(&mut self, id: Id, at: &Resource) {
        let docs = self.docs;
        let Some(doc) = docs.get(at.doc) else { return };
        let tree = &doc.tree;
        let body = match tree.value(at.node) {
            Value::Bool(true) => Body::Any,
            Value::Bool(false) => Body::Never,
            Value::Object(_) => self.schema(tree, at),
            Value::Null | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                self.error(
                    at.doc,
                    at.node,
                    "decode.schema",
                    "a schema is an object or a boolean",
                );
                Body::Never
            }
        };
        if let Some(n) = self.nodes.get_mut(id.index()) {
            n.body = body;
        }
    }

    /// An object schema's checks; [`Body::Any`] when it holds none.
    fn schema(&mut self, tree: &Tree<'_>, at: &Resource) -> Body {
        let scope = scoped(tree, at);
        if !self.dialect(tree, &scope) {
            return Body::Any;
        }
        let mut checks = Checks::default();
        for m in tree.members(at.node) {
            let Some(key) = tree.string(m.key) else {
                continue;
            };
            let keyword = Keyword::of(&key, scope.dialect);
            self.keyword(tree, &scope, &key, keyword, m.value, &mut checks);
        }
        if checks.is_empty() {
            Body::Any
        } else {
            Body::Checks(Box::new(checks))
        }
    }

    /// Whether the schema is read as JSON Schema 2020-12, the one dialect decoders read; an
    /// error when not, and for a `$schema` naming a meta-schema whose vocabularies are not known.
    fn dialect(&mut self, tree: &Tree<'_>, scope: &Resource) -> bool {
        if let Some(n) = tree.get(scope.node, "$schema") {
            let known = tree
                .as_str(n)
                .is_some_and(|s| Dialect::from_uri(&s).is_some());
            if !known {
                let message = "decoders read the 2020-12 meta-schema; this `$schema` names another, \
                               whose vocabularies they do not know";
                self.error(scope.doc, n, "decode.dialect", message);
                return false;
            }
        }
        if scope.dialect == Dialect::Draft2020 {
            return true;
        }
        let message = format!(
            "decoders read JSON Schema 2020-12; this schema is read as {:?}",
            scope.dialect
        );
        self.error(scope.doc, scope.node, "decode.dialect", message);
        false
    }

    pub(super) fn error(
        &mut self,
        doc: DocId,
        node: NodeId,
        code: &'static str,
        message: impl Into<String>,
    ) {
        let at = self.docs.loc(doc, node);
        self.diags.error(code, at, message);
    }

    pub(super) fn warn(
        &mut self,
        doc: DocId,
        node: NodeId,
        code: &'static str,
        message: impl Into<String>,
    ) {
        let at = self.docs.loc(doc, node);
        self.diags.warn(code, at, message);
    }

    pub(super) fn rules(&self) -> &Rules {
        self.rules
    }

    pub(super) fn resolve(&mut self, scope: &Resource, reference: &str, at: NodeId) -> Option<Id> {
        let target = self
            .index
            .resolve(self.docs, &scope.base, reference, scope.dialect);
        match target {
            flowapi::schema::Target::Found(r) => self.reach(r),
            flowapi::schema::Target::Missing(uri) => {
                let message =
                    format!("`$ref` {reference} names no schema among the documents ({uri})");
                self.error(scope.doc, at, "decode.ref", message);
                None
            }
        }
    }
}
