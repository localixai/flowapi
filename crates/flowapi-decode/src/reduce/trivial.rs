//! Checks that can never refuse the values they are given, dropped. Each rule is exact on what
//! `JSON.parse` gives, and none drops a check that can fail:
//!
//! - `propertyNames` whose schema passes every string: a name in a parsed object is always a
//!   string. Such a schema is `true` or `{}`, or checks only the value itself with a `type` that is
//!   absent or names `string` and no `const`, `enum`, `minLength`, `maxLength` or `pattern` (a
//!   number's bounds never apply to a string). ACP writes `{"type": "string"}` on every `_meta`.
//! - A schema that is `true` or `{}` (or became one here) under `allOf`, `$ref` or
//!   `dependentSchemas`: it passes every value and evaluates nothing an `unevaluated*` reads.
//! - `additionalProperties`, `items` (without `x-deserialize-skip-invalid-items`),
//!   `unevaluatedProperties` and `unevaluatedItems` that are `true` or `{}`, on a schema that
//!   neither collects what it evaluates nor has an `unevaluated*` of its own that can refuse: they
//!   pass every value, and what they evaluate is then read by nothing.
//!
//! A schema left with no check is `true`. One drop can make another schema `true`, so the rules
//! run to a fixpoint; each round removes at least one check, so it ends.

use crate::compile::Compiled;
use crate::ir::{Body, Checks, Id, Types};
use crate::print::{collects, is_leaf};

/// The compiled schemas with every trivial check dropped.
pub(super) fn trivial(mut compiled: Compiled) -> Compiled {
    loop {
        // Read before any schema of this round changes; a change shows in the next round.
        let collected = collects(&compiled);
        let any: Vec<bool> = compiled
            .nodes
            .iter()
            .map(|n| matches!(n.body, Body::Any))
            .collect();
        let strings: Vec<bool> = compiled
            .nodes
            .iter()
            .map(|n| every_string(&n.body))
            .collect();
        let is = |facts: &[bool], id: Id| facts.get(id.index()).copied().unwrap_or(false);
        let mut changed = false;
        for (i, node) in compiled.nodes.iter_mut().enumerate() {
            let Body::Checks(c) = &mut node.body else {
                continue;
            };
            // As the printer decides it: what this schema evaluates is read when it collects,
            // or when an `unevaluated*` of its own can refuse something.
            let refuses = [c.unevaluated_properties, c.unevaluated_items]
                .into_iter()
                .flatten()
                .any(|u| !is(&any, u));
            let ev = collected.get(i).copied().unwrap_or(true) || refuses;
            changed |= drop(c, ev, &|id| is(&any, id), &|id| is(&strings, id));
            if c.is_empty() {
                node.body = Body::Any;
                changed = true;
            }
        }
        if !changed {
            return compiled;
        }
    }
}

/// Drops `c`'s trivial checks; whether it had any. `ev` when what it evaluates is read; `any`
/// whether a schema is `true`, `strings` whether it passes every string.
fn drop(c: &mut Checks, ev: bool, any: &dyn Fn(Id) -> bool, strings: &dyn Fn(Id) -> bool) -> bool {
    let before = c.all.len() + c.object.dependent_schemas.len();
    c.all.retain(|&id| !any(id));
    c.object.dependent_schemas.retain(|&(_, id)| !any(id));
    let mut changed = before != c.all.len() + c.object.dependent_schemas.len();
    changed |= take_if(&mut c.object.names, strings);
    if !ev {
        changed |= take_if(&mut c.object.additional, any);
        if !c.array.skip_invalid {
            changed |= take_if(&mut c.array.items, any);
        }
        changed |= take_if(&mut c.unevaluated_properties, any);
        changed |= take_if(&mut c.unevaluated_items, any);
    }
    changed
}

/// Empties `slot` when its schema is one `test` holds for; whether it did.
fn take_if(slot: &mut Option<Id>, test: &dyn Fn(Id) -> bool) -> bool {
    slot.take_if(|id| test(*id)).is_some()
}

/// Whether a schema passes every string.
fn every_string(body: &Body) -> bool {
    match body {
        Body::Any => true,
        Body::Checks(c) => {
            is_leaf(c)
                && c.types.is_none_or(|t| t.has(Types::STRING))
                && c.constant.is_none()
                && c.values.is_none()
                && c.min_length.is_none()
                && c.max_length.is_none()
                && c.patterns.is_empty()
        }
        Body::Never => false,
    }
}
