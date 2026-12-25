//! An item printed: a struct for an object, an enum of renamed unit variants for strings of a
//! few values, an untagged enum for a choice, a type alias (or, on a cycle of aliases, a
//! transparent newtype) for anything else.

mod constructor;
mod read;
mod reader;
mod told;
mod tried;

use crate::doc::{self, Says};
use crate::emit::Emitter;
use crate::helpers::Helper;
use crate::ident::{Taken, cased, literal, pascal, says};
use crate::lenient;
use crate::objects::called;
use crate::shape::{Choice, Part, Shape, Slot, expand, nullable};
use flowapi::graph::{Kind, Lit};
use flowapi::id::TypeId;
use std::fmt::Write as _;

const DERIVE: &str = "#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]\n";
/// Of a type whose `Read` or `Deserialize` is printed.
const DERIVE_READ: &str = "#[derive(Serialize, Debug, Clone, PartialEq)]\n";
const INDENT: &str = "    ";

/// A declaration: its doc comment, then the item its type reads as.
pub(crate) fn decl(e: &mut Emitter<'_, '_>, i: usize, id: TypeId, out: &mut String) {
    let p = e.p;
    let ty = p.get(id);
    let choice = expand(p, id);
    let widened = matches!(&choice, Choice::Parts(ps) if matches!(ps.as_slice(), [Part::Object(s, _)] if s.widened));
    let says = Says {
        text: true,
        lossy: true,
        widened,
    };
    doc::write(out, "", &doc::lines(ty, says));
    match choice {
        Choice::Any => alias(e, i, "serde_json::Value", out),
        Choice::Parts(mut parts) => {
            let nullable_pair = parts.len() == 2 && parts.iter().any(|x| matches!(x, Part::Null));
            if parts.len() > 1 && !nullable_pair {
                body_untagged(e, i, id, &parts, out);
                return;
            }
            match parts.pop() {
                Some(Part::Object(shape, _)) if parts.is_empty() && !shape.is_map() => {
                    body_struct(e, i, &shape, out)
                }
                Some(Part::Lits(lits)) if parts.is_empty() => body_lits(e, i, &lits, out),
                last => {
                    parts.extend(last);
                    let text = e.choice(i, id, parts, "", true);
                    alias(e, i, &text, out);
                }
            }
        }
    }
}

/// The attributes of an item whose own name and variants' are `names`.
fn derive<'a>(e: &Emitter<'_, '_>, names: impl IntoIterator<Item = &'a str>, out: &mut String) {
    out.push_str(cased(names));
    out.push_str(if e.target.reader { DERIVE_READ } else { DERIVE });
}

fn alias(e: &mut Emitter<'_, '_>, i: usize, text: &str, out: &mut String) {
    let name = e.name(i).to_owned();
    if e.plan.newtype.binary_search(&i).is_ok() {
        derive(e, [name.as_str()], out);
        let _ = writeln!(out, "#[serde(transparent)]\npub struct {name}(pub {text});");
        if e.target.reader {
            reader::newtype(&name, out);
        }
    } else {
        out.push_str(cased([name.as_str()]));
        let _ = writeln!(out, "pub type {name} = {text};");
        if let Some(item) = e.items.get_mut(i) {
            item.alias = true;
        }
    }
}

/// An unnamed struct: only what its type does not check is said of it, the rest is said at
/// the field that holds it.
pub(crate) fn shape(
    e: &mut Emitter<'_, '_>,
    i: usize,
    s: &Shape<'_>,
    src: TypeId,
    out: &mut String,
) {
    let says = Says {
        text: false,
        lossy: true,
        widened: s.widened,
    };
    doc::write(out, "", &doc::lines(e.p.get(src), says));
    body_struct(e, i, s, out);
}

