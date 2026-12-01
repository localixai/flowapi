//! Schema resources and `$dynamicRef` (2020-12 §8.2.3.2). Every node knows the resource it is in
//! (its base URI's index); the printed functions keep the resources entered on a stack, outermost
//! first, which is the dynamic scope. A `$dynamicRef` whose target holds a `$dynamicAnchor` of the
//! fragment's name looks through that scope for the outermost resource with such an anchor; any
//! other is a `$ref`. The resources that may hold the anchor are all those the program reaches,
//! found as a fixpoint once every schema is compiled.

use super::Compiler;
use crate::ir::{Checks, Dynamic, Id};
use flowapi::Dialect;
use flowapi::id::NodeId;
use flowapi::json::Tree;
use flowapi::schema::{Resource, Target};
use std::sync::Arc;

/// Whether the schema at `node` declares `$dynamicAnchor: name`.
fn anchored(tree: &Tree<'_>, node: NodeId, name: &str) -> bool {
    tree.get(node, "$dynamicAnchor")
        .and_then(|n| tree.as_str(n))
        .is_some_and(|a| a == name)
}

impl Compiler<'_, '_> {
    /// The index of the resource whose base URI is `base`.
    pub(super) fn resource(&mut self, base: Arc<str>) -> u32 {
        if let Some(&id) = self.base_ids.get(&base) {
            return id;
        }
        let id = u32::try_from(self.bases.len()).unwrap_or(u32::MAX);
        self.bases.push(Arc::clone(&base));
        self.base_ids.insert(base, id);
        id
    }

    /// A `$dynamicRef`: dynamic when its target is the `$dynamicAnchor` its fragment names.
    pub(super) fn dynamic_ref(
        &mut self,
        scope: &Resource,
        reference: &str,
        at: NodeId,
        checks: &mut Checks,
    ) {
        let target = self
            .index
            .resolve(self.docs, &scope.base, reference, scope.dialect);
        let Target::Found(r) = target else {
            let message = format!("`$dynamicRef` {reference} names no schema among the documents");
            self.error(scope.doc, at, "decode.ref", message);
            return;
        };
        let name = reference
            .split_once('#')
            .map(|(_, f)| f)
            .filter(|f| !f.is_empty() && !f.starts_with('/'));
        let docs = self.docs;
        let held = docs.get(r.doc).map(|d| &d.tree);
        let dynamic = name.filter(|n| held.is_some_and(|t| anchored(t, r.node, n)));
        let Some(own) = self.reach(r) else { return };
        match dynamic {
            Some(n) => {
                if !self.dynamic_names.iter().any(|d| d == n) {
                    self.dynamic_names.push(n.to_owned());
                }
                checks.dynamic.push(Dynamic {
                    name: n.to_owned(),
                    own,
                });
            }
            None => checks.all.push(own),
        }
    }

    /// For each anchor name, the resources holding it, compiling their anchors' schemas until no
    /// new schema (and so no new resource) is reached.
    pub(super) fn anchors(&mut self) -> Vec<(String, Vec<(u32, Id)>)> {
        let mut out = Vec::new();
        self.owner.clear();
        self.owner.push_str("$dynamic");
        loop {
            let before = self.nodes.len();
            out.clear();
            for name in self.dynamic_names.clone() {
                let mut found = Vec::new();
                for (rid, base) in self.bases.clone().iter().enumerate() {
                    let fragment = format!("#{name}");
                    let target = self
                        .index
                        .resolve(self.docs, base, &fragment, Dialect::Draft2020);
                    let Target::Found(r) = target else { continue };
                    let docs = self.docs;
                    let held = docs
                        .get(r.doc)
                        .is_some_and(|d| anchored(&d.tree, r.node, &name));
                    let rid = u32::try_from(rid).unwrap_or(u32::MAX);
                    if held && let Some(id) = self.reach(r) {
                        found.push((rid, id));
                    }
                }
                out.push((name, found));
            }
            self.drain();
            if self.nodes.len() == before {
                return out;
            }
        }
    }
}
