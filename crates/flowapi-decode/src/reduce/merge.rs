//! Schemas whose functions would print the same merged into one. A protocol writes one shape in
//! many places (ACP's `_meta`, its `Annotations` under every content block), each compiled to a
//! node of its own; printed apart they are the same function under many names.
//!
//! Two schemas are the same when their checks are equal and the schemas they hold are, in turn,
//! the same: the coarsest such partition, found by refining one class of every schema until no
//! class splits (cycles included, as a reference back to a schema is a class like any other).
//! What else a function's text depends on is part of the first comparison: whether it collects
//! what it evaluates (decided by the schemas that hold it), and, in a program whose `$dynamicRef`
//! resolves through the dynamic scope, the resource it puts on the scope. Its pointer is only a
//! comment, which then says how many other schemas the kept one stands for (`copies`).
//!
//! Each class keeps its first schema in compile order (a named type's before the schemas inside
//! it), and every reference to another member, a named type's decoder too, becomes a reference to
//! it. The members' functions are then called by nothing and not printed. Classes are numbered in
//! the order their first schema was compiled, and maps are only looked up, so the result does not
//! depend on hashing (G4).

use super::ids_mut;
use super::key::key;
use crate::compile::Compiled;
use crate::ir::{Body, Id};
use crate::print::collects;
use std::collections::HashMap;

/// The compiled schemas with each class of equal ones merged into its first.
pub(super) fn merge(mut compiled: Compiled) -> Compiled {
    let dynamic = compiled.dynamic();
    if !dynamic {
        compiled = past_aliases(compiled);
    }
    let collected = collects(&compiled);
    let mut class: Vec<u32> = vec![0; compiled.nodes.len()];
    let mut count = 1;
    loop {
        // What a schema's function prints but for its name and its pointer: its class so far,
        // whether it collects, its resource where that is printed, and its checks.
        let mut keys: HashMap<String, u32> = HashMap::new();
        let mut next = Vec::with_capacity(class.len());
        for (i, node) in compiled.nodes.iter().enumerate() {
            let own = class.get(i).copied().unwrap_or(0);
            let collects = u8::from(collected.get(i).copied().unwrap_or(false));
            let resource = if dynamic { node.resource } else { 0 };
            let key = format!("{own} {collects} {resource} {}", key(&node.body, &class));
            let fresh = u32::try_from(keys.len()).unwrap_or(u32::MAX);
            next.push(*keys.entry(key).or_insert(fresh));
        }
        class = next;
        let stable = keys.len() == count;
        count = keys.len();
        if stable {
            break;
        }
    }
    let mut first: Vec<Option<Id>> = vec![None; count];
    for (i, &k) in class.iter().enumerate() {
        match first.get_mut(k as usize) {
            Some(slot @ None) => *slot = Id::new(i),
            Some(Some(kept)) => {
                if let Some(node) = compiled.nodes.get_mut(kept.index()) {
                    node.copies += 1;
                }
            }
            None => {}
        }
    }
    let canonical: Vec<Id> = class
        .iter()
        .enumerate()
        .filter_map(|(i, &k)| {
            first
                .get(k as usize)
                .copied()
                .flatten()
                .or_else(|| Id::new(i))
        })
        .collect();
    let mut compiled = remap(compiled, &canonical);
    for (_, list) in &mut compiled.anchors {
        for (_, id) in list {
            *id = canonical.get(id.index()).copied().unwrap_or(*id);
        }
    }
    // `reached` is only asked whether a schema was reached, never for its id: left as compiled.
    compiled
}

/// Every reference made to the schema it reaches past those that only refer to another, which
/// the printer follows anyway (`Printer::target`), so that a `$ref` to a shape and the shape
/// written in place compare equal. Not in a program with a dynamic scope: there each schema's
/// function puts its own resource on the scope, so none is skipped.
fn past_aliases(compiled: Compiled) -> Compiled {
    let target: Vec<Id> = (0..compiled.nodes.len())
        .filter_map(Id::new)
        .map(|id| compiled.past_aliases(id))
        .collect();
    remap(compiled, &target)
}

/// Every reference made and every named schema moved to the schema `to` gives for it.
fn remap(mut compiled: Compiled, to: &[Id]) -> Compiled {
    for node in &mut compiled.nodes {
        if let Body::Checks(c) = &mut node.body {
            ids_mut(c, to);
        }
    }
    for (_, id) in &mut compiled.roots {
        *id = to.get(id.index()).copied().unwrap_or(*id);
    }
    compiled
}
