//! What a `not` says of one property: `not: {"anyOf": [{"properties": {"kind": {"const": "a"}},
//! "required": ["kind"]}, …]}` is every value but the objects whose `kind` is one of those. No
//! type states it, so the keyword stays lossy; the fact is kept beside the type ([`Reserved`]),
//! where a target that tells a union's members by that property reads it: the member that takes
//! any other `kind` is told from those that name theirs.
//!
//! Only this form is read, each schema under the `not` whole: one with any other keyword rules
//! out less, and says nothing here.

use super::build::Builder;
use super::dependent::names;
use super::{Kinds, Lit};
use crate::id::NodeId;
use crate::json::{Tree, Value};
use crate::schema::{Keyword, Resource};
use std::borrow::Cow;

/// The strings a property of a type's objects never holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reserved<'t> {
    /// The property's name.
    pub property: Cow<'t, str>,
    /// The strings.
    pub values: Vec<Lit<'t>>,
}

impl<'t> Builder<'_, 't> {
    /// What the `not` schema at `value` reserves, when it is of the form above.
    pub(super) fn reserved(&mut self, at: &Resource, value: NodeId) -> Option<Reserved<'t>> {
        let docs = self.docs;
        let tree = &docs.get(at.doc)?.tree;
        let mut all: Option<Reserved<'t>> = None;
        for schema in alternatives(tree, at, value)? {
            let one = self.tagged(tree, at, schema)?;
            match &mut all {
                None => all = Some(one),
                Some(kept) if kept.property == one.property => kept.values.extend(one.values),
                Some(_) => return None,
            }
        }
        all
    }

    /// An object schema that says one thing: a property it requires holds one of some strings.
    fn tagged(&mut self, tree: &Tree<'t>, at: &Resource, node: NodeId) -> Option<Reserved<'t>> {
        let (mut properties, mut required) = (None, None);
        for m in tree.members(node) {
            let keyword = Keyword::of(&tree.string(m.key)?, at.dialect);
            if keyword == Keyword::Properties {
                properties = Some(m.value);
            } else if keyword == Keyword::Required {
                required = Some(m.value);
            } else if !annotation(keyword)
                && !(keyword == Keyword::Type && tree.as_str(m.value)? == "object")
            {
                return None;
            }
        }
        let [property] = tree.members(properties?) else {
            return None;
        };
        let name = tree.string(property.key)?;
        let asked = names(tree, required?)?;
        if asked.len() != 1 || asked.iter().any(|(_, n)| *n != name) {
            return None;
        }
        let local = self.local(at, property.value)?;
        if !local.exact || local.values.kinds() != Kinds::STRING {
            return None;
        }
        Some(Reserved {
            property: name,
            values: local.values.string?.lits?,
        })
    }
}

/// The schemas any of which the `not` rules out: those of its `anyOf`, or itself.
fn alternatives(tree: &Tree<'_>, at: &Resource, value: NodeId) -> Option<Vec<NodeId>> {
    if !matches!(tree.value(value), Value::Object(_)) {
        return None;
    }
    let mut any_of = None;
    let mut other = false;
    for m in tree.members(value) {
        let keyword = Keyword::of(&tree.string(m.key)?, at.dialect);
        if keyword == Keyword::AnyOf {
            any_of = Some(tree.items(m.value).to_vec());
        } else {
            other |= !annotation(keyword);
        }
    }
    match (any_of, other) {
        (Some(list), false) => Some(list),
        (Some(_), true) => None,
        (None, _) => Some(vec![value]),
    }
}

/// A keyword that rules nothing out.
fn annotation(k: Keyword) -> bool {
    matches!(
        k,
        Keyword::Title
            | Keyword::Description
            | Keyword::Comment
            | Keyword::Deprecated
            | Keyword::Examples
            | Keyword::Extension
            | Keyword::Unknown
    )
}
