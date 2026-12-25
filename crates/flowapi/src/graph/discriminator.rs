//! What a union's `discriminator` says: the property whose string names the member a value is of
//! (OpenAPI 3.x, "Discriminator Object"), by `mapping` first, else by the schema's own name. It is
//! a hint: it changes nothing a schema accepts, so it narrows no type and is kept beside the union
//! ([`Discriminator`]), where a target that has to pick a member reads it.

use super::build::Builder;
use crate::id::{DocId, NodeId, TypeId};
use crate::schema::{Keyword, Resource, Target};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// The property that names a union's member, and which each string names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discriminator<'t> {
    /// The property's name.
    pub property: Cow<'t, str>,
    /// Each string that names a member of the union, once, with it.
    pub tags: Vec<(Cow<'t, str>, TypeId)>,
    /// The member any other string, or none, stands for (3.2's `defaultMapping`).
    pub default: Option<TypeId>,
}

/// A member that is a reference: its type, the name its component has, and the schema.
struct Named<'t> {
    ty: TypeId,
    name: Option<Cow<'t, str>>,
    schema: Option<(DocId, NodeId)>,
}

/// Where a reference's component has its name.
const SCHEMAS: &str = "#/components/schemas/";

impl<'t> Builder<'_, 't> {
    /// The `discriminator` beside a union of the schemas at `nodes`, whose types are `members`. A
    /// member that is no reference has no name, and a string that names no member is left out, as
    /// the specification has it.
    pub(super) fn discriminator(
        &self,
        at: &Resource,
        nodes: &[NodeId],
        members: &[TypeId],
    ) -> Option<Discriminator<'t>> {
        let tree = &self.docs.get(at.doc)?.tree;
        let key = "discriminator";
        let said = tree.get(at.node, key)?;
        if Keyword::of(key, at.dialect) != Keyword::Discriminator {
            return None;
        }
        let property = tree.as_str(tree.get(said, "propertyName")?)?;
        let named: Vec<Named<'t>> = nodes
            .iter()
            .zip(members)
            .filter_map(|(&node, &ty)| {
                let reference = tree.as_str(tree.get(node, "$ref")?)?;
                Some(Named {
                    ty,
                    schema: self.target(at, &reference),
                    name: component(&reference).map(Cow::Owned),
                })
            })
            .collect();
        // A name or a reference; what may be either is a name.
        let find = |said: NodeId| {
            let said = tree.as_str(said)?;
            let by_name = named.iter().find(|m| m.name.as_ref() == Some(&said));
            let member = by_name.or_else(|| {
                let schema = self.target(at, &said)?;
                named.iter().find(|m| m.schema == Some(schema))
            })?;
            Some(member.ty)
        };
        let mapping = tree
            .get(said, "mapping")
            .map_or(&[][..], |m| tree.members(m));
        let mut tags: Vec<(Cow<'t, str>, TypeId)> = Vec::with_capacity(mapping.len());
        for m in mapping {
            if let Some((tag, ty)) = tree.string(m.key).zip(find(m.value)) {
                tags.push((tag, ty));
            }
        }
        for m in &named {
            if let Some(name) = &m.name {
                tags.push((name.clone(), m.ty));
            }
        }
        let mut seen = BTreeSet::new();
        tags.retain(|(tag, _)| seen.insert(tag.clone()));
        let default = tree.get(said, "defaultMapping").and_then(find);
        (!tags.is_empty() || default.is_some()).then_some(Discriminator {
            property,
            tags,
            default,
        })
    }

    /// The schema a reference names.
    fn target(&self, at: &Resource, reference: &str) -> Option<(DocId, NodeId)> {
        match (self.index).resolve(self.docs, &at.base, reference, at.dialect) {
            Target::Found(r) => Some((r.doc, r.node)),
            Target::Missing(_) => None,
        }
    }
}

/// The name of the component a reference names.
fn component(reference: &str) -> Option<String> {
    let (_, name) = reference.split_once(SCHEMAS)?;
    let name = crate::uri::decoded(name);
    (!name.contains('/')).then(|| name.replace("~1", "/").replace("~0", "~"))
}
