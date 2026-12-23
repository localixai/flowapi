//! Which types are declared, in the output's order: the description's own, then each type that
//! needs a name, in the order a walk from them reaches it. The walks keep their own stacks: no
//! recursion, whatever the graph (G1).

use super::MAX_INLINE;
use crate::graph::{Graph, Kind};
use crate::id::TypeId;
use crate::program::Program;

/// A type to declare, and the name the description gives it, if any.
pub(super) struct Wanted {
    pub(super) ty: TypeId,
    pub(super) name: Option<String>,
    /// For a type the graph made (a merge, with no schema of its own): where it was first met,
    /// the nearest type above it that has a name or a schema, and the place under that type, a
    /// word per step (`sort_by item`). Its name is made from them.
    pub(super) at: Option<(TypeId, Vec<String>)>,
}

/// The types each other type refers to.
fn children(graph: &Graph<'_>, id: TypeId) -> Vec<TypeId> {
    places(graph, id).into_iter().map(|(t, _)| t).collect()
}

/// The types a type refers to, each with the word for its place: a property's name, `item`,
/// `value` (another property's), `variant` (a union's), `part` (an intersection's), or none
/// (an alias: the same thing).
fn places<'g>(graph: &'g Graph<'_>, id: TypeId) -> Vec<(TypeId, &'g str)> {
    match &graph.get(id).kind {
        Kind::Any | Kind::Never => Vec::new(),
        Kind::Union(ms) => ms.iter().map(|&m| (m, "variant")).collect(),
        Kind::Intersection(ms) => ms.iter().map(|&m| (m, "part")).collect(),
        Kind::Alias(t) => vec![(*t, "")],
        Kind::Value(b) => {
            let mut out = Vec::new();
            if let Some(a) = &b.array {
                out.extend(a.prefix.iter().map(|&t| (t, "item")));
                out.push((a.rest, "item"));
            }
            if let Some(o) = &b.object {
                out.extend(o.props.iter().map(|p| (p.ty, p.name.as_ref())));
                out.extend(o.patterns.iter().map(|p| (p.ty, "value")));
                out.push((o.rest, "value"));
                // Without patterns `extra` is `rest`: one type, one use, not two.
                if o.extra != o.rest {
                    out.push((o.extra, "value"));
                }
            }
            out
        }
    }
}

/// Whether printing a type twice would print a shape twice.
fn is_shape(graph: &Graph<'_>, id: TypeId) -> bool {
    match &graph.get(id).kind {
        Kind::Union(_) | Kind::Intersection(_) => true,
        Kind::Value(b) => {
            b.object.as_ref().is_some_and(|o| !o.props.is_empty())
                || b.array.as_ref().is_some_and(|a| !a.prefix.is_empty())
        }
        Kind::Any | Kind::Never | Kind::Alias(_) => false,
    }
}

pub(super) fn declared(graph: &Graph<'_>) -> Vec<Wanted> {
    let len = graph.len();
    let mut named = vec![false; len];
    let mut out: Vec<Wanted> = Vec::new();
    for root in graph.roots() {
        if named.get(root.ty.index()) == Some(&false) {
            mark(&mut named, root.ty);
            out.push(Wanted {
                ty: root.ty,
                name: Some(root.name.clone()),
                at: None,
            });
        }
    }
    let through = |named: &[bool], mut t: TypeId| {
        for _ in 0..=len {
            match &graph.get(t).kind {
                Kind::Alias(next) if !named.get(t.index()).copied().unwrap_or(false) => t = *next,
                Kind::Alias(_)
                | Kind::Any
                | Kind::Never
                | Kind::Value(_)
                | Kind::Union(_)
                | Kind::Intersection(_) => break,
            }
        }
        t
    };
    let mut uses = vec![0u32; len];
    let mut seen = vec![false; len];
    let mut stack: Vec<TypeId> = out.iter().map(|w| w.ty).collect();
    while let Some(t) = stack.pop() {
        if std::mem::replace(seen.get_mut(t.index()).unwrap_or(&mut true), true) {
            continue;
        }
        for c in children(graph, t) {
            let c = through(&named, c);
            if let Some(u) = uses.get_mut(c.index()) {
                *u = u.saturating_add(1);
            }
            stack.push(c);
        }
    }
    // One set of path marks for every walk: each walk clears its own marks as it unwinds.
    let mut on_path = vec![false; len];
    let mut i = 0;
    while let Some(decl) = out.get(i).map(|w| w.ty) {
        walk(
            graph,
            decl,
            &mut named,
            &mut on_path,
            &uses,
            &mut out,
            &through,
        );
        i += 1;
    }
    out
}

