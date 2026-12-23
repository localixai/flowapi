//! How a union's enum tells its members apart, when it can without trying each: by the value's
//! JSON kind, and objects by the string at one property every member requires (a tag). One
//! member may take any other string there, when its schema's `not` rules the others' out
//! ([`flowapi::graph::Reserved`]): the variants a later version adds read as it. Read so, a value
//! goes to the one member that can take it, once, as it comes: nothing is buffered, and what is
//! wrong is said of that member. A union told apart no such way stays untagged, each member tried
//! in turn (`shape::order`).

use crate::objects::spread;
use crate::shape::{Part, Shape, Slot, Src, reserved};
use flowapi::Program;
use flowapi::graph::{Kind, Kinds, Lit};
use flowapi::id::TypeId;

/// The variant each kind of value is read as, by its place among the union's parts.
pub(crate) struct Dispatch<'p, 't> {
    pub(crate) null: Option<usize>,
    pub(crate) boolean: Option<usize>,
    pub(crate) number: Option<usize>,
    pub(crate) string: Option<usize>,
    pub(crate) array: Option<usize>,
    pub(crate) object: Objects<'p, 't>,
    /// The variants that are `null` itself.
    alone: Vec<usize>,
}

/// How the objects are told apart.
pub(crate) enum Objects<'p, 't> {
    /// No member takes one.
    None,
    /// One member takes every one.
    One(usize),
    /// By a property's string.
    Tagged(Tagged<'p, 't>),
}

/// The property that tells a union's objects apart.
pub(crate) struct Tagged<'p, 't> {
    pub(crate) key: &'p str,
    /// Each member that names its strings, with them.
    pub(crate) known: Vec<(usize, &'p [Lit<'t>])>,
    /// The member that takes every other string.
    pub(crate) open: Option<usize>,
}

impl Dispatch<'_, '_> {
    /// Whether the variant at `n` is read from `null` and nothing else.
    pub(crate) fn null_alone(&self, n: usize) -> bool {
        self.null == Some(n) && self.alone.contains(&n)
    }
}

/// How `parts` are told apart; `None` when trying each is the only way.
pub(crate) fn dispatch<'p, 't>(
    p: &'p Program<'t>,
    parts: &[Part<'p, 't>],
) -> Option<Dispatch<'p, 't>> {
    let kinds: Vec<Kinds> = parts.iter().map(|x| kinds(p, x)).collect();
    let one = |kind: Kinds| {
        let mut takes = (0..parts.len()).filter(|&i| kinds.get(i).is_some_and(|k| k.has(kind)));
        let first = takes.next();
        takes.next().is_none().then_some(first)
    };
    let objects: Vec<usize> = (0..parts.len())
        .filter(|&i| kinds.get(i).is_some_and(|k| k.has(Kinds::OBJECT)))
        .collect();
    Some(Dispatch {
        null: one(Kinds::NULL)?,
        boolean: one(Kinds::BOOLEAN)?,
        number: one(Kinds::NUMBER)?,
        string: one(Kinds::STRING)?,
        array: one(Kinds::ARRAY)?,
        object: match objects.as_slice() {
            [] => Objects::None,
            [only] => Objects::One(*only),
            several => Objects::Tagged(tagged(p, parts, several)?),
        },
        alone: (0..parts.len())
            .filter(|&i| matches!(parts.get(i), Some(Part::Null)))
            .collect(),
    })
}

/// The kinds a part's Rust type reads.
fn kinds(p: &Program<'_>, part: &Part<'_, '_>) -> Kinds {
    match part {
        Part::Null => Kinds::NULL,
        Part::Bool => Kinds::BOOLEAN,
        Part::Int | Part::Num => Kinds::NUMBER,
        Part::Str | Part::Lits(_) => Kinds::STRING,
        Part::Array(_) => Kinds::ARRAY,
        Part::Object(..) => Kinds::OBJECT,
        Part::Ref(r) => of_type(p, *r),
    }
}

/// The kinds a type's Rust reading takes: those of its members, all of them where that is
/// not told (sound: such a part is told apart from no other).
fn of_type(p: &Program<'_>, id: TypeId) -> Kinds {
    let mut out = Kinds::NONE;
    let mut seen: Vec<TypeId> = Vec::new();
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let id = p.resolve(id);
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        match &p.get(id).kind {
            Kind::Any => return Kinds::ALL,
            Kind::Never => {}
            Kind::Value(b) => out = out.union(b.kinds()),
            Kind::Alias(t) => stack.push(*t),
            Kind::Union(ms) => stack.extend(ms.iter().copied()),
            Kind::Intersection(ms) => {
                if spread(p, id, ms).is_none() {
                    return Kinds::ALL;
                }
                out = out.union(Kinds::OBJECT);
            }
        }
    }
    out
}

/// An object member's structs, each with where it is from: one, or those it is spread into.
pub(crate) fn objects<'p>(
    p: &'p Program<'_>,
    part: &Part<'p, '_>,
) -> Option<Vec<(Shape<'p>, Src)>> {
    match part {
        Part::Object(shape, src) => Some(vec![(shape.clone(), src.clone())]),
        Part::Ref(r) => match &p.get(*r).kind {
            Kind::Value(b) if b.kinds() == Kinds::OBJECT => {
                let mut shape = Shape::of(p, b.object.as_ref()?);
                shape.reserved = reserved(p, *r);
                Some(vec![(shape, Src::of(*r))])
            }
            Kind::Intersection(ms) => spread(p, *r, ms),
            Kind::Union(_) | Kind::Alias(_) => spread(p, *r, &[*r]),
            Kind::Any | Kind::Never | Kind::Value(_) => None,
        },
        Part::Null | Part::Bool | Part::Int | Part::Num => None,
        Part::Str | Part::Lits(_) | Part::Array(_) => None,
    }
}

