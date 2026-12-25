//! What reads a union whose members nothing in their types tells apart: each is tried in turn, the
//! one a `discriminator` names first. The name is a hint and no rule of the schema, so a value its
//! member does not take is still read as another, and none is refused for it (G3).

use crate::ident::literal;
use crate::shape::Part;
use flowapi::Program;
use flowapi::graph::{Discriminator, Kind};
use flowapi::id::TypeId;
use std::fmt::Write as _;

/// The property that names a variant, and the variants its strings name, by their places.
pub(super) struct Named<'p> {
    key: &'p str,
    /// Each variant named, with its strings.
    tags: Vec<(usize, Vec<&'p str>)>,
    /// The variant any other string, or none, stands for.
    default: Option<usize>,
}

/// What the `discriminator` of the union `id` names among `parts`; `None` when it names none.
pub(super) fn named<'p>(
    p: &'p Program<'_>,
    id: TypeId,
    parts: &[Part<'_, '_>],
) -> Option<Named<'p>> {
    let said = said(p, id)?;
    let place = |member: TypeId| {
        let member = p.resolve(member);
        parts.iter().position(|part| match part {
            Part::Ref(r) => *r == member,
            // A member with the properties beside the union: described as the member is.
            Part::Object(_, src) => src.doc == member,
            Part::Null | Part::Bool | Part::Int | Part::Num => false,
            Part::Str | Part::Lits(_) | Part::Array(_) => false,
        })
    };
    let mut tags: Vec<(usize, Vec<&'p str>)> = Vec::new();
    for (tag, member) in &said.tags {
        let Some(at) = place(*member) else { continue };
        match tags.iter_mut().find(|(n, _)| *n == at) {
            Some((_, all)) => all.push(tag),
            None => tags.push((at, vec![tag])),
        }
    }
    let default = said.default.and_then(place);
    // The default's own strings are among the others, unless that leaves no string to tell.
    if tags.iter().any(|(n, _)| Some(*n) != default) {
        tags.retain(|(n, _)| Some(*n) != default);
    }
    (!tags.is_empty() || default.is_some()).then_some(Named {
        key: &said.property,
        tags,
        default,
    })
}

/// The `discriminator` of a union, of the one it is another name for, or of the one it has
/// properties beside.
fn said<'p, 't>(p: &'p Program<'t>, id: TypeId) -> Option<&'p Discriminator<'t>> {
    let own = |id: TypeId| p.get(id).discriminator.as_deref();
    own(id).or_else(|| {
        let id = match &p.get(id).kind {
            Kind::Alias(t) => p.resolve(*t),
            Kind::Any | Kind::Never | Kind::Value(_) => id,
            Kind::Union(_) | Kind::Intersection(_) => id,
        };
        own(id).or_else(|| match &p.get(id).kind {
            Kind::Intersection(ms) => ms.iter().find_map(|&m| own(p.resolve(m))),
            Kind::Any | Kind::Never | Kind::Value(_) | Kind::Union(_) | Kind::Alias(_) => None,
        })
    })
}

/// The `Deserialize` of an enum, `variants` its own with whether each is `null` and holds nothing.
pub(super) fn print(name: &str, variants: &[(String, bool)], said: &Named<'_>, out: &mut String) {
    let body = body(name, variants, Some(said), "Deserialize::deserialize");
    let _ = write!(
        out,
        "\nimpl<'de> Deserialize<'de> for {name} {{\n    fn deserialize<__D: serde::Deserializer<'de>>(deserializer: __D) -> Result<Self, __D::Error> {{\n        let value = serde_json::Value::deserialize(deserializer)?;\n{body}    }}\n}}\n"
    );
}

/// What reads `value`, kept whole, as the first variant that takes it, by the function `read`.
pub(super) fn body(
    name: &str,
    variants: &[(String, bool)],
    said: Option<&Named<'_>>,
    read: &str,
) -> String {
    let mut body = String::new();
    let mut error = format!("\"it is of no member of {name}\"");
    if let Some(said) = said {
        first(name, variants, said, read, &mut body);
        error = String::from("error");
    }
    for (variant, null) in variants {
        let _ = if *null {
            writeln!(
                body,
                "        if value.is_null() {{\n            return Ok(Self::{variant});\n        }}"
            )
        } else {
            writeln!(
                body,
                "        if let Ok(v) = {read}(&value) {{\n            return Ok(Self::{variant}(v));\n        }}"
            )
        };
    }
    let _ = writeln!(body, "        Err(serde::de::Error::custom({error}))");
    body
}

/// The variant named, tried; its error kept, for when no other takes the value either.
fn first(name: &str, variants: &[(String, bool)], said: &Named<'_>, read: &str, body: &mut String) {
    let to = |n: usize| {
        let variant = variants.get(n).map_or("", |(v, _)| v);
        format!("{read}(&value).map(Self::{variant})")
    };
    let key = literal(said.key);
    let _ = writeln!(
        body,
        "        let named: Result<Self, serde_json::Error> = match value.get({key}).and_then(serde_json::Value::as_str) {{"
    );
    for (n, tags) in &said.tags {
        let tags: Vec<String> = tags.iter().map(|t| literal(t)).collect();
        let _ = writeln!(
            body,
            "            Some({}) => {},",
            tags.join(" | "),
            to(*n)
        );
    }
    let rest = said.default.map_or_else(
        || format!("Err(serde::de::Error::custom(\"it is of no member of {name}\"))"),
        to,
    );
    let _ = writeln!(
        body,
        "            _ => {rest},\n        }};\n        let error = match named {{\n            Ok(v) => return Ok(v),\n            Err(error) => error,\n        }};"
    );
}
