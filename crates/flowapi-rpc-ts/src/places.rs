//! The `_meta` keys and the error codes of `protocol.ts`. `MetaKeys` gives each key the type of
//! its value (a union where it rides on places with different types); `MetaCarriers` each type
//! whose own `_meta` carries keys, with those keys and their values. `ProtocolErrorData` gives each code
//! the type of its `data`, `ProtocolError` is the union of the errors' shapes, and
//! `errorMessages` the message each code is sent with.

use crate::text::{Context, doc, lit};
use flowapi::Diagnostics;
use flowapi_rpc::TypeRef;
use std::fmt::Write as _;

/// `received` is the types the module's role receives; `None` for a module of both sides.
pub(crate) fn print(
    out: &mut String,
    ctx: &Context<'_, '_>,
    received: Option<&[TypeRef]>,
    diags: &mut Diagnostics,
) {
    meta(out, ctx, received, diags);
    errors(out, ctx, diags);
}

/// A carrier's keys, each with the types of its value there.
type Keys = Vec<(String, Vec<String>)>;

fn meta(
    out: &mut String,
    ctx: &Context<'_, '_>,
    received: Option<&[TypeRef]>,
    diags: &mut Diagnostics,
) {
    // Each carrier's name with its keys, in the order first met.
    let mut carriers: Vec<(String, Keys)> = Vec::new();
    // The carriers the role receives, by name.
    let mut taken: Vec<String> = Vec::new();
    out.push_str(
        "\n/** The `_meta` keys the protocol defines: each with the type of its value. */\nexport interface MetaKeys {\n",
    );
    for key in ctx.protocol.meta() {
        let mut values: Vec<String> = Vec::new();
        for place in &key.places {
            let value = ctx.type_ref(place.value, diags);
            for &carrier in &place.carriers {
                let Some(name) = ctx.typed.name_of(carrier) else {
                    let at = ctx.loc(place.at);
                    let message = format!("a carrier of `{}` has no declaration", key.key);
                    diags.warn("rpc.ts.unnamed", at, message);
                    continue;
                };
                let is_received = received.is_none_or(|r| r.contains(&carrier));
                if is_received && !taken.iter().any(|c| c == name) {
                    taken.push(name.to_owned());
                }
                let i = carriers.iter().position(|(c, _)| c == name);
                let i = i.unwrap_or_else(|| {
                    carriers.push((name.to_owned(), Vec::new()));
                    carriers.len() - 1
                });
                if let Some((_, keys)) = carriers.get_mut(i) {
                    add(keys, &key.key, &value);
                }
            }
            if !values.contains(&value) {
                values.push(value);
            }
        }
        let ons: Vec<&str> = key.places.iter().map(|p| p.on.as_str()).collect();
        doc(out, "  ", Some(&format!("On {}.", ons.join("; "))), &[]);
        let value = if values.is_empty() {
            String::from("never")
        } else {
            values.join(" | ")
        };
        let _ = writeln!(out, "  {}: {value};", lit(&key.key));
    }
    out.push_str(
        "}\n\n/** The types whose own `_meta` carries keys of the protocol: each with those keys. */\nexport interface MetaCarriers {\n",
    );
    for (carrier, keys) in &carriers {
        let members: Vec<String> = keys
            .iter()
            .map(|(k, v)| format!("{}?: {}", lit(k), v.join(" | ")))
            .collect();
        let _ = writeln!(out, "  {}: {{ {} }};", lit(carrier), members.join("; "));
    }
    out.push_str("}\n");
    out.push_str(
        "\n/** The types this module's side receives whose own `_meta` carries keys: each with those keys. */\nexport type ReceivedCarriers = ",
    );
    if taken.is_empty() {
        out.push_str("{};\n");
    } else {
        let names: Vec<String> = taken.iter().map(|n| lit(n)).collect();
        let _ = writeln!(out, "Pick<MetaCarriers, {}>;", names.join(" | "));
    }
}

/// A key's value on a carrier, once.
fn add(keys: &mut Keys, key: &str, value: &str) {
    match keys.iter_mut().find(|(k, _)| k == key) {
        Some((_, values)) if !values.iter().any(|v| v == value) => values.push(value.to_owned()),
        Some(_) => {}
        None => keys.push((key.to_owned(), vec![value.to_owned()])),
    }
}

fn errors(out: &mut String, ctx: &Context<'_, '_>, diags: &mut Diagnostics) {
    let codes = ctx.protocol.errors();
    let data: Vec<Option<String>> = codes
        .iter()
        .map(|c| c.data.map(|d| ctx.type_ref(d, diags)))
        .collect();
    out.push_str(
        "\n/** The error codes the protocol defines: each with the type of its `data`. */\nexport interface ProtocolErrorData {\n",
    );
    for (c, d) in codes.iter().zip(&data) {
        doc(out, "  ", Some(&c.message), &[]);
        let d = d.as_deref().unwrap_or("undefined");
        let _ = writeln!(out, "  {}: {d};", lit(&c.code.to_string()));
    }
    out.push_str(
        "}\n\n/** An error the protocol defines, by its code. */\nexport type ProtocolError =",
    );
    if codes.is_empty() {
        out.push_str(" never;\n");
    }
    for (i, (c, d)) in codes.iter().zip(&data).enumerate() {
        let data = d.as_deref().map_or_else(
            || String::from("data?: undefined"),
            |d| format!("data: {d}"),
        );
        let end = if i + 1 == codes.len() { ";" } else { "" };
        let _ = write!(
            out,
            "\n  | {{ code: {}; message: string; {data} }}{end}",
            c.code
        );
    }
    if !codes.is_empty() {
        out.push('\n');
    }
    out.push_str(
        "\n/** The message each error code of the protocol is sent with. */\nexport const errorMessages = {\n",
    );
    for c in codes {
        let _ = writeln!(out, "  {}: {},", lit(&c.code.to_string()), lit(&c.message));
    }
    out.push_str("} as const;\n");
}
