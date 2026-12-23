//! The protocol's named types built by the core's pipeline, as `flowapi::program` builds a
//! description's: the index, the graph with each named type a root under its name, the lowering
//! for the target, the names. The core names only a JSON Schema document's root; this layer names
//! every type the protocol holds through `graph::build`'s roots, so the core needs no change.

use crate::model::TypeRef;
use crate::protocol::Protocol;
use flowapi::id::TypeId;
use flowapi::schema::Resource;
use flowapi::{Diagnostics, Documents, Program, Target};

/// A protocol's types as a target is given them, each [`TypeRef`] with its type.
#[derive(Clone, Debug, PartialEq)]
pub struct Typed<'t> {
    program: Program<'t>,
    /// Each named type's id; `None` for one left out of the roots ([`program_keeping`]).
    types: Vec<Option<TypeId>>,
}

impl<'t> Typed<'t> {
    /// The types with no declaration but those these reach, each under the name it had.
    #[must_use]
    pub fn only(self, types: impl IntoIterator<Item = TypeRef>) -> Self {
        let ids: Vec<TypeId> = types.into_iter().filter_map(|t| self.type_of(t)).collect();
        Self {
            program: self.program.reaching(ids),
            types: self.types,
        }
    }

    /// The program.
    #[must_use]
    pub fn program(&self) -> &Program<'t> {
        &self.program
    }

    /// The type a named type was built into; `None` for one [`program_keeping`] left out.
    #[must_use]
    pub fn type_of(&self, ty: TypeRef) -> Option<TypeId> {
        self.types.get(ty.index()).copied().flatten()
    }

    /// The identifier a named type is declared under.
    #[must_use]
    pub fn name_of(&self, ty: TypeRef) -> Option<&str> {
        self.program.name_of(self.type_of(ty)?)
    }
}

/// Builds the protocol's types for a target. `None` when a diagnostic is an error.
#[must_use]
pub fn program<'t>(
    docs: &Documents<'t>,
    protocol: &Protocol,
    target: &dyn Target,
) -> (Option<Typed<'t>>, Diagnostics) {
    program_keeping(docs, protocol, target, &|_| true)
}

/// [`program`] with only the named types `keep` holds as roots. A type left out is still built
/// where a kept one reaches it, named as the core names a schema it reaches, and has no
/// [`Typed::type_of`]: an output prints a routing union only when another type refers to it.
#[must_use]
pub fn program_keeping<'t>(
    docs: &Documents<'t>,
    protocol: &Protocol,
    target: &dyn Target,
    keep: &dyn Fn(TypeRef) -> bool,
) -> (Option<Typed<'t>>, Diagnostics) {
    let (_, all, mut diags) = flowapi::spec::roots(docs);
    let index = flowapi::spec::index(docs, &all);
    for (uri, doc, node) in index.duplicates() {
        let at = docs.loc(*doc, *node);
        let message = format!("`$id` {uri} names another schema already; the first one keeps it");
        diags.warn("jsonschema-2020-12.core.$id", at, message);
    }
    let kept: Vec<bool> = (0..protocol.types().len())
        .map(|i| TypeRef::new(i).is_some_and(keep))
        .collect();
    let roots: Vec<(String, Resource)> = protocol
        .types()
        .iter()
        .zip(&kept)
        .filter(|(_, k)| **k)
        .map(|(t, _)| (t.name.clone(), t.schema.clone()))
        .collect();
    let (graph, found) = flowapi::graph::build(docs, &index, &roots);
    diags.extend(found);
    // The lowering rewrites types in place and the names pass keeps every id, so each root's id
    // is its type's in the program.
    let mut ids = graph.roots().iter().map(|r| r.ty);
    let types = kept
        .iter()
        .map(|k| if *k { ids.next() } else { None })
        .collect();
    let lowered = flowapi::lower::lower(graph, target.capabilities());
    let (program, found) = flowapi::names::assign(lowered, docs, target.identifiers());
    diags.extend(found);
    if diags.has_errors() {
        return (None, diags);
    }
    (Some(Typed { program, types }), diags)
}
