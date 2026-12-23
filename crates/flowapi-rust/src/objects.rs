//! An intersection of object types, or of objects with unions of them, as the structs its values
//! are read as: one for each way to take a member of every union, each struct the meet of the
//! objects taken ([`merge`]). `S & (A | B)` is `S & A` or `S & B`, the same values, and each is a
//! struct whose fields are all there, where a field that held "the rest" would be read twice.

use crate::ident::pascal;
use crate::shape::{Field, Shape, Slot, Src};
use flowapi::Program;
use flowapi::graph::{Kind, Kinds, Object};
use flowapi::id::TypeId;

/// The most structs an intersection is spread into; past it, any value (sound).
const MOST: usize = 32;
/// The deepest an intersection's unions are followed (G1).
const DEEPEST: usize = 32;
/// The longest title that names a struct: one longer is a sentence, not a name.
const TITLE: usize = 32;

/// One way to take a member of every union: the objects its values are all of, the types they
/// are from, and what names it.
#[derive(Clone, Default)]
struct Way<'p, 't> {
    objects: Vec<&'p Object<'t>>,
    types: Vec<TypeId>,
    /// The member taken last, whose description the struct's is.
    taken: Option<TypeId>,
    name: String,
}

/// The structs an intersection's values are read as, each with where it is from; `None` when a
/// member is no object, or there would be too many.
pub(crate) fn spread<'p>(
    p: &'p Program<'_>,
    id: TypeId,
    members: &[TypeId],
) -> Option<Vec<(Shape<'p>, Src)>> {
    let ways = meet(p, members, 0)?;
    let one = ways.len() == 1;
    let shapes = ways.into_iter().enumerate().map(|(n, way)| {
        let mut shape = merge(p, &way.objects);
        shape.reserved = way
            .types
            .iter()
            .chain([&id])
            .find_map(|&t| p.get(t).reserved.as_ref())
            .map(|r| {
                (
                    r.property.as_ref(),
                    r.values.iter().map(|v| v.norm.as_ref()).collect(),
                )
            });
        let src = Src {
            ty: id,
            nth: u32::try_from(n).unwrap_or(u32::MAX),
            doc: way.taken.filter(|_| !one).unwrap_or(id),
            name: (!one && !way.name.is_empty()).then_some(way.name),
        };
        (shape, src)
    });
    Some(shapes.collect())
}

/// Every way to take the members' objects together.
fn meet<'p, 't>(p: &'p Program<'t>, members: &[TypeId], deep: usize) -> Option<Vec<Way<'p, 't>>> {
    let mut all = vec![Way::default()];
    for &m in members {
        let next = ways(p, m, deep + 1)?;
        if all.len() * next.len() > MOST {
            return None;
        }
        all = all
            .iter()
            .flat_map(|a| next.iter().map(move |b| a.and(b)))
            .collect();
    }
    Some(all)
}

impl Way<'_, '_> {
    fn and(&self, other: &Self) -> Self {
        let mut both = self.clone();
        both.objects.extend(other.objects.iter().copied());
        both.types.extend(other.types.iter().copied());
        both.taken = other.taken.or(both.taken);
        both.name.push_str(&other.name);
        both
    }
}

/// The ways to take one type's values: one for an object, each member's for a union.
fn ways<'p, 't>(p: &'p Program<'t>, id: TypeId, deep: usize) -> Option<Vec<Way<'p, 't>>> {
    if deep > DEEPEST {
        return None;
    }
    let id = p.resolve(id);
    match &p.get(id).kind {
        Kind::Value(b) if b.kinds() == Kinds::OBJECT => Some(vec![Way {
            objects: vec![b.object.as_ref()?],
            types: vec![id],
            ..Way::default()
        }]),
        Kind::Union(ms) => {
            let mut all = Vec::new();
            for &m in ms {
                for mut way in ways(p, m, deep + 1)? {
                    way.taken.get_or_insert_with(|| p.resolve(m));
                    way.name.insert_str(0, &called(p, p.resolve(m)));
                    all.push(way);
                }
                if all.len() > MOST {
                    return None;
                }
            }
            Some(all)
        }
        Kind::Intersection(ms) => {
            let mut all = meet(p, ms, deep)?;
            all.iter_mut().for_each(|w| w.types.push(id));
            Some(all)
        }
        Kind::Never => Some(Vec::new()),
        // A name for a type with no other.
        Kind::Alias(t) => ways(p, *t, deep + 1),
        Kind::Any | Kind::Value(_) => None,
    }
}

/// What a union's member is called: its name, the string that tells it, or a short title.
pub(crate) fn called(p: &Program<'_>, id: TypeId) -> String {
    if let Some(name) = p.name_of(id) {
        return name.to_owned();
    }
    let own: Vec<TypeId> = match &p.get(id).kind {
        Kind::Intersection(ms) => ms.iter().map(|&m| p.resolve(m)).collect(),
        Kind::Any | Kind::Never | Kind::Value(_) | Kind::Union(_) | Kind::Alias(_) => vec![id],
    };
    let unnamed = own.iter().filter(|&&t| p.name_of(t).is_none());
    let told = unnamed
        .filter_map(|&t| p.get(t).kind.object())
        .flat_map(|o| o.props.iter().filter(|q| q.required))
        .find_map(|q| only_string(p, q.ty));
    let title = p.get(id).title.as_deref().filter(|t| t.len() <= TITLE);
    pascal(told.or(title).unwrap_or_default(), "", "V")
}

/// The one string a type holds.
fn only_string<'p>(p: &'p Program<'_>, id: TypeId) -> Option<&'p str> {
    let Kind::Value(b) = &p.get(p.resolve(id)).kind else {
        return None;
    };
    match b.string.as_ref()?.lits.as_deref()? {
        [only] if b.kinds() == Kinds::STRING => Some(&only.norm),
        _ => None,
    }
}

/// Object types merged into one struct: a field for every property any of them names, its type
/// the meet of what each says of it (its own property, or its other properties' type).
fn merge<'p>(p: &Program<'_>, objects: &[&'p Object<'_>]) -> Shape<'p> {
    let mut widened = false;
    let mut fields: Vec<Field<'p>> = Vec::new();
    for o in objects {
        for q in &o.props {
            if fields.iter().any(|f| f.name == q.name.as_ref()) {
                continue;
            }
            let mut ty = Slot::Any;
            let mut required = false;
            let mut from = Vec::new();
            for other in objects {
                let own = other.props.iter().find(|x| x.name == q.name);
                required |= own.is_some_and(|x| x.required);
                from.extend(own.map(|x| x.ty));
                let said = Slot::of(p, own.map_or(other.extra, |x| x.ty));
                ty = ty.meet(p, said, &mut widened);
            }
            fields.push(Field {
                name: q.name.as_ref(),
                ty,
                required,
                doc: Some(q.ty),
                from,
            });
        }
    }
    let mut extra = Slot::Any;
    for o in objects {
        extra = extra.meet(p, Slot::of(p, o.extra), &mut widened);
    }
    Shape {
        fields,
        extra,
        widened,
        reserved: None,
    }
}
