//! What a type is in Rust's terms, before it is printed: the JSON kinds and shapes it allows as
//! the variants of a choice ([`Part`]), and an object, or an intersection of objects merged, as
//! the fields of a struct ([`Shape`]). Every reading keeps the type's values or widens them to
//! `serde_json::Value`, never narrows them (G3).

use crate::objects::spread;
use flowapi::Program;
use flowapi::graph::{Array, Branches, Kind, Kinds, Lit, Object};
use flowapi::id::TypeId;

/// The type of a field, a map's value or an array's item: a type, or every value, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Ref(TypeId),
    Any,
    Never,
}

impl Slot {
    pub(crate) fn of(p: &Program<'_>, id: TypeId) -> Self {
        if p.is_any(id) {
            Self::Any
        } else if p.is_never(id) {
            Self::Never
        } else {
            Self::Ref(p.resolve(id))
        }
    }

    /// Both slots' values: a type the other allows every value of, or `Any` for two types no
    /// Rust type states the meet of (sound, and recorded by the caller).
    pub(crate) fn meet(self, p: &Program<'_>, other: Self, widened: &mut bool) -> Self {
        match (self, other) {
            (Self::Any, s) | (s, Self::Any) => s,
            (Self::Never, _) | (_, Self::Never) => Self::Never,
            (Self::Ref(a), Self::Ref(b)) if a == b || within(p, a, b) => self,
            (Self::Ref(a), Self::Ref(b)) if within(p, b, a) => other,
            (Self::Ref(_), Self::Ref(_)) => {
                *widened = true;
                Self::Any
            }
        }
    }
}

/// Whether every value of `a`, some strings or `null` alone, is a string or `null` that `b` takes
/// whatever it is.
fn within(p: &Program<'_>, a: TypeId, b: TypeId) -> bool {
    let (Kind::Value(a), Kind::Value(b)) = (&p.get(a).kind, &p.get(b).kind) else {
        return false;
    };
    let scalar = Kinds::STRING.union(Kinds::NULL);
    let any_string = b.string.as_ref().is_none_or(|s| s.lits.is_none());
    scalar.has(a.kinds()) && b.kinds().has(a.kinds()) && any_string
}

/// A field of a struct.
#[derive(Clone, Debug)]
pub(crate) struct Field<'p> {
    /// The key, decoded.
    pub(crate) name: &'p str,
    pub(crate) ty: Slot,
    pub(crate) required: bool,
    /// The type whose title and description document the field.
    pub(crate) doc: Option<TypeId>,
    /// The types of the property in each object it is in.
    pub(crate) from: Vec<TypeId>,
}

/// A struct: named fields, and the type of every other property's value.
#[derive(Clone, Debug)]
pub(crate) struct Shape<'p> {
    pub(crate) fields: Vec<Field<'p>>,
    pub(crate) extra: Slot,
    /// Members of an intersection disagreed on a field, which is `serde_json::Value` there.
    pub(crate) widened: bool,
    /// A property, and the strings it never holds ([`flowapi::graph::Reserved`]).
    pub(crate) reserved: Option<(&'p str, Vec<&'p str>)>,
}

/// Where a struct is from: a type, and which of the structs its values are spread into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Src {
    pub(crate) ty: TypeId,
    pub(crate) nth: u32,
    /// The type whose description is the struct's.
    pub(crate) doc: TypeId,
    /// What the struct is called among them.
    pub(crate) name: Option<String>,
}

impl Src {
    /// A type's one struct.
    pub(crate) const fn of(ty: TypeId) -> Self {
        Self {
            ty,
            nth: 0,
            doc: ty,
            name: None,
        }
    }
}

impl<'p> Shape<'p> {
    /// Whether it names no property and takes any.
    pub(crate) fn is_map(&self) -> bool {
        self.fields.is_empty() && self.extra != Slot::Never
    }

    pub(crate) fn of(p: &Program<'_>, o: &'p Object<'_>) -> Self {
        Self {
            reserved: None,
            fields: o
                .props
                .iter()
                .map(|q| Field {
                    name: q.name.as_ref(),
                    ty: Slot::of(p, q.ty),
                    required: q.required,
                    doc: Some(q.ty),
                    from: vec![q.ty],
                })
                .collect(),
            extra: Slot::of(p, o.extra),
            widened: false,
        }
    }
}

