//! What reads a type, printed with it ([`crate::Rust::reader`]): its `Read`, which every type of the
//! module has, and a `Deserialize` that is no more than a way to it. serde's own derive makes four to
//! seven times the code for a struct that keeps the properties it does not know, and holds each of
//! those once more on the way.

use super::told::Variant;
use crate::emit::Emitter;
use crate::helpers::Helper;
use crate::ident::literal;
use crate::union::{Dispatch, Objects};
use std::fmt::Write as _;

/// The two impls of a type, `body` the lines of its `Read`.
fn print(name: &str, body: &str, out: &mut String) {
    let _ = write!(
        out,
        "\nimpl Read for {name} {{\n    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {{\n{body}    }}\n}}\n\nimpl<'de> Deserialize<'de> for {name} {{\n    fn deserialize<__D: serde::Deserializer<'de>>(d: __D) -> Result<Self, __D::Error> {{\n        read(d)\n    }}\n}}\n"
    );
}

/// A type that holds another and is written as it.
pub(super) fn newtype(name: &str, out: &mut String) {
    print(name, "        Read::read(held).map(Self)\n", out);
}

/// An enum of strings: its variants, each with its string, in one order.
pub(super) fn strings(name: &str, variants: &[(String, &str)], out: &mut String) {
    let names: Vec<String> = variants.iter().map(|(_, s)| literal(s)).collect();
    let mut body = format!(
        "        const NAMES: &[&str] = &[{}];\n        Ok(match held.place(NAMES, \"{name}\")? {{\n",
        names.join(", ")
    );
    for (n, (variant, _)) in variants.iter().enumerate() {
        // `place` gives no other place than theirs.
        let at = if n + 1 == variants.len() {
            String::from("_")
        } else {
            n.to_string()
        };
        let _ = writeln!(body, "            {at} => Self::{variant},");
    }
    body.push_str("        })\n");
    print(name, &body, out);
}

/// A union whose members are tried in turn: the value is kept, and each member reads it. A variant
/// that is `null` holds nothing.
pub(super) fn tried(name: &str, variants: &[(String, bool)], out: &mut String) {
    let mut body = String::from("        let value = serde_json::Value::read(held)?;\n");
    for (variant, null) in variants {
        let _ = if *null {
            writeln!(
                body,
                "        if value.is_null() {{\n            return Ok(Self::{variant});\n        }}"
            )
        } else {
            writeln!(
                body,
                "        if let Ok(v) = read(&value) {{\n            return Ok(Self::{variant}(v));\n        }}"
            )
        };
    }
    let _ = writeln!(
        body,
        "        Err(serde::de::Error::custom(\"it is of no member of {name}\"))"
    );
    print(name, &body, out);
}

/// A union told apart by kind and by tag: the value goes to the one variant that takes it.
pub(super) fn told(
    e: &mut Emitter<'_, '_>,
    name: &str,
    how: &Dispatch<'_, '_>,
    variants: &[Variant],
    out: &mut String,
) {
    let arm = |n: Option<usize>| n.and_then(|n| variants.get(n)).map(|v| v.name.as_str());
    let mut body = String::from("        match held {\n");
    if let Some(n) = how.null.filter(|&n| how.null_alone(n)) {
        let to = arm(Some(n)).unwrap_or_default();
        let _ = writeln!(body, "            Held::Null => Ok(Self::{to}),");
    }
    let one = match &how.object {
        Objects::One(n) => Some(*n),
        Objects::None | Objects::Tagged(_) => None,
    };
    for (kinds, n) in [
        ("Held::Null", how.null.filter(|&n| !how.null_alone(n))),
        ("Held::Bool(_)", how.boolean),
        (
            "(Held::Signed(_) | Held::Unsigned(_) | Held::Float(_))",
            how.number,
        ),
        ("(Held::Text(_) | Held::Owned(_))", how.string),
        ("Held::Array(_)", how.array),
        ("Held::Object(_)", one),
    ] {
        if let Some(to) = arm(n) {
            let _ = writeln!(
                body,
                "            held @ {kinds} => Read::read(held).map(Self::{to}),"
            );
        }
    }
    if let Objects::Tagged(tagged) = &how.object {
        e.uses.helpers.insert(Helper::Tagged);
        let (tags, arms) = super::read::by_tag("Self", tagged, variants);
        let key = literal(tagged.key);
        let _ = writeln!(
            body,
            "            Held::Object(entries) => {{\n                const TAGS: &[&str] = &[{tags}];\n                let (tag, map) = Tagged::read({key}, TAGS, entries)?;\n                match tag {{\n{arms}                }}\n            }}"
        );
    }
    let _ = writeln!(
        body,
        "            other => Err(other.refused(\"a value of {name}\")),\n        }}"
    );
    print(name, &body, out);
}

/// The fields of a struct, as its entries are read into them.
#[derive(Default)]
pub(super) struct Entries {
    names: Vec<String>,
    locals: String,
    arms: String,
    fields: Vec<String>,
}

impl Entries {
    /// A field: its property, whether it is always there, whether it keeps `null` apart from its
    /// absence, and the value as a rule has it read.
    pub(super) fn push(
        &mut self,
        name: &str,
        ident: &str,
        required: bool,
        apart: bool,
        by: Option<String>,
    ) {
        let n = self.names.len();
        let value = by.unwrap_or_else(|| String::from("value(entries)?"));
        let value = if required || apart {
            format!("Some({value})")
        } else {
            value
        };
        let name = literal(name);
        let _ = writeln!(self.locals, "        let mut v{n} = None;");
        let _ = writeln!(self.arms, "                Ok({n}) => v{n} = {value},");
        self.fields.push(if required {
            format!("{ident}: required(v{n}, {name})?")
        } else {
            format!("{ident}: v{n}")
        });
        self.names.push(name);
    }

    /// `extra` is the field of the properties the schema does not name; `None` when it allows none.
    pub(super) fn print(mut self, name: &str, extra: Option<&str>, out: &mut String) {
        if let Some(ident) = extra {
            self.locals
                .push_str("        let mut extra = BTreeMap::new();\n");
            self.arms.push_str(
                "                Err(name) => {\n                    extra.insert(name, value(entries)?);\n                }\n",
            );
            self.fields.push(match ident {
                "extra" => String::from("extra"),
                other => format!("{other}: extra"),
            });
        } else {
            self.arms.push_str(
                "                Err(name) => return Err(serde::de::Error::unknown_field(&name, NAMES)),\n",
            );
        }
        let body = format!(
            "        const NAMES: &[&str] = &[{}];\n        let Held::Object(entries) = held else {{\n            return Err(held.refused(\"an object of {name}\"));\n        }};\n{}        while let Some(name) = entries.name(NAMES)? {{\n            match name {{\n{}                Ok(_) => entries.value(&mut skip)?,\n            }}\n        }}\n        Ok(Self {{ {} }})\n",
            self.names.join(", "),
            self.locals,
            self.arms,
            self.fields.join(", ")
        );
        print(name, &body, out);
    }
}
