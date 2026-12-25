//! Unions and intersections simplified. An intersection's parts that are shapes of the
//! schema's own (not a named type) merge into one shape; kinds another part rules out are
//! dropped from it; what is left adds nothing is dropped. Each rewrite keeps the values.

use super::kinds::step;
use crate::graph::{Branches, Graph, Kind, Kinds, Type};
use crate::id::TypeId;
use std::collections::HashMap;

mod branch;
mod distribute;

/// No more types than this many times the graph's own are made by merging; past it an
/// intersection stays as it is, which is sound.
const GROWTH: usize = 4;

pub(super) struct Merger<'g, 't> {
    pub(super) graph: &'g mut Graph<'t>,
    pub(super) kinds: &'g mut Vec<Kinds>,
    made: HashMap<Vec<TypeId>, TypeId>,
    named: Vec<bool>,
    pub(super) budget: usize,
    changed: bool,
}

/// Simplifies every union and intersection, those it makes among them.
pub(super) fn simplify(graph: &mut Graph<'_>, kinds: &mut Vec<Kinds>) {
    let mut named = vec![false; graph.len()];
    for root in &graph.roots {
        if let Some(slot) = named.get_mut(root.ty.index()) {
            *slot = true;
        }
    }
    let budget = graph.len().saturating_mul(GROWTH).saturating_add(10_000);
    let mut m = Merger {
        graph,
        kinds,
        made: HashMap::new(),
        named,
        budget,
        changed: false,
    };
    // Children before parents: a schema's parts are queued after it, so they have higher ids,
    // and so have the types the merging makes; a union must be flat before an intersection meets
    // it. A pass that changed something is followed by another, so a part made late is met by
    // its parent too; a loop, not recursion (G1), bounded by `ROUNDS`.
    for _ in 0..ROUNDS {
        m.changed = false;
        for i in (0..m.graph.len()).rev() {
            if let Some(id) = TypeId::new(i) {
                m.simplify(id);
            }
        }
        if !m.changed {
            break;
        }
    }
}

/// The most passes over the graph; past it a type stays as the last pass left it, which is sound.
const ROUNDS: usize = 8;