/// One variant of a choice.
#[derive(Clone, Debug)]
pub(crate) enum Part<'p, 't> {
    Null,
    Bool,
    Int,
    Num,
    Str,
    /// Only these strings.
    Lits(Vec<&'p Lit<'t>>),
    Array(&'p Array),
    /// An object, and where it is from.
    Object(Shape<'p>, Src),
    /// Another type, printed by reference.
    Ref(TypeId),
}

/// What a type is: every value, or a choice among parts (none: no value).
pub(crate) enum Choice<'p, 't> {
    Any,
    Parts(Vec<Part<'p, 't>>),
}

/// A type's own reading, its name aside.
pub(crate) fn expand<'p, 't>(p: &'p Program<'t>, id: TypeId) -> Choice<'p, 't> {
    let mut parts = Vec::new();
    match &p.get(id).kind {
        Kind::Any => return Choice::Any,
        Kind::Never => {}
        Kind::Alias(t) => match Slot::of(p, *t) {
            Slot::Any => return Choice::Any,
            Slot::Never => {}
            // A name for a type no other name is given: the type is read in its place, so a
            // named union is an enum of that name, not an alias of `<Name>Type`. `resolve`
            // stopped at a type that is no alias, so this goes one level down, no more (G1).
            Slot::Ref(r) if p.name_of(r).is_none() => return expand(p, r),
            Slot::Ref(r) => parts.push(Part::Ref(r)),
        },
        Kind::Value(b) => branches(p, b, id, &mut parts),
        Kind::Union(ms) => {
            for &m in ms {
                match Slot::of(p, m) {
                    Slot::Any => return Choice::Any,
                    Slot::Never => {}
                    Slot::Ref(r) => match &p.get(r).kind {
                        Kind::Value(b) if p.name_of(r).is_none() => branches(p, b, r, &mut parts),
                        Kind::Any
                        | Kind::Never
                        | Kind::Value(_)
                        | Kind::Union(_)
                        | Kind::Intersection(_)
                        | Kind::Alias(_) => parts.push(Part::Ref(r)),
                    },
                }
            }
        }
        Kind::Intersection(ms) => {
            if ms.iter().any(|&m| p.is_never(m)) {
                return Choice::Parts(parts);
            }
            match spread(p, id, ms) {
                Some(all) => parts.extend(all.into_iter().map(|(s, src)| Part::Object(s, src))),
                None => return Choice::Any,
            }
        }
    }
    Choice::Parts(normalize(parts))
}

fn branches<'p, 't>(
    p: &'p Program<'t>,
    b: &'p Branches<'t>,
    src: TypeId,
    out: &mut Vec<Part<'p, 't>>,
) {
    let kinds = b.kinds();
    if let Some(o) = &b.object {
        let mut shape = Shape::of(p, o);
        shape.reserved = reserved(p, src);
        out.push(Part::Object(shape, Src::of(src)));
    }
    if let Some(a) = &b.array {
        out.push(Part::Array(a));
    }
    if let Some(s) = b.string.as_ref().filter(|_| kinds.has(Kinds::STRING)) {
        out.push(match &s.lits {
            Some(lits) => Part::Lits(lits.iter().collect()),
            None => Part::Str,
        });
    }
    if let Some(n) = b.number.as_ref().filter(|_| kinds.has(Kinds::NUMBER)) {
        // Literal numbers are widened to their kind: Rust has no literal number type.
        out.push(if n.integer { Part::Int } else { Part::Num });
    }
    if kinds.has(Kinds::BOOLEAN) {
        out.push(Part::Bool);
    }
    if b.null {
        out.push(Part::Null);
    }
}

/// What a type's `not` says of a property.
pub(crate) fn reserved<'p>(p: &'p Program<'_>, id: TypeId) -> Option<(&'p str, Vec<&'p str>)> {
    let r = p.get(id).reserved.as_ref()?;
    let values = r.values.iter().map(|v| v.norm.as_ref()).collect();
    Some((r.property.as_ref(), values))
}

/// One part per primitive kind (`Str` takes in literals, `Num` takes in `Int`), each type
/// once.
fn normalize<'p, 't>(parts: Vec<Part<'p, 't>>) -> Vec<Part<'p, 't>> {
    let has = |f: fn(&Part<'_, '_>) -> bool| parts.iter().any(f);
    let any_str = has(|x| matches!(x, Part::Str));
    let any_num = has(|x| matches!(x, Part::Num));
    let mut out: Vec<Part<'p, 't>> = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            Part::Lits(_) if any_str => {}
            Part::Int if any_num => {}
            Part::Lits(lits) => {
                if let Some(Part::Lits(kept)) = out.iter_mut().find(|x| matches!(x, Part::Lits(_)))
                {
                    for l in lits {
                        if !kept.iter().any(|k| k.norm == l.norm) {
                            kept.push(l);
                        }
                    }
                } else {
                    out.push(Part::Lits(lits));
                }
            }
            Part::Null | Part::Bool | Part::Int | Part::Num | Part::Str => {
                if !out
                    .iter()
                    .any(|x| std::mem::discriminant(x) == std::mem::discriminant(&part))
                {
                    out.push(part);
                }
            }
            Part::Ref(r) => {
                if !out.iter().any(|x| matches!(x, Part::Ref(k) if *k == r)) {
                    out.push(Part::Ref(r));
                }
            }
            Part::Array(_) | Part::Object(..) => out.push(part),
        }
    }
    out
}

