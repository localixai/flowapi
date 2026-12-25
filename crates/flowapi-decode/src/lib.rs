//! flowapi's decoders: TypeScript functions, with no dependency, that take a value as `JSON.parse`
//! gives it and give back the typed value or a refusal with its JSON Pointer. A decoder accepts
//! exactly what its JSON Schema accepts, which the type does not promise (a type is wider where
//! TypeScript cannot say what the schema says), so decoders are compiled from the schemas through
//! the core's schema layer, not printed from the lowered types. A JSON-RPC protocol's tolerance
//! rules apply on top ([`tolerance`]), and its methods get a table per side ([`protocol`]), or
//! only one side's, with only what that side receives (`side`).
//!
//! The layers: [`compile`] reads the schemas into the [`ir`]; `reduce` drops the checks that can
//! never fail and merges the schemas that would print the same; `print` prints it. No I/O (G5): the
//! host gives the documents and writes the text. Decoders read JSON Schema 2020-12, every keyword
//! that asserts: `unevaluatedProperties` and `unevaluatedItems` by the annotations of the schemas
//! applied in place (collected only by the functions under one), `$dynamicRef` through the
//! dynamic scope. Another dialect or meta-schema is an error at generation, as is a `pattern` that
//! is not an ECMAScript regular expression under the `u` flag, or that the oldest engine the
//! decoders target, Node.js 20 (ECMAScript 2024, Unicode 15), would not compile (checked here,
//! so a module never throws where it loads). A module holds only the runtime helpers it calls (`noUnusedLocals`).
//!
//! Two deliberate choices about values, for speed on the hot path, both exact on what
//! `JSON.parse` gives: a property is read as `v[key]` and is there when that is not `undefined`;
//! `Object.hasOwn` is asked only for a name `Object.prototype` has (`toString`, `__proto__`…),
//! which is the only way an object `JSON.parse` made can answer a name it does not hold. And a
//! property set to `undefined` counts as absent everywhere (`required`, the key walks, equality),
//! as `JSON.stringify` writes it: it is not a JSON value, so no peer can have sent it.
//!
//! The dynamic scope is the one state a module keeps: a stack of the schema resources entered,
//! pushed and popped (in `finally`) by each function, only in a module with a `$dynamicRef` that
//! resolves through it. A decode is synchronous, so no two decodes ever see each other's entries.
//!
//! `format` asserts nothing: 2020-12 makes it an annotation unless a meta-schema asks for the
//! format-assertion vocabulary, and the formats the protocols use are either from no registry
//! (`int32`, `uint16`, `uint64`, `double`: a Rust type's width, which the schema's own `minimum`
//! states where it is meant) or ones a peer is not required to check (`uri`, `date-time`). A
//! decoder that refused them would refuse values the schema accepts.

mod compile;
mod ir;
mod methods;
mod print;
mod reduce;
mod side;
mod tolerance;

use compile::Compiled;
use flowapi::names::letters;
use flowapi::schema::Resource;
use flowapi::{Diagnostics, Documents};
use flowapi_rpc::{Message, Params, Protocol, TypeRef, Typed};
use print::Printer;
use std::fmt::Write as _;
use tolerance::Rules;

/// A schema to print a decoder of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    /// The decoder is `decode<name>`.
    pub name: String,
    /// The type it gives, imported from the types file; `None` for `unknown`.
    pub ty: Option<String>,
    /// The schema.
    pub schema: Resource,
}

/// The file a protocol's decoders take in the module `flowapi-rpc-ts` prints, beside `types.ts`.
pub const FILE: &str = "decoders.ts";

/// Decoders of `roots`, with no tolerance rules: for a JSON Schema document or a description's
/// named schemas, in a file of their own that declares the decoder types itself. `types` is the
/// module the types are imported from. `None` when a diagnostic is an error.
#[must_use]
pub fn schemas(docs: &Documents<'_>, roots: &[Root], types: &str) -> (Option<String>, Diagnostics) {
    let head = Head { types, shape: None };
    module(docs, roots, &Rules::default(), &head, &|_| String::new())
}

/// Decoders of every type a protocol names, with its tolerance rules, and its table by side and
/// method (`decoders`), as [`FILE`] in the module `flowapi-rpc-ts` prints: typed by its
/// `types.ts`, printed for `typed` (the same program, so the same names), and taking the decoder
/// types from its `runtime/decode.ts`. With `role`, a side the protocol names, only what that
/// side receives (`side.rs`) and its table: its params, the other sides' results. `None` when a
/// diagnostic is an error.
#[must_use]
pub fn protocol(
    docs: &Documents<'_>,
    protocol: &Protocol,
    typed: &Typed<'_>,
    role: Option<&str>,
) -> (Option<String>, Diagnostics) {
    let rules = Rules::of(protocol);
    let refs = match role {
        None => refs(protocol),
        Some(side) => received(docs, protocol, side),
    };
    let name = |r: TypeRef| {
        typed
            .name_of(r)
            .map(str::to_owned)
            .or_else(|| protocol.get(r).map(|t| identifier(&t.name)))
            .unwrap_or_default()
    };
    let roots: Vec<Root> = refs
        .iter()
        .filter_map(|&r| {
            let t = protocol.get(r)?;
            Some(Root {
                name: name(r),
                ty: typed.name_of(r).map(str::to_owned),
                schema: t.schema.clone(),
            })
        })
        .collect();
    let tables = |_: &Compiled| methods::tables(protocol, role, &|r| format!("decode{}", name(r)));
    let head = Head {
        types: "./types.js",
        shape: Some("./runtime/decode.js"),
    };
    module(docs, &roots, &rules, &head, &tables)
}

