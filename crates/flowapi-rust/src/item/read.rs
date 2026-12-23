//! The `Deserialize` of a union told apart by kind and by tag, which hands a value to its one
//! variant ([`super::told`] prints the enum). What it names itself (`__D`, `__Reader`) opens with two
//! underscores, as serde's own derive does: a schema may name a type `D`.

use super::told::{Tag, Variant};
use crate::emit::Emitter;
use crate::helpers::Helper;
use crate::ident::literal;
use crate::union::{Dispatch, Objects};
use std::fmt::Write as _;

/// `Deserialize`: a visitor with a method for each kind a member takes.
pub(super) fn print(
    e: &mut Emitter<'_, '_>,
    name: &str,
    how: &Dispatch<'_, '_>,
    variants: &[Variant],
    out: &mut String,
) {
    let arm = |n: Option<usize>| n.and_then(|n| variants.get(n)).map(|v| v.name.as_str());
    // A member that takes `null` beside another kind may be an `Option`.
    let optional = how.null.filter(|&n| !how.null_alone(n));
    let mut wraps = false;
    let mut given = |n: Option<usize>, from: &str| {
        let wrap = n.is_some() && n == optional;
        wraps |= wrap;
        if wrap {
            format!("Here({from})")
        } else {
            from.to_owned()
        }
    };
    let mut methods = String::new();
    let mut scalar = |method: &str, ty: &str, n: Option<usize>| {
        if let Some(to) = arm(n) {
            let from = given(n, "serde::de::IntoDeserializer::into_deserializer(v)");
            let _ = writeln!(
                methods,
                "            fn {method}<__E: serde::de::Error>(self, v: {ty}) -> Result<{name}, __E> {{\n                Deserialize::deserialize({from}).map({name}::{to})\n            }}"
            );
        }
    };
    scalar("visit_bool", "bool", how.boolean);
    for (method, ty) in [
        ("visit_i64", "i64"),
        ("visit_u64", "u64"),
        ("visit_f64", "f64"),
    ] {
        scalar(method, ty, how.number);
    }
    scalar("visit_str", "&str", how.string);
    if let Some(n) = how.null {
        let to = arm(Some(n)).unwrap_or_default();
        let value = if how.null_alone(n) {
            format!("Ok({name}::{to})")
        } else {
            format!(
                "Deserialize::deserialize(serde::de::value::UnitDeserializer::new()).map({name}::{to})"
            )
        };
        for method in ["visit_unit", "visit_none"] {
            let _ = writeln!(
                methods,
                "            fn {method}<__E: serde::de::Error>(self) -> Result<{name}, __E> {{\n                {value}\n            }}"
            );
        }
    }
    if let Some(to) = arm(how.array) {
        let from = given(
            how.array,
            "serde::de::value::SeqAccessDeserializer::new(seq)",
        );
        let _ = writeln!(
            methods,
            "            fn visit_seq<__A: serde::de::SeqAccess<'de>>(self, seq: __A) -> Result<{name}, __A::Error> {{\n                Deserialize::deserialize({from}).map({name}::{to})\n            }}"
        );
    }
    let objects = match &how.object {
        Objects::None => None,
        Objects::One(n) => arm(Some(*n)).map(|to| {
            let from = given(
                Some(*n),
                "serde::de::value::MapAccessDeserializer::new(map)",
            );
            format!("Deserialize::deserialize({from}).map({name}::{to})")
        }),
        Objects::Tagged(tagged) => {
            e.uses.helpers.insert(Helper::Tagged);
            let known = tagged.known.iter().map(|(n, _)| *n);
            if (known.chain(tagged.open))
                .any(|n| variants.get(n).is_some_and(|v| v.tag == Tag::Kept))
            {
                e.uses.helpers.insert(Helper::WithField);
            }
            let (tags, arms) = by_tag(name, tagged, variants);
            let key = literal(tagged.key);
            Some(format!(
                "const TAGS: &[&str] = &[{tags}];\n                let (tag, map) = Tagged::read({key}, TAGS, map)?;\n                match tag {{\n{arms}                }}"
            ))
        }
    };
    if wraps {
        e.uses.helpers.insert(Helper::Here);
    }
    if let Some(text) = objects {
        let _ = writeln!(
            methods,
            "            fn visit_map<__A: serde::de::MapAccess<'de>>(self, map: __A) -> Result<{name}, __A::Error> {{\n                {text}\n            }}"
        );
    }
    // The methods of an array and an object name the input's lifetime; the others need none.
    let visitor = if methods.contains("Access<'de>") {
        "impl<'de> serde::de::Visitor<'de>"
    } else {
        "impl serde::de::Visitor<'_>"
    };
    let _ = write!(
        out,
        "\nimpl<'de> Deserialize<'de> for {name} {{\n    fn deserialize<__D: serde::Deserializer<'de>>(deserializer: __D) -> Result<Self, __D::Error> {{\n        struct __Reader;\n        {visitor} for __Reader {{\n            type Value = {name};\n            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n                f.write_str(\"a value of {name}\")\n            }}\n{methods}        }}\n        deserializer.deserialize_any(__Reader)\n    }}\n}}\n"
    );
}

/// The tags of a union, and what hands an object read up to its tag to the member it names: the
/// arms of a `match` of a tag's place, each variant one of `name`.
pub(super) fn by_tag(
    name: &str,
    tagged: &crate::union::Tagged<'_, '_>,
    variants: &[Variant],
) -> (String, String) {
    let key = literal(tagged.key);
    let mut tags: Vec<String> = Vec::new();
    let mut arms = String::new();
    let mut at = 0;
    for (n, lits) in &tagged.known {
        let Some(v) = variants.get(*n) else { continue };
        for l in *lits {
            let tag = literal(&l.norm);
            let how = match v.tag {
                Tag::Said => String::from("map.without()"),
                Tag::Kept => format!("map.with({key}, {tag})"),
            };
            let _ = writeln!(
                arms,
                "                    Ok({at}) => {how}.map({name}::{}),",
                v.name
            );
            tags.push(tag);
            at += 1;
        }
    }
    let rest = tagged.open.and_then(|n| variants.get(n)).map_or_else(
        || {
            String::from(
                "                    Ok(_) => Err(serde::de::Error::custom(\"no such tag\")),\n                    Err(tag) => Err(serde::de::Error::unknown_variant(&tag, TAGS)),\n",
            )
        },
        |v| {
            format!(
                "                    Ok(_) => Err(serde::de::Error::custom(\"no such tag\")),\n                    Err(tag) => map.with({key}, tag).map({name}::{}),\n",
                v.name
            )
        },
    );
    arms.push_str(&rest);
    (tags.join(", "), arms)
}