/// The parts ordered so that an untagged enum tries the narrowest variant first.
pub(crate) fn order(p: &Program<'_>, parts: &mut [Part<'_, '_>]) {
    parts.sort_by_key(|x| rank(p, x));
}

/// How wide a part is: primitives and literals first, then arrays (a struct reads an array by
/// position, so an array must meet its own variant first), then objects with more required
/// fields, then plain strings and numbers, which a named type of one of them narrows.
fn rank(p: &Program<'_>, part: &Part<'_, '_>) -> (u8, usize) {
    let fields = |s: &Shape<'_>| usize::MAX - s.fields.iter().filter(|f| f.required).count();
    match part {
        Part::Null | Part::Bool | Part::Int | Part::Lits(_) => (0, 0),
        Part::Array(_) => (1, 0),
        Part::Object(s, _) => (2, fields(s)),
        Part::Ref(r) => match &p.get(*r).kind {
            Kind::Value(b) => match &b.object {
                Some(o) => (2, fields(&Shape::of(p, o))),
                None => (1, 0),
            },
            Kind::Any => (9, 0),
            Kind::Never | Kind::Union(_) | Kind::Intersection(_) | Kind::Alias(_) => (3, 0),
        },
        Part::Num | Part::Str => (4, 0),
    }
}

/// Whether the Rust type of a slot reads `null`: what `deserialize_some` is for.
pub(crate) fn nullable(p: &Program<'_>, slot: Slot) -> bool {
    let Slot::Ref(start) = slot else {
        return matches!(slot, Slot::Any);
    };
    let mut seen: Vec<bool> = Vec::new();
    let mut stack = vec![start];
    while let Some(id) = stack.pop() {
        let id = p.resolve(id);
        if seen.len() <= id.index() {
            seen.resize(id.index() + 1, false);
        }
        if seen.get(id.index()).copied().unwrap_or(true) {
            continue;
        }
        if let Some(s) = seen.get_mut(id.index()) {
            *s = true;
        }
        match &p.get(id).kind {
            Kind::Any => return true,
            Kind::Never => {}
            Kind::Value(b) if b.null => return true,
            Kind::Value(_) => {}
            Kind::Alias(t) => stack.push(*t),
            Kind::Union(ms) => stack.extend(ms.iter().copied()),
            Kind::Intersection(ms) => {
                if !ms.iter().any(|&m| p.is_never(m)) && spread(p, id, ms).is_none() {
                    return true;
                }
            }
        }
    }
    false
}
