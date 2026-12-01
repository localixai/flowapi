//! The open unions of `protocol.ts`: a named union whose last word is a catch-all, so a reader
//! takes a variant a later version adds. The catch-all's tag is any string, so the union does not
//! narrow by its tag; `Known<Name>` is the union without it, which does, and `isKnown<Name>` the
//! guard that tells one from the other. The open union stays the type of what is on the wire.
//!
//! An open union is found by the schema's own structure, never by a name: an `anyOf` or `oneOf`
//! whose one branch reserves the others' tags with `not` (each reserved schema an object with a
//! `const` string at the same required property) and whose every other branch holds that
//! property's `const`, one of those reserved. The catch-all holds the property with no `const`.

use crate::tables::Names;
use crate::text::{Context, doc, lit};
use flowapi::id::NodeId;
use flowapi::json::{Tree, Value};
use std::fmt::Write as _;

/// An open union: its declared name, its tag property and the tags of its known variants.
pub(crate) struct Open {
    name: String,
    tag: String,
    tags: Vec<String>,
}

/// Every named type the program declares that is an open union, in the protocol's order.
pub(crate) fn find(ctx: &Context<'_, '_>) -> Vec<Open> {
    let mut out: Vec<Open> = Vec::new();
    for t in ctx.protocol.types().iter().filter(|t| t.defined) {
        let r = ctx.protocol.defined(&t.name);
        let Some(name) = r.and_then(|r| ctx.typed.name_of(r)) else {
            continue;
        };
        let Some(tree) = ctx.docs.get(t.schema.doc).map(|d| &d.tree) else {
            continue;
        };
        if out.iter().any(|o| o.name == name) {
            continue;
        }
        if let Some((tag, tags)) = open(tree, t.schema.node) {
            out.push(Open {
                name: name.to_owned(),
                tag,
                tags,
            });
        }
    }
    out
}

/// The names `protocol.ts` exports for them.
pub(crate) fn name(names: &mut Names, open: &[Open]) {
    for o in open {
        names.types.push(format!("Known{}", o.name));
        names.values.push(format!("isKnown{}", o.name));
    }
}

/// Each union's known part and its guard.
pub(crate) fn print(out: &mut String, open: &[Open]) {
    for o in open {
        let Open { name, tag, tags } = o;
        let known = format!("Known{name}");
        let set = format!("known{name}");
        let words = format!(
            "`{name}` without its catch-all: the variants the protocol names, each by its `{tag}`, which\na `switch` narrows. `{name}` stays the type of what arrives."
        );
        out.push('\n');
        doc(out, "", Some(&words), &[]);
        let union: Vec<String> = tags.iter().map(|t| lit(t)).collect();
        let _ = writeln!(
            out,
            "export type {known} = Extract<T.{name}, {{ {}: {} }}>;",
            lit(tag),
            union.join(" | ")
        );
        let words = format!("Whether a `{name}` is one of the variants the protocol names.");
        out.push('\n');
        doc(out, "", Some(&words), &[]);
        let _ = writeln!(
            out,
            "export function isKnown{name}(value: T.{name}): value is {known} {{\n  return {set}.has(value[{}]);\n}}",
            lit(tag)
        );
        let _ = writeln!(
            out,
            "\nconst {set}: ReadonlySet<string> = new Set([{}]);",
            union.join(", ")
        );
    }
}

/// The tag property and the known tags of a union schema whose one branch is a catch-all.
fn open(tree: &Tree<'_>, node: NodeId) -> Option<(String, Vec<String>)> {
    let branches = tree
        .get(node, "anyOf")
        .or_else(|| tree.get(node, "oneOf"))?;
    let branches = tree.items(branches);
    let mut catch_all = None;
    for &b in branches {
        // A union with two catch-alls is none this reads: which variants are known is unclear.
        if let Some(found) = reserved(tree, b)
            && catch_all.replace((b, found)).is_some()
        {
            return None;
        }
    }
    let (all, (tag, reserved)) = catch_all?;
    let open_tag = tree.get(tree.get(all, "properties")?, &tag)?;
    if tree.get(open_tag, "const").is_some() || !required(tree, all, &tag) {
        return None;
    }
    let mut tags: Vec<String> = Vec::new();
    for &b in branches.iter().filter(|&&b| b != all) {
        let t = const_tag(tree, b, &tag)?;
        if !reserved.contains(&t) {
            return None;
        }
        if !tags.contains(&t) {
            tags.push(t);
        }
    }
    (!tags.is_empty()).then_some((tag, tags))
}

/// The property and the tags a branch's `not` reserves: each schema under it (or it alone) an
/// object requiring one property whose `const` is a string, the same property in each.
fn reserved(tree: &Tree<'_>, branch: NodeId) -> Option<(String, Vec<String>)> {
    let not = tree.get(branch, "not")?;
    let list = tree.get(not, "anyOf").or_else(|| tree.get(not, "oneOf"));
    let schemas: Vec<NodeId> = list.map_or_else(|| vec![not], |l| tree.items(l).to_vec());
    let mut tag: Option<String> = None;
    let mut tags = Vec::new();
    for s in schemas {
        let props = tree.get(s, "properties")?;
        let [member] = tree.members(props) else {
            return None;
        };
        let key = tree.string(member.key)?.into_owned();
        if tag.get_or_insert_with(|| key.clone()) != &key || !required(tree, s, &key) {
            return None;
        }
        tags.push(tree.as_str(tree.get(member.value, "const")?)?.into_owned());
    }
    Some((tag?, tags))
}

/// A branch's tag: the `const` string of its property `tag`, which it requires.
fn const_tag(tree: &Tree<'_>, branch: NodeId, tag: &str) -> Option<String> {
    let property = tree.get(tree.get(branch, "properties")?, tag)?;
    let value = tree.as_str(tree.get(property, "const")?)?.into_owned();
    required(tree, branch, tag).then_some(value)
}

/// Whether an object schema's `required` names `key`.
fn required(tree: &Tree<'_>, schema: NodeId, key: &str) -> bool {
    tree.get(schema, "required").is_some_and(|r| {
        matches!(tree.value(r), Value::Array(_))
            && tree
                .items(r)
                .iter()
                .any(|&k| tree.as_str(k).is_some_and(|s| s == key))
    })
}
