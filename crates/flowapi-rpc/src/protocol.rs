//! A protocol as read: a base document and the extensions laid over it, in that order. Only a
//! reader builds one, so every [`TypeRef`] it holds names one of its types.

use crate::model::{
    Cancellation, ErrorCode, Hint, MetaKey, Method, Named, Side, Tolerance, TypeRef,
};
use flowapi::id::DocId;

/// A JSON-RPC protocol.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Protocol {
    pub(crate) layers: Vec<DocId>,
    pub(crate) sides: Vec<String>,
    pub(crate) types: Vec<Named>,
    pub(crate) methods: Vec<Method>,
    pub(crate) errors: Vec<ErrorCode>,
    pub(crate) meta: Vec<MetaKey>,
    pub(crate) tolerances: Vec<Tolerance>,
    pub(crate) hints: Vec<Hint>,
    pub(crate) cancellation: Option<Cancellation>,
}

impl Protocol {
    /// The documents it was read from: the base first, then each extension.
    #[must_use]
    pub fn layers(&self) -> &[DocId] {
        &self.layers
    }

    /// The named sides, as the base gives them; [`Side::Either`] is not among them.
    #[must_use]
    pub fn sides(&self) -> &[String] {
        &self.sides
    }

    /// The named types, each document's in its order.
    #[must_use]
    pub fn types(&self) -> &[Named] {
        &self.types
    }

    /// A named type.
    #[must_use]
    pub fn get(&self, ty: TypeRef) -> Option<&Named> {
        self.types.get(ty.index())
    }

    /// The type a document names in `$defs` under `name`, the earliest layer's.
    #[must_use]
    pub fn defined(&self, name: &str) -> Option<TypeRef> {
        let i = self
            .types
            .iter()
            .position(|t| t.defined && t.name == name)?;
        TypeRef::new(i)
    }

    /// The methods, each document's in the order it gives them.
    #[must_use]
    pub fn methods(&self) -> &[Method] {
        &self.methods
    }

    /// The methods one side handles: those of that side and those of either.
    pub fn handled_by<'p>(&'p self, side: &'p Side) -> impl Iterator<Item = &'p Method> + 'p {
        self.methods.iter().filter(move |m| m.side.overlaps(side))
    }

    /// The error codes.
    #[must_use]
    pub fn errors(&self) -> &[ErrorCode] {
        &self.errors
    }

    /// The `_meta` keys.
    #[must_use]
    pub fn meta(&self) -> &[MetaKey] {
        &self.meta
    }

    /// The tolerance rules, in document order.
    #[must_use]
    pub fn tolerances(&self) -> &[Tolerance] {
        &self.tolerances
    }

    /// How a request is cancelled, where the protocol's convention says.
    #[must_use]
    pub fn cancellation(&self) -> Option<&Cancellation> {
        self.cancellation.as_ref()
    }

    /// The state hints, in document order.
    #[must_use]
    pub fn hints(&self) -> &[Hint] {
        &self.hints
    }
}
