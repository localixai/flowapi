//! A protocol as read: a base document and the extensions laid over it, in that order. Only a
//! reader builds one, so every [`TypeRef`] it holds names one of its types.

use crate::model::{
    Cancellation, ErrorCode, Hint, Message, MetaKey, Method, Named, Params, Side, Tolerance,
    TypeRef,
};
use flowapi::id::DocId;
use std::collections::BTreeSet;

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

    /// The part of it with these methods alone, for a program that speaks no others. Its types stay
    /// as they are ([`Typed::only`](crate::Typed::only) leaves out those it does not use), and so
    /// does how a request is cancelled.
    ///
    /// # Errors
    ///
    /// The names that are no method of it.
    pub fn only(&self, methods: &[&str]) -> Result<Self, Vec<String>> {
        let known = |name: &str| self.methods.iter().any(|m| m.name == name);
        let unknown = methods.iter().filter(|name| !known(name));
        let unknown: Vec<String> = unknown.map(|name| (*name).to_owned()).collect();
        if !unknown.is_empty() {
            return Err(unknown);
        }
        let cancel = self.cancellation.as_ref().map(|c| c.method.as_str());
        let mut part = self.clone();
        part.methods
            .retain(|m| methods.contains(&m.name.as_str()) || cancel == Some(&m.name));
        let mut sent = BTreeSet::new();
        for m in &part.methods {
            m.types(&mut sent);
        }
        for place in part.meta.iter_mut().flat_map(|k| &mut k.places) {
            place.carriers.retain(|c| sent.contains(c));
        }
        Ok(part)
    }

    /// Every type the model points at: what its methods send and answer, its error codes' `data`,
    /// its `_meta` values and their carriers. Each is printed, internal or not.
    #[must_use]
    pub fn used(&self) -> BTreeSet<TypeRef> {
        let mut out = BTreeSet::new();
        for m in self.methods() {
            m.types(&mut out);
        }
        out.extend(self.errors().iter().filter_map(|e| e.data));
        for place in self.meta().iter().flat_map(|k| &k.places) {
            out.insert(place.value);
            out.extend(place.carriers.iter().copied());
        }
        out
    }
}

impl Method {
    /// The types of what is sent under it, both ways.
    fn types(&self, out: &mut BTreeSet<TypeRef>) {
        let params = match &self.message {
            Message::Request(r) => {
                out.insert(r.result);
                out.extend(r.partial);
                &r.params
            }
            Message::Notification(params) => params,
        };
        if let Params::Schema { ty, .. } = params {
            out.insert(*ty);
        }
    }
}