/// Walks a declaration's body as it will be printed inline, declaring what must not be: a
/// type met again on its own path, a shared shape, a shape past `MAX_INLINE` levels.
fn walk(
    graph: &Graph<'_>,
    decl: TypeId,
    named: &mut [bool],
    on_path: &mut [bool],
    uses: &[u32],
    out: &mut Vec<Wanted>,
    through: &dyn Fn(&[bool], TypeId) -> TypeId,
) {
    let mut stack: Vec<Frame<'_>> = vec![(decl, places(graph, decl), 0)];
    mark(on_path, decl);
    while let Some((t, kids, next)) = stack.last_mut() {
        let Some(&(c, _)) = kids.get(*next) else {
            if let Some(slot) = on_path.get_mut(t.index()) {
                *slot = false;
            }
            stack.pop();
            continue;
        };
        *next += 1;
        let c = through(named, c);
        if named.get(c.index()).copied().unwrap_or(true) {
            continue;
        }
        let again = on_path.get(c.index()).copied().unwrap_or(false);
        let shared = uses.get(c.index()).copied().unwrap_or(0) > 1 && is_shape(graph, c);
        if again || shared || stack.len() > MAX_INLINE {
            mark(named, c);
            let at = graph.get(c).origin.is_none().then(|| place(graph, &stack));
            out.push(Wanted {
                ty: c,
                name: None,
                at,
            });
            continue;
        }
        mark(on_path, c);
        stack.push((c, places(graph, c), 0));
    }
}

/// A type on a walk's path, the types it refers to with their places, and the next to visit.
type Frame<'g> = (TypeId, Vec<(TypeId, &'g str)>, usize);

/// Where the child last taken on `stack` is: the nearest type above it with a schema (the
/// declaration walked, at the latest), and the place under it, a word per step.
fn place(graph: &Graph<'_>, stack: &[Frame<'_>]) -> (TypeId, Vec<String>) {
    let mut words = Vec::new();
    let mut anchor = stack.first().map_or(TypeId::FIRST, |(t, _, _)| *t);
    for (i, (t, kids, next)) in stack.iter().enumerate().rev() {
        let word = next
            .checked_sub(1)
            .and_then(|n| kids.get(n))
            .map_or("", |k| k.1);
        if !word.is_empty() {
            words.push(word.to_owned());
        }
        if i == 0 || graph.get(*t).origin.is_some() {
            anchor = *t;
            break;
        }
    }
    words.reverse();
    (anchor, words)
}

fn mark(flags: &mut [bool], id: TypeId) {
    if let Some(slot) = flags.get_mut(id.index()) {
        *slot = true;
    }
}

impl Program<'_> {
    /// The program with no declaration but those these types and its operations reach, each under
    /// the name it has in the whole: a program that uses a part of a description names its types
    /// as any other does.
    #[must_use]
    pub fn reaching(mut self, types: impl IntoIterator<Item = TypeId>) -> Self {
        let mut reached = vec![false; self.graph.len()];
        let operations = self.graph.endpoints().iter().map(|e| e.ty);
        let mut stack: Vec<TypeId> = types.into_iter().chain(operations).collect();
        while let Some(ty) = stack.pop() {
            if let Some(seen @ false) = reached.get_mut(ty.index()) {
                *seen = true;
                stack.extend(children(&self.graph, ty));
            }
        }
        (self.decls).retain(|d| reached.get(d.ty.index()).copied().unwrap_or_default());
        self.names.fill(None);
        for (i, decl) in self.decls.iter().enumerate() {
            if let Some(name) = self.names.get_mut(decl.ty.index()) {
                *name = Some(i);
            }
        }
        self
    }
}