impl<'t> Merger<'_, 't> {
    pub(super) fn kind_of(&self, id: TypeId) -> Kinds {
        self.kinds.get(id.index()).copied().unwrap_or(Kinds::ALL)
    }

    pub(super) fn is_named(&self, id: TypeId) -> bool {
        self.named.get(id.index()).copied().unwrap_or(false)
    }

    fn set(&mut self, id: TypeId, kind: Kind<'t>) {
        if let Some(ty) = self.graph.types.get_mut(id.index())
            && ty.kind != kind
        {
            ty.kind = kind;
            self.changed = true;
        }
        let k = step(self.graph, self.kinds, id);
        if let Some(slot) = self.kinds.get_mut(id.index()) {
            *slot = k;
        }
    }

    /// The intersection of two types, made once per pair.
    pub(super) fn both(&mut self, a: TypeId, b: TypeId) -> TypeId {
        let any = TypeId::FIRST;
        if a == b || b == any {
            return a;
        }
        if a == any {
            return b;
        }
        let mut key = vec![a, b];
        key.sort_unstable();
        if let Some(&t) = self.made.get(&key) {
            return t;
        }
        let mut ty = Type::of(Kind::Intersection(key.clone()));
        ty.merged.clone_from(&key);
        let t = self.graph.push(ty);
        let k = self.kind_of(a).meet(self.kind_of(b));
        self.kinds.push(k);
        self.made.insert(key, t);
        t
    }

    fn simplify(&mut self, id: TypeId) {
        match self.graph.get(id).kind.clone() {
            Kind::Union(ms) => self.union(id, &ms),
            Kind::Intersection(ms) => self.intersection(id, &ms),
            Kind::Any | Kind::Never | Kind::Value(_) | Kind::Alias(_) => {}
        }
    }

    fn union(&mut self, id: TypeId, ms: &[TypeId]) {
        let mut out: Vec<TypeId> = Vec::new();
        let mut taken: Vec<TypeId> = Vec::new();
        for &m in ms {
            // An unnamed alias is what it stands for: `Any` or `Never` behind one counts as such.
            let m = self.through(m).unwrap_or(m);
            match &self.graph.get(m).kind {
                Kind::Any => return self.set(id, Kind::Any),
                Kind::Never => {}
                Kind::Union(inner) if !self.is_named(m) && m != id => {
                    out.extend(inner.iter().copied().filter(|t| *t != id));
                    taken.push(m);
                }
                Kind::Union(_) | Kind::Intersection(_) | Kind::Value(_) | Kind::Alias(_) => {
                    out.push(m)
                }
            }
        }
        self.keep_discriminator(id, &taken);
        dedupe(&mut out);
        let kind = match out.as_slice() {
            [] => Kind::Never,
            [one] => Kind::Alias(*one),
            _ => Kind::Union(out),
        };
        self.set(id, kind);
    }

    fn intersection(&mut self, id: TypeId, ms: &[TypeId]) {
        let mut parts: Vec<TypeId> = Vec::new();
        for &m in ms {
            let m = self.through(m).unwrap_or(m);
            match &self.graph.get(m).kind {
                Kind::Any => {}
                Kind::Never => return self.set(id, Kind::Never),
                Kind::Intersection(inner) if !self.is_named(m) && m != id => {
                    parts.extend(inner.iter().copied())
                }
                Kind::Intersection(_) | Kind::Union(_) | Kind::Value(_) | Kind::Alias(_) => {
                    parts.push(m)
                }
            }
        }
        dedupe(&mut parts);
        self.keep_reserved(id, &parts);
        let allowed = parts
            .iter()
            .map(|&m| self.kind_of(m))
            .fold(Kinds::ALL, Kinds::meet);
        if allowed.is_empty() {
            return self.set(id, Kind::Never);
        }
        // A part that is an unnamed shape, or an unnamed alias of one, merges with the others.
        let (own, mut others): (Vec<TypeId>, Vec<TypeId>) = parts
            .into_iter()
            .map(|m| self.unnamed_shape(m).unwrap_or(m))
            .partition(|&m| matches!(self.graph.get(m).kind, Kind::Value(_)) && !self.is_named(m));
        let mut merged: Option<Branches<'t>> = None;
        for m in own {
            let Kind::Value(b) = self.graph.get(m).kind.clone() else {
                continue;
            };
            merged = Some(match merged {
                None => b,
                Some(acc) if self.graph.len() < self.budget => self.meet(acc, &b),
                Some(acc) => {
                    others.push(m);
                    acc
                }
            });
        }
        if let Some(mut b) = merged {
            b.keep(allowed);
            if b.kinds().is_empty() {
                return self.set(id, Kind::Never);
            }
            if others.is_empty() {
                return self.set(id, Kind::Value(b));
            }
            // The shape adds nothing only when it says no more than "these kinds" and the other
            // parts allow no kind outside them.
            let rest = others
                .iter()
                .map(|&m| self.kind_of(m))
                .fold(Kinds::ALL, Kinds::meet);
            if !branch::narrows(&b, allowed) && b.kinds().has(rest) {
                return self.set(id, collapse(others));
            }
            if self.distribute(&b, &mut others, allowed) {
                return self.set(id, collapse(others));
            }
            let k = b.kinds();
            others.push(self.graph.push(Type::of(Kind::Value(b))));
            self.kinds.push(k);
        }
        if let Some(kind) = self.split(&others) {
            return self.set(id, kind);
        }
        self.set(id, collapse(others));
    }
}

impl Merger<'_, '_> {
    /// What names a member of a union taken into `id` names it there.
    fn keep_discriminator(&mut self, id: TypeId, taken: &[TypeId]) {
        let said = taken
            .iter()
            .find_map(|&m| self.graph.get(m).discriminator.clone());
        if let Some(ty) = self.graph.types.get_mut(id.index())
            && ty.discriminator.is_none()
        {
            ty.discriminator = said;
        }
    }

    /// What one part's `not` says of a property is true of the values of all of them.
    fn keep_reserved(&mut self, id: TypeId, parts: &[TypeId]) {
        let said = parts
            .iter()
            .find_map(|&m| self.graph.get(m).reserved.clone());
        if let Some(ty) = self.graph.types.get_mut(id.index())
            && ty.reserved.is_none()
        {
            ty.reserved = said;
        }
    }
}

fn collapse(parts: Vec<TypeId>) -> Kind<'static> {
    match parts.as_slice() {
        [] => Kind::Any,
        [one] => Kind::Alias(*one),
        _ => Kind::Intersection(parts),
    }
}

fn dedupe(list: &mut Vec<TypeId>) {
    let mut seen = Vec::with_capacity(list.len());
    list.retain(|t| {
        let fresh = !seen.contains(t);
        if fresh {
            seen.push(*t);
        }
        fresh
    });
}