/// The types `side` receives and holds a decoder for, sorted (`side.rs`).
#[must_use]
pub fn received(docs: &Documents<'_>, protocol: &Protocol, side: &str) -> Vec<TypeRef> {
    let (_, all, _) = flowapi::spec::roots(docs);
    let index = flowapi::spec::index(docs, &all);
    side::received(docs, &index, &Rules::of(protocol), protocol, side)
}

/// What a decoders file imports.
struct Head<'a> {
    /// The module of the types.
    types: &'a str,
    /// The module of the decoder types; `None` to declare them in the file.
    shape: Option<&'a str>,
}

/// Every type a protocol holds a decoder for: those its documents name, and those its methods,
/// errors and `_meta` keys use.
fn refs(protocol: &Protocol) -> Vec<TypeRef> {
    let mut out: Vec<TypeRef> = protocol
        .types()
        .iter()
        .filter(|t| t.defined)
        .filter_map(|t| protocol.defined(&t.name))
        .collect();
    for m in protocol.methods() {
        let params = match &m.message {
            Message::Request(r) => {
                out.push(r.result);
                out.extend(r.partial);
                &r.params
            }
            Message::Notification(p) => p,
        };
        if let Params::Schema { ty, .. } = params {
            out.push(*ty);
        }
    }
    out.extend(protocol.errors().iter().filter_map(|e| e.data));
    out.extend(
        protocol
            .meta()
            .iter()
            .flat_map(|k| k.places.iter().map(|p| p.value)),
    );
    out.sort();
    out.dedup();
    out
}

fn module(
    docs: &Documents<'_>,
    roots: &[Root],
    rules: &Rules,
    head: &Head<'_>,
    tail: &dyn Fn(&Compiled) -> String,
) -> (Option<String>, Diagnostics) {
    let (_, all, mut diags) = flowapi::spec::roots(docs);
    let index = flowapi::spec::index(docs, &all);
    let named: Vec<(String, Resource)> = roots
        .iter()
        .map(|r| (r.name.clone(), r.schema.clone()))
        .collect();
    let (compiled, found) = compile::compile(docs, &index, rules, &named);
    diags.extend(found);
    if diags.has_errors() {
        return (None, diags);
    }
    let compiled = reduce::reduce(compiled);
    let mut out = String::from(
        "// Generated by flowapi: decoders that accept exactly what each JSON Schema accepts. Do not edit.\n",
    );
    let mut imports: Vec<&str> = roots.iter().filter_map(|r| r.ty.as_deref()).collect();
    imports.sort_unstable();
    imports.dedup();
    if !imports.is_empty() {
        let from = compile::quote(head.types);
        let _ = writeln!(out, "import type {{ {} }} from {from}", imports.join(", "));
    }
    match head.shape {
        Some(from) => {
            let from = compile::quote(from);
            let names = "Decoded, Decoder, ProtocolDecoders";
            let _ = writeln!(out, "import type {{ {names} }} from {from}\n");
        }
        None => {
            out.push('\n');
            out.push_str(print::SHAPE);
            out.push('\n');
        }
    }
    let mut printer = Printer::new(&compiled);
    let mut code = String::new();
    for (root, (_, id)) in roots.iter().zip(&compiled.roots) {
        let ty = root.ty.as_deref().unwrap_or("unknown");
        let f = printer.callee(*id);
        let _ = writeln!(
            code,
            "export const decode{}: Decoder<{ty}> = (input) => done<{ty}>({f}, input)",
            root.name
        );
    }
    code.push('\n');
    code.push_str(&tail(&compiled));
    code.push_str(&printer.functions());
    code.push_str(&printer.constants());
    out.push_str(&print::runtime(&code));
    out.push_str(&code);
    (Some(out), diags)
}

/// A name as a TypeScript identifier: what is not a letter or a digit of some alphabet, `_` or
/// `$` dropped.
fn identifier(name: &str) -> String {
    let mut out: String = name
        .chars()
        .filter(|&c| letters::continues(c) || c == '_' || c == '$')
        .collect();
    let starts = |c: char| letters::starts(c) || c == '_' || c == '$';
    if !out.starts_with(starts) {
        out.insert(0, '_');
    }
    out
}