pub(crate) fn lits(e: &mut Emitter<'_, '_>, i: usize, lits: &[&Lit<'_>], out: &mut String) {
    body_lits(e, i, lits, out);
}

pub(crate) fn untagged<'p, 't>(
    e: &mut Emitter<'p, 't>,
    i: usize,
    id: TypeId,
    parts: &[Part<'p, 't>],
    out: &mut String,
) {
    body_untagged(e, i, id, parts, out);
}

fn body_struct(e: &mut Emitter<'_, '_>, i: usize, s: &Shape<'_>, out: &mut String) {
    let p = e.p;
    let name = e.name(i).to_owned();
    let mut functions = String::new();
    let mut entries = reader::Entries::default();
    let reader = e.target.reader;
    derive(e, [name.as_str()], out);
    if s.extra == Slot::Never && !reader {
        out.push_str("#[serde(deny_unknown_fields)]\n");
    }
    let _ = writeln!(out, "pub struct {name} {{");
    let mut held = constructor::Held::default();
    let (names, mut idents) = crate::ident::fields(s.fields.iter().map(|f| f.name));
    for (f, ident) in s.fields.iter().zip(names) {
        if let Some(d) = f.doc {
            let says = Says {
                text: true,
                lossy: false,
                widened: false,
            };
            doc::write(out, INDENT, &doc::lines(p.get(d), says));
        }
        let mut attrs: Vec<String> = Vec::new();
        if !says(ident.strip_prefix("r#").unwrap_or(&ident), f.name) {
            attrs.push(format!("rename = {}", literal(f.name)));
        }
        let ty = e.slot(i, f.ty, f.name, true);
        let null_ok = nullable(p, f.ty);
        let by = lenient::with(
            e,
            &lenient::Field {
                from: &f.from,
                ty: &ty,
                required: f.required,
                within: &name,
                ident: &ident,
            },
            &mut functions,
        );
        // Absent is `None`, `null` is `Some(None)`: the two stay apart.
        let apart = !f.required && null_ok;
        entries.push(f.name, &ident, f.required, apart && by.is_none(), by);
        attrs.extend(attributes(e, f.required, null_ok, &ty));
        let ty = if f.required {
            ty
        } else {
            format!("Option<{ty}>")
        };
        held.push(&ident, &ty, f.required);
        if !attrs.is_empty() {
            let _ = writeln!(out, "{INDENT}#[serde({})]", attrs.join(", "));
        }
        let _ = writeln!(out, "{INDENT}pub {ident}: {ty},");
    }
    let mut extra = None;
    if s.extra != Slot::Never {
        let value = e.slot(i, s.extra, "extra", false);
        e.uses.map = true;
        let ident = idents.take("extra");
        let _ = writeln!(out, "{INDENT}/// Every other property.");
        let _ = writeln!(out, "{INDENT}#[serde(flatten)]");
        let _ = writeln!(out, "{INDENT}pub {ident}: BTreeMap<String, {value}>,");
        held.extra(&ident);
        extra = Some(ident);
    }
    out.push_str("}\n");
    if e.target.constructors {
        held.print(&name, out);
    }
    if reader {
        entries.print(&name, extra.as_deref(), out);
    }
    out.push_str(&functions);
}

/// What tells serde's derive how a field is left out and read; the last only where it reads.
fn attributes(e: &mut Emitter<'_, '_>, required: bool, null_ok: bool, ty: &str) -> Vec<String> {
    let mut attrs = Vec::new();
    let reader = e.target.reader;
    if !required {
        let default = if reader { "" } else { "default, " };
        attrs.push(format!(
            "{default}skip_serializing_if = \"Option::is_none\""
        ));
    }
    if reader || !null_ok {
        return attrs;
    }
    if !required {
        attrs.push(String::from("deserialize_with = \"deserialize_some\""));
        e.uses.helpers.insert(Helper::Some);
    } else if ty != "serde_json::Value" && ty != "()" {
        // A field whose type reads `null` is optional to serde unless it is read by hand.
        attrs.push(String::from(
            "deserialize_with = \"Deserialize::deserialize\"",
        ));
    }
    attrs
}

fn body_lits(e: &Emitter<'_, '_>, i: usize, lits: &[&Lit<'_>], out: &mut String) {
    derive(e, [e.name(i)], out);
    let _ = writeln!(out, "pub enum {} {{", e.name(i));
    let mut idents = Taken::default();
    let mut variants: Vec<(String, &str)> = Vec::with_capacity(lits.len());
    for l in lits {
        let ident = idents.take(&pascal(&l.norm, "Empty", "V"));
        if !says(&ident, &l.norm) {
            let _ = writeln!(out, "{INDENT}#[serde(rename = {})]", literal(&l.norm));
        }
        let _ = writeln!(out, "{INDENT}{ident},");
        variants.push((ident, &l.norm));
    }
    out.push_str("}\n");
    if e.target.reader {
        reader::strings(e.name(i), &variants, out);
    }
}

fn body_untagged<'p, 't>(
    e: &mut Emitter<'p, 't>,
    i: usize,
    id: TypeId,
    parts: &[Part<'p, 't>],
    out: &mut String,
) {
    let p = e.p;
    if let Some(how) = crate::union::dispatch(p, parts) {
        return told::print(e, i, parts, &how, out);
    }
    let mut parts = parts.to_vec();
    crate::shape::order(p, &mut parts);
    let mut variants: Vec<(String, bool)> = Vec::with_capacity(parts.len());
    let mut body = String::new();
    let mut idents = Taken::default();
    for part in &parts {
        let ident = idents.take(&variant(e, part));
        if matches!(part, Part::Null) {
            let _ = writeln!(body, "{INDENT}{ident},");
            variants.push((ident, true));
            continue;
        }
        if let Part::Ref(r) = part {
            let says = Says {
                text: p.name_of(*r).is_none(),
                lossy: false,
                widened: false,
            };
            doc::write(&mut body, INDENT, &doc::lines(p.get(*r), says));
        }
        let payload = e.part(i, (i, crate::emit::ITEM_LITS), part.clone(), &ident, true);
        let _ = writeln!(body, "{INDENT}{ident}({payload}),");
        variants.push((ident, false));
    }
    let said = tried::named(p, id, &parts);
    let names = variants.iter().map(|(ident, _)| ident.as_str());
    out.push_str(cased(names.chain([e.name(i)])));
    // What picks the member named first is written out, as a module's `Read` is.
    let by_hand = e.target.reader || said.is_some();
    out.push_str(if by_hand { DERIVE_READ } else { DERIVE });
    let _ = writeln!(out, "#[serde(untagged)]\npub enum {} {{", e.name(i));
    out.push_str(&body);
    out.push_str("}\n");
    match said {
        said if e.target.reader => reader::tried(e.name(i), &variants, said.as_ref(), out),
        Some(said) => tried::print(e.name(i), &variants, &said, out),
        None => {}
    }
}

/// A variant's name: the type it holds when that is named, else the JSON kind.
fn variant(e: &Emitter<'_, '_>, part: &Part<'_, '_>) -> String {
    let p = e.p;
    match part {
        Part::Null => String::from("Null"),
        Part::Bool => String::from("Bool"),
        Part::Int => String::from("Integer"),
        Part::Num => String::from("Number"),
        Part::Str | Part::Lits(_) => String::from("String"),
        Part::Array(_) => String::from("Array"),
        Part::Object(_, src) => (src.name.clone())
            .or_else(|| Some(called(p, src.ty)).filter(|n| !n.is_empty()))
            .unwrap_or_else(|| String::from("Object")),
        Part::Ref(r) => match p.name_of(*r) {
            Some(name) => name.to_owned(),
            None if !called(p, *r).is_empty() => called(p, *r),
            None => String::from(match &p.get(*r).kind {
                Kind::Intersection(_) => "AllOf",
                Kind::Union(_) => "AnyOf",
                Kind::Value(_) => "Value",
                Kind::Any | Kind::Never | Kind::Alias(_) => "Variant",
            }),
        },
    }
}
