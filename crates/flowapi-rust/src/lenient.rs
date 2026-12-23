//! Fields a protocol says to read even when their value is not what their schema says: what each
//! is read as instead ([`Lenient`]), and what reads it so. The message
//! is read on: a later version's value in one field never loses the others. What is read is the
//! same as without the rule wherever the type takes the value; but a union told apart no better than
//! by trying each member takes the first that reads the value, and one with such a field reads more.
//! What serde_json itself cannot hold is no value to put aside, and is an error of the whole text: a
//! number past `f64` (`1e400`), a string cut inside a surrogate pair (`"\\ud83d"`).

use crate::emit::Emitter;
use crate::helpers::Helper;
use crate::ident::{literal, snake};
use flowapi::Program;
use flowapi::graph::Origin;
use flowapi::id::TypeId;
use std::fmt::Write as _;

/// How a property is read when its value is not what its schema says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lenient {
    /// The property's schema.
    pub schema: Origin,
    /// What a value its schema refuses is read as; `None`: the refusal is an error.
    pub refused: Option<Instead>,
    /// Whether an array's items their schema refuses are left out.
    pub skip_items: bool,
    /// What `null` is read as, as JSON; `None`: as its schema says.
    pub null: Option<String>,
}

/// What is read in place of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instead {
    /// Nothing: the property is absent.
    Absent,
    /// This JSON.
    Value(String),
}

/// The rule on a field: that of the first schema with one, of those it was merged from.
fn rule<'l>(p: &Program<'_>, rules: &'l [Lenient], from: &[TypeId]) -> Option<&'l Lenient> {
    if rules.is_empty() {
        return None;
    }
    let mut left: Vec<TypeId> = from.iter().rev().copied().collect();
    let mut seen: Vec<TypeId> = Vec::new();
    while let Some(id) = left.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let ty = p.get(id);
        if let Some(found) = rules.iter().find(|r| Some(r.schema) == ty.origin) {
            return Some(found);
        }
        left.extend(ty.merged.iter().rev());
    }
    None
}

/// A field to be read: its schemas, its Rust type before any `Option` for its absence, and where
/// it stands.
pub(crate) struct Field<'a> {
    /// The schemas that say what it holds.
    pub(crate) from: &'a [TypeId],
    pub(crate) ty: &'a str,
    pub(crate) required: bool,
    pub(crate) within: &'a str,
    pub(crate) ident: &'a str,
}

/// The value of a field with a rule, read from `entries`, its own function added to `functions`;
/// `None` when the field is read as any other.
pub(crate) fn with(
    e: &mut Emitter<'_, '_>,
    f: &Field<'_>,
    functions: &mut String,
) -> Option<String> {
    let rule = rule(e.p, &e.target.lenient, f.from)?;
    // An array read item by item is one the type states as an array; every value is what
    // `serde_json::Value` takes.
    let array = f.ty.starts_with("Vec<") || f.ty.starts_with("Option<Vec<");
    let items = rule.skip_items && array;
    let absent = !f.required && rule.refused == Some(Instead::Absent);
    let refused = match &rule.refused {
        Some(Instead::Value(json)) => Some(json.as_str()),
        Some(Instead::Absent) | None => None,
    };
    let soft = absent || refused.is_some();
    if rule.null.is_none() && (f.ty == "serde_json::Value" || !(soft || items)) {
        return None;
    }
    let reader = if items { "soft_items" } else { "soft" };
    if soft || items {
        e.uses.helpers.insert(Helper::Soft);
        if items {
            e.uses.helpers.insert(Helper::SoftItems);
        }
    }
    if absent && rule.null.is_none() {
        return Some(format!("{reader}(entries)?"));
    }
    let mut body = Body {
        e,
        field: f,
        read: String::new(),
    };
    body.read(rule, (soft || items).then_some(reader), absent, refused);
    let read = body.read;
    let base = format!(
        "read_{}_{}",
        snake(f.within),
        f.ident.trim_start_matches("r#")
    );
    let name = e.fresh(&base);
    let to = given(f, "", f.ty);
    let _ = write!(
        functions,
        "\nfn {name}(entries: &mut dyn HeldEntries) -> Result<{to}, serde_json::Error> {{\n{read}}}\n"
    );
    Some(format!("{name}(entries)?"))
}

/// `value` in the field's `Option`, when it may be absent: `<open>Option<…>` for a type, `Some(…)`
/// for a value.
fn given(f: &Field<'_>, value: &str, ty: &str) -> String {
    match (f.required, value) {
        (true, "") => ty.to_owned(),
        (true, _) => value.to_owned(),
        (false, "") => format!("Option<{ty}>"),
        (false, _) => format!("Some({value})"),
    }
}

/// A function's body, as it is written.
struct Body<'a, 'e, 'p, 't> {
    e: &'e mut Emitter<'p, 't>,
    field: &'a Field<'a>,
    read: String,
}

impl Body<'_, '_, '_, '_> {
    fn read(&mut self, rule: &Lenient, reader: Option<&str>, absent: bool, refused: Option<&str>) {
        let f = self.field;
        // Where `null` has a value of its own, it is told from the type's own values.
        let null = rule.null.as_deref();
        let bare =
            f.ty.strip_prefix("Option<")
                .and_then(|t| t.strip_suffix('>'));
        let ty = match null {
            Some(_) => format!("Option<{}>", bare.unwrap_or(f.ty)),
            None => f.ty.to_owned(),
        };
        let value = if bare.is_some() { "Some(v)" } else { "v" };
        let value = given(f, value, "");
        let _ = match reader {
            Some(reader) => writeln!(
                self.read,
                "    let read: Option<{ty}> = {reader}(entries)?;"
            ),
            None => writeln!(self.read, "    let read: {ty} = value(entries)?;"),
        };
        self.read.push_str("    Ok(match read {\n");
        let some = |inside: &str| match reader {
            Some(_) => format!("Some({inside})"),
            None => inside.to_owned(),
        };
        if let Some(json) = null {
            let to = self.instead(json);
            self.arm(&some("Some(v)"), &value);
            self.arm(&some("None"), &to);
        } else {
            self.arm("Some(v)", &given(f, "v", ""));
        }
        if reader.is_some() {
            let to = match refused {
                Some(json) => self.instead(json),
                None if absent => String::from("None"),
                None => String::from("return Err(serde::de::Error::custom(\"expected an array\"))"),
            };
            self.arm("None", &to);
        }
        self.read.push_str("    })\n");
    }

    fn arm(&mut self, value: &str, to: &str) {
        let _ = writeln!(self.read, "        {value} => {to},");
    }

    /// The default's value: an empty array written as one, anything else read from its JSON.
    fn instead(&mut self, json: &str) -> String {
        let empty = json == "[]" && self.field.ty.starts_with("Vec<");
        let value = if empty {
            String::from("Vec::new()")
        } else {
            self.e.uses.helpers.insert(Helper::Instead);
            format!("instead({})?", literal(json))
        };
        given(self.field, &value, "")
    }
}
