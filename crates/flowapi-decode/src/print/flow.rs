//! Three facts about the compiled schemas the printer needs before it prints any: which schemas
//! can give back a value other than the one they were given (a tolerance rule changes it, or a
//! schema whose value they keep does); which collect the properties and items they evaluate
//! (those applied in place under an `unevaluated*`); and which unions are discriminated by a
//! property every branch fixes with `const`, so only the branches with the value's tag need run.

use crate::compile::Compiled;
use crate::ir::{Body, Checks, Id};

/// The schemas applied in place, to the same value, whose evaluation counts for an
/// `unevaluated*` beside them when they pass: all but `not`'s.
pub(super) fn in_place(compiled: &Compiled, c: &Checks) -> Vec<Id> {
    let mut out: Vec<Id> = c.all.clone();
    out.extend(c.any.iter().flatten().copied());
    out.extend(c.one.iter().flatten().copied());
    if let Some(w) = &c.when {
        out.push(w.test);
        out.extend(w.then);
        out.extend(w.otherwise);
    }
    out.extend(c.object.dependent_schemas.iter().map(|(_, id)| *id));
    for d in &c.dynamic {
        out.push(d.own);
        let found = compiled.anchors.iter().filter(|(n, _)| *n == d.name);
        out.extend(found.flat_map(|(_, list)| list.iter().map(|(_, id)| *id)));
    }
    out
}

/// The schemas whose value a decoder keeps, as opposed to those it only tests (`not`, `if`,
/// `contains`, `propertyNames`), whose value is never part of the result.
pub(super) fn kept(compiled: &Compiled, c: &Checks) -> Vec<Id> {
    let o = &c.object;
    let a = &c.array;
    let mut out: Vec<Id> = o.properties.iter().map(|p| p.schema).collect();
    out.extend(o.patterns.iter().map(|(_, id)| *id));
    out.extend(o.additional);
    out.extend(a.prefix.iter().copied());
    out.extend(a.items);
    out.extend(c.unevaluated_properties);
    out.extend(c.unevaluated_items);
    let test = c.when.as_ref().map(|w| w.test);
    out.extend(
        in_place(compiled, c)
            .into_iter()
            .filter(|&id| Some(id) != test),
    );
    out
}

/// Whether each schema collects what it evaluates for an `unevaluated*` it is applied under,
/// as a fixpoint from each `unevaluated*` that can refuse something down the in-place edges.
pub(crate) fn collects(compiled: &Compiled) -> Vec<bool> {
    let mut out = vec![false; compiled.nodes.len()];
    let mut stack: Vec<Id> = Vec::new();
    for node in &compiled.nodes {
        if let Body::Checks(c) = &node.body
            && unevaluated(compiled, c)
        {
            stack.extend(in_place(compiled, c));
        }
    }
    while let Some(id) = stack.pop() {
        let Some(slot) = out.get_mut(id.index()) else {
            continue;
        };
        if *slot {
            continue;
        }
        *slot = true;
        if let Some(Body::Checks(c)) = compiled.node(id).map(|n| &n.body) {
            stack.extend(in_place(compiled, c));
        }
    }
    out
}

/// Whether a schema has an `unevaluated*` that can refuse something: not `true` or `{}`.
pub(crate) fn unevaluated(compiled: &Compiled, c: &Checks) -> bool {
    let refuses = |id: Option<Id>| {
        id.is_some_and(|id| !matches!(compiled.node(id).map(|n| &n.body), Some(Body::Any)))
    };
    refuses(c.unevaluated_properties) || refuses(c.unevaluated_items)
}

/// Whether each schema can change the value it is given, as a fixpoint over the references.
pub(super) fn transforms(compiled: &Compiled) -> Vec<bool> {
    let checks = |i: usize| match compiled.nodes.get(i).map(|n| &n.body) {
        Some(Body::Checks(c)) => Some(&**c),
        Some(Body::Any | Body::Never) | None => None,
    };
    let mut out: Vec<bool> = (0..compiled.nodes.len())
        .map(|i| {
            checks(i).is_some_and(|c| {
                c.array.skip_invalid
                    || c.object
                        .properties
                        .iter()
                        .any(|p| p.lenient.on_error.is_some() || p.lenient.on_null.is_some())
            })
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..out.len() {
            let now = out.get(i).copied().unwrap_or(true);
            if now {
                continue;
            }
            let any = checks(i).is_some_and(|c| {
                kept(compiled, c)
                    .iter()
                    .any(|id| out.get(id.index()).copied().unwrap_or(false))
            });
            if any && let Some(slot) = out.get_mut(i) {
                *slot = true;
                changed = true;
            }
        }
    }
    out
}

/// A union whose branches fix one property's value with `const`.
pub(super) struct Dispatch {
    /// The property.
    pub(super) key: String,
    /// Each tag with the branches that can pass for it, in the union's order: the branches with
    /// that tag and those without one.
    pub(super) table: Vec<(String, Vec<Id>)>,
    /// The branches without a tag: all that can pass when the value has none.
    pub(super) rest: Vec<Id>,
}

/// The tag a branch fixes for `key`: a required property whose schema is a string `const`. A
/// branch that is only a reference is followed.
fn tag(compiled: &Compiled, branch: Id, key: Option<&str>) -> Option<(String, String)> {
    let mut id = branch;
    for _ in 0..8 {
        let Some(Body::Checks(c)) = compiled.node(id).map(|n| &n.body) else {
            return None;
        };
        if let Some(next) = c.alias() {
            id = next;
            continue;
        }
        return c.object.properties.iter().find_map(|p| {
            let wanted = key.is_none_or(|k| k == p.key);
            let required = c.object.required.contains(&p.key);
            let Some(Body::Checks(pc)) = compiled.node(p.schema).map(|n| &n.body) else {
                return None;
            };
            let s = pc.constant.as_ref()?.string.clone()?;
            (wanted && required).then(|| (p.key.clone(), s))
        });
    }
    None
}

/// The dispatch of a union, when at least two of its branches are tagged by one property.
pub(super) fn dispatch(compiled: &Compiled, branches: &[Id]) -> Option<Dispatch> {
    let key = branches.iter().find_map(|&b| tag(compiled, b, None))?.0;
    let tags: Vec<Option<String>> = branches
        .iter()
        .map(|&b| tag(compiled, b, Some(&key)).map(|(_, t)| t))
        .collect();
    if tags.iter().filter(|t| t.is_some()).count() < 2 {
        return None;
    }
    let rest: Vec<Id> = branches
        .iter()
        .zip(&tags)
        .filter(|(_, t)| t.is_none())
        .map(|(b, _)| *b)
        .collect();
    let mut table: Vec<(String, Vec<Id>)> = Vec::new();
    for t in tags.iter().flatten() {
        if table.iter().any(|(k, _)| k == t) {
            continue;
        }
        let ids = branches
            .iter()
            .zip(&tags)
            .filter(|(_, x)| x.as_ref().is_none_or(|x| x == t))
            .map(|(b, _)| *b)
            .collect();
        table.push((t.clone(), ids));
    }
    Some(Dispatch { key, table, rest })
}
