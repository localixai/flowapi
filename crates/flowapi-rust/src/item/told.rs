//! A union told apart by kind and by tag ([`crate::union`]), printed: an enum whose variants are
//! named after the types they hold or the tags that name them, its `Serialize`, and its
//! `Deserialize` (`read.rs`). A member that only adds its tag to a named type holds that type;
//! one with no name of its own is a struct without the tag, which the variant says.

use super::{DERIVE, INDENT, variant};
use crate::doc::{self, Says};
use crate::emit::{Emitter, ITEM_LITS, MEMBER, STRUCT};
use crate::helpers::Helper;
use crate::ident::{Taken, cased, literal, pascal};
use crate::shape::Part;
use crate::union::{Dispatch, Objects, objects, wrapped};
use flowapi::graph::Lit;
use std::fmt::Write as _;

/// How a tagged variant is read and written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tag {
    /// The type it holds has the tag's field.
    Kept,
    /// It has none: the variant stands for it.
    Said,
}

/// A variant: its name, and its tag when it is told by one.
pub(super) struct Variant {
    pub(super) name: String,
    pub(super) tag: Tag,
}

pub(super) fn print<'p, 't>(
    e: &mut Emitter<'p, 't>,
    i: usize,
    parts: &[Part<'p, 't>],
    how: &Dispatch<'p, 't>,
    out: &mut String,
) {
    let mut idents = Taken::default();
    let mut body = String::new();
    let mut variants: Vec<Variant> = Vec::with_capacity(parts.len());
    for (n, part) in parts.iter().enumerate() {
        let (tag, base) = named(e, part, n, how);
        let name = idents.take(&base);
        describe(e, part, &mut body);
        if matches!(part, Part::Null) {
            let _ = writeln!(body, "{INDENT}{name},");
        } else {
            let holds = match (tag, &how.object) {
                (Tag::Said, Objects::Tagged(t)) => member(e, i, part, t.key, &name),
                (Tag::Said | Tag::Kept, _) => e.part(i, (i, ITEM_LITS), part.clone(), &name, true),
            };
            let _ = writeln!(body, "{INDENT}{name}({holds}),");
        }
        variants.push(Variant { name, tag });
    }
    let names = variants.iter().map(|v| v.name.as_str());
    out.push_str(cased(names.chain([e.name(i)])));
    let plain = variants.iter().all(|v| v.tag == Tag::Kept);
    if plain {
        out.push_str(&DERIVE.replace("Deserialize, ", ""));
        out.push_str("#[serde(untagged)]\n");
    } else {
        out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
    }
    let name = e.name(i).to_owned();
    let _ = writeln!(out, "pub enum {name} {{");
    out.push_str(&body);
    out.push_str("}\n");
    if !plain {
        write(e, &name, parts, how, &variants, out);
    }
    if e.target.reader {
        super::reader::told(e, &name, how, &variants, out);
    } else {
        super::read::print(e, &name, how, &variants, out);
    }
}

/// A variant's name, before one taken twice is numbered: the type's, or the tag's where the
/// type has none, or the JSON kind; and whether its type keeps the tag.
fn named(
    e: &Emitter<'_, '_>,
    part: &Part<'_, '_>,
    n: usize,
    how: &Dispatch<'_, '_>,
) -> (Tag, String) {
    let unnamed = match part {
        Part::Ref(r) => e.p.name_of(*r).is_none(),
        Part::Object(..) => true,
        Part::Null | Part::Bool | Part::Int | Part::Num => false,
        Part::Str | Part::Lits(_) | Part::Array(_) => false,
    };
    let Objects::Tagged(tagged) = &how.object else {
        return (Tag::Kept, variant(e, part));
    };
    if !unnamed {
        return (Tag::Kept, variant(e, part));
    }
    if tagged.open == Some(n) {
        return (Tag::Kept, String::from("Other"));
    }
    match lits(tagged.known.as_slice(), n) {
        [] => (Tag::Kept, variant(e, part)),
        [only] => {
            // A member of several structs, or of none here, keeps its tag.
            let stated = wrapped(e.p, part, tagged.key).is_some()
                || objects(e.p, part).is_some_and(|all| all.len() == 1);
            let tag = if stated { Tag::Said } else { Tag::Kept };
            (tag, pascal(&only.norm, "Empty", "V"))
        }
        [first, ..] => (Tag::Kept, pascal(&first.norm, "Empty", "V")),
    }
}

/// The tags of the member at `n`.
fn lits<'a, 't>(known: &[(usize, &'a [Lit<'t>])], n: usize) -> &'a [Lit<'t>] {
    known
        .iter()
        .find(|(at, _)| *at == n)
        .map_or(&[], |(_, lits)| lits)
}

/// What a variant's schema says, where the type it holds does not say it.
fn describe(e: &Emitter<'_, '_>, part: &Part<'_, '_>, body: &mut String) {
    let from = match part {
        Part::Ref(r) => *r,
        Part::Object(_, src) if src.name.is_some() => src.doc,
        Part::Null | Part::Bool | Part::Int | Part::Num | Part::Str => return,
        Part::Lits(_) | Part::Array(_) | Part::Object(..) => return,
    };
    let says = Says {
        text: e.p.name_of(from).is_none(),
        lossy: false,
        widened: false,
    };
    doc::write(body, INDENT, &doc::lines(e.p.get(from), says));
}

/// The type of a member without its tag: the named type it adds the tag to, or a struct of its
/// other fields.
fn member<'p, 't>(
    e: &mut Emitter<'p, 't>,
    i: usize,
    part: &Part<'p, 't>,
    key: &str,
    name: &str,
) -> String {
    let p = e.p;
    if let Some(inner) = wrapped(p, part, key) {
        return e.reference(i, inner, name, true);
    }
    let Some((mut shape, src)) = objects(p, part).and_then(|all| all.into_iter().next()) else {
        return e.never();
    };
    shape.fields.retain(|f| f.name != key);
    let key = (src.ty.index(), MEMBER + STRUCT * src.nth);
    e.object(i, key, name, shape, src, true)
}

/// `Serialize`: each member as it is, one without its tag with it.
fn write(
    e: &mut Emitter<'_, '_>,
    name: &str,
    parts: &[Part<'_, '_>],
    how: &Dispatch<'_, '_>,
    variants: &[Variant],
    out: &mut String,
) {
    let Objects::Tagged(tagged) = &how.object else {
        return;
    };
    let _ = writeln!(
        out,
        "\nimpl Serialize for {name} {{\n    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {{\n        match self {{"
    );
    for (n, v) in variants.iter().enumerate() {
        let arm = &v.name;
        if v.tag == Tag::Said {
            e.uses.helpers.insert(Helper::WithTag);
            let tag = lits(&tagged.known, n).first().map_or("", |l| &l.norm);
            let (key, tag) = (literal(tagged.key), literal(tag));
            let _ = writeln!(
                out,
                "            Self::{arm}(member) => WithTag {{ tag: Tag({key}, {tag}), member }}.serialize(serializer),"
            );
        } else if matches!(parts.get(n), Some(Part::Null)) {
            let _ = writeln!(
                out,
                "            Self::{arm} => serializer.serialize_unit(),"
            );
        } else {
            let _ = writeln!(
                out,
                "            Self::{arm}(member) => member.serialize(serializer),"
            );
        }
    }
    out.push_str("        }\n    }\n}\n");
}