/// The strings a property that tells members apart holds.
#[derive(Clone, Copy, PartialEq)]
enum Strings<'p, 't> {
    Any,
    These(&'p [Lit<'t>]),
}

/// The strings a field holds, when it holds nothing else.
fn strings<'p, 't>(p: &'p Program<'t>, slot: Slot) -> Option<Strings<'p, 't>> {
    let Slot::Ref(id) = slot else { return None };
    match &p.get(id).kind {
        Kind::Value(b) if b.kinds() == Kinds::STRING => Some(
            b.string
                .as_ref()?
                .lits
                .as_deref()
                .map_or(Strings::Any, Strings::These),
        ),
        Kind::Any
        | Kind::Never
        | Kind::Value(_)
        | Kind::Union(_)
        | Kind::Intersection(_)
        | Kind::Alias(_) => None,
    }
}

/// A member that takes objects: its place among the parts, and its structs.
type Member<'p> = (usize, Vec<(Shape<'p>, Src)>);

/// The first property that tells the objects among `parts` apart.
fn tagged<'p, 't>(
    p: &'p Program<'t>,
    parts: &[Part<'p, 't>],
    takes: &[usize],
) -> Option<Tagged<'p, 't>> {
    let members: Vec<Member<'p>> = takes
        .iter()
        .map(|&i| Some((i, objects(p, parts.get(i)?)?)))
        .collect::<Option<_>>()?;
    let (first, _) = members.first()?.1.first()?;
    first
        .fields
        .iter()
        .filter(|f| f.required)
        .find_map(|f| by(p, &members, f.name))
}

/// The members told apart by `key`, if they are.
fn by<'p, 't>(p: &'p Program<'t>, members: &[Member<'p>], key: &'p str) -> Option<Tagged<'p, 't>> {
    let mut known: Vec<(usize, &'p [Lit<'t>])> = Vec::with_capacity(members.len());
    let mut open = None;
    for (i, shapes) in members {
        // A member spread into several structs is told by the strings they all hold there.
        let mut of_all = None;
        for (shape, _) in shapes {
            let field = shape.fields.iter().find(|f| f.name == key && f.required)?;
            let lits = strings(p, field.ty)?;
            if of_all.replace(lits).is_some_and(|before| before != lits) {
                return None;
            }
        }
        match of_all? {
            Strings::These(lits) => known.push((*i, lits)),
            Strings::Any if open.is_none() => open = Some((*i, shapes)),
            Strings::Any => return None,
        }
    }
    let mut all: Vec<&str> = known
        .iter()
        .flat_map(|(_, lits)| lits.iter().map(|l| l.norm.as_ref()))
        .collect();
    if let Some((_, shapes)) = open {
        let free = |shape: &Shape<'_>| {
            let (_, values) = shape.reserved.as_ref().filter(|(at, _)| *at == key)?;
            all.iter().all(|t| values.contains(t)).then_some(())
        };
        if shapes.iter().any(|(s, _)| free(s).is_none()) {
            return None;
        }
    }
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    (count > 0 && all.len() == count).then_some(Tagged {
        key,
        known,
        open: open.map(|(i, _)| i),
    })
}

/// The named type a tagged member adds its tag to, when that is all it does: an intersection of
/// an object with the tag alone and one other type, of objects that say nothing of the tag.
pub(crate) fn wrapped(p: &Program<'_>, part: &Part<'_, '_>, key: &str) -> Option<TypeId> {
    let Part::Ref(r) = part else { return None };
    let Kind::Intersection(ms) = &p.get(*r).kind else {
        return None;
    };
    let [a, b] = ms.as_slice() else { return None };
    let tag_alone = |id: TypeId| {
        let shapes = objects(p, &Part::Ref(p.resolve(id))).unwrap_or_default();
        matches!(shapes.as_slice(), [(s, _)] if s.extra == Slot::Any
            && matches!(s.fields.as_slice(), [f] if f.name == key))
    };
    let inner = match (tag_alone(*a), tag_alone(*b)) {
        (true, false) => *b,
        (false, true) => *a,
        (true, true) | (false, false) => return None,
    };
    let inner = p.resolve(inner);
    (p.name_of(inner).is_some() && silent(p, inner, key)).then_some(inner)
}

/// Whether a type is of objects alone, each open to a property `key` and saying nothing of it.
fn silent(p: &Program<'_>, id: TypeId, key: &str) -> bool {
    let mut seen: Vec<TypeId> = Vec::new();
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let id = p.resolve(id);
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        match &p.get(id).kind {
            Kind::Value(b) if b.kinds() == Kinds::OBJECT => {
                let Some(o) = &b.object else { return false };
                let s = Shape::of(p, o);
                if s.extra != Slot::Any || s.fields.iter().any(|f| f.name == key) {
                    return false;
                }
            }
            Kind::Union(ms) | Kind::Intersection(ms) => stack.extend(ms.iter().copied()),
            Kind::Alias(t) => stack.push(*t),
            Kind::Any | Kind::Never | Kind::Value(_) => return false,
        }
    }
    true
}
