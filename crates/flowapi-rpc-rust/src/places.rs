//! The `_meta` keys and the error codes of `protocol.rs`: `meta`, a type per key with the type of its
//! value (where a key rides on places with different ones, the first under the key's name and each
//! other as `<Key>As<Type>`), and `errors`, a constant
//! per code with its message and the type of its `data`.

use crate::Context;
use flowapi::Diagnostics;
use flowapi_rust::text::{Names, doc, literal, pascal, snake};
use std::fmt::Write as _;

pub(crate) fn print(out: &mut String, ctx: &Context<'_, '_>, diags: &mut Diagnostics) {
    meta(out, ctx, diags);
    errors(out, ctx, diags);
}

fn meta(out: &mut String, ctx: &Context<'_, '_>, diags: &mut Diagnostics) {
    if ctx.protocol.meta().is_empty() {
        return;
    }
    out.push_str("\n/// The `_meta` keys the protocol defines, each with the type of its value.\npub mod meta {\n    use super::{rpc, types};\n    pub use super::rpc::Key;\n");
    let mut names = Names::of(["Key"]);
    for key in ctx.protocol.meta() {
        // Each type of the key's value, with the places it is there.
        let mut values: Vec<(String, Vec<&str>)> = Vec::new();
        for place in &key.places {
            let value = ctx.type_ref(place.value, diags);
            match values.iter_mut().find(|(v, _)| *v == value) {
                Some((_, on)) => on.push(&place.on),
                None => values.push((value, vec![&place.on])),
            }
        }
        for (n, (value, on)) in values.into_iter().enumerate() {
            let mut name = pascal(&key.key, "Key", "K");
            if n > 0 {
                name = format!("{name}As{}", value.rsplit("::").next().unwrap_or_default());
            }
            let name = names.take(&name);
            out.push('\n');
            doc(
                out,
                "    ",
                &format!("`{}`, on {}.", key.key, on.join("; ")),
            );
            let _ = write!(
                out,
                "    #[derive(Clone, Copy, Debug)]\n    pub enum {name} {{}}\n\n    impl Key for {name} {{\n        const NAME: &'static str = {};\n        type Value = {value};\n    }}\n",
                literal(&key.key)
            );
        }
    }
    out.push_str("}\n");
}

fn errors(out: &mut String, ctx: &Context<'_, '_>, diags: &mut Diagnostics) {
    let mut codes: Vec<(i64, &str, String)> = Vec::new();
    for error in ctx.protocol.errors() {
        let data = error.data.map(|d| ctx.type_ref(d, diags));
        let data = data.unwrap_or_else(|| String::from("()"));
        codes.push((error.code, &error.message, data));
    }
    let cancelled = ctx.protocol.cancellation().and_then(|c| c.code);
    if let Some(code) = cancelled.filter(|c| codes.iter().all(|(known, ..)| known != c)) {
        codes.push((code, "Request cancelled", String::from("()")));
    }
    if codes.is_empty() {
        return;
    }
    out.push_str("\n/// The error codes the protocol defines, each with its message and the type of its `data`.\npub mod errors {\n    use super::{rpc, types};\n");
    let mut names = Names::default();
    for (code, message, data) in codes {
        let name = names.take(&snake(message).trim_start_matches("r#").to_uppercase());
        out.push('\n');
        doc(out, "    ", message);
        let _ = writeln!(
            out,
            "    pub const {name}: rpc::Code<{data}> = rpc::Code::new({code}, {});",
            literal(message)
        );
    }
    out.push_str("}\n");
}
