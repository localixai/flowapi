//! What each side handles, in `protocol.rs`: for a side `agent`, `Agent`, which stands for it, and the
//! module `agent` of its methods, each a type with its name, params and result, and of the two
//! enums a message that reaches it is read into. A protocol that names one side has an `Other`, which
//! handles nothing. A method either side handles is in the module
//! `either`, and in the enums of both.

use crate::Context;
use flowapi::Diagnostics;
use flowapi_rpc::{Message, Method, Params, Side, Stability};
use flowapi_rust::text::{Names, doc, literal, one_line, pascal, snake};
use std::fmt::Write as _;

/// A method, as it is printed.
struct Item<'p> {
    method: &'p Method,
    /// Its type, in the module of its side.
    name: String,
    /// The type of its params.
    params: String,
    /// The type of its result; `None` for a notification.
    result: Option<String>,
}

pub(crate) fn print(
    out: &mut String,
    ctx: &Context<'_, '_>,
    names: &mut Names,
    diags: &mut Diagnostics,
) {
    cancel(out, ctx);
    let either = items(ctx, &Side::Either, diags);
    let shared = names.take("either");
    if !either.is_empty() {
        module(out, &shared, "The methods either side handles.", &either);
        out.push_str("}\n");
    }
    let mut sides = ctx.protocol.sides().to_vec();
    if sides.len() < 2 {
        // A protocol of one side's methods is spoken to by a side that has none.
        sides.push(String::from("other"));
    }
    for side in &sides {
        let own = items(ctx, &Side::Named(side.clone()), diags);
        let stands = names.take(&pascal(side, "Side", "Side"));
        let within = names.take(&snake(side));
        let called = one_line(side);
        out.push('\n');
        doc(out, "", &format!("The `{called}` side."));
        let _ = write!(
            out,
            "#[derive(Clone, Copy, Debug)]\npub enum {stands} {{}}\n"
        );
        // Each method by its path from the side's module, and from the file itself.
        let all: Vec<(&Item<'_>, String)> = (own.iter().map(|i| (i, i.name.clone())))
            .chain(
                either
                    .iter()
                    .map(|i| (i, format!("super::{shared}::{}", i.name))),
            )
            .collect();
        for (_, path) in &all {
            let path = path
                .strip_prefix("super::")
                .map_or_else(|| format!("{within}::{path}"), str::to_owned);
            let _ = writeln!(out, "impl rpc::Handles<{path}> for {stands} {{}}");
        }
        module(
            out,
            &within,
            &format!("What the `{called}` side handles."),
            &own,
        );
        let mut variants = Names::default();
        let calls: Vec<Read<'_>> = all
            .iter()
            .map(|(item, path)| Read {
                item,
                path,
                variant: variants.take(&item.name),
            })
            .collect();
        enums(out, &called, &calls);
        out.push_str("}\n");
        reads(out, &stands, &within, &calls);
    }
}

/// How a request is cancelled, which every side is told.
fn cancel(out: &mut String, ctx: &Context<'_, '_>) {
    let how = ctx.protocol.cancellation().map_or_else(
        || String::from("None"),
        |c| {
            let (method, id) = (literal(&c.method), literal(&c.id));
            format!("Some(rpc::Cancel {{ method: {method}, id: {id} }})")
        },
    );
    let _ = write!(
        out,
        "\n/// How a request is cancelled, where the protocol says.\nconst CANCEL: Option<rpc::Cancel> = {how};\n"
    );
}

/// The methods of a side, but the one the peer cancels by.
fn items<'p>(ctx: &Context<'p, '_>, side: &Side, diags: &mut Diagnostics) -> Vec<Item<'p>> {
    let cancel = ctx.protocol.cancellation().map(|c| c.method.as_str());
    let mut names = Names::of(["Request", "Notification"]);
    let mut out = Vec::new();
    for method in ctx.protocol.methods() {
        if method.side != *side || cancel == Some(method.name.as_str()) {
            continue;
        }
        let (params, result) = match &method.message {
            Message::Request(r) => (&r.params, Some(ctx.type_ref(r.result, diags))),
            Message::Notification(params) => (params, None),
        };
        let params = match params {
            Params::Absent => String::from("()"),
            Params::Schema { ty, required } => {
                let ty = ctx.type_ref(*ty, diags);
                if *required {
                    ty
                } else {
                    format!("Option<{ty}>")
                }
            }
        };
        // A request and a notification may go by one name.
        let twin = out.iter().any(|i: &Item<'_>| i.method.name == method.name);
        let mut name = pascal(&method.name, "Method", "M");
        if twin {
            name.push_str(result.as_ref().map_or("Notification", |_| "Request"));
        }
        out.push(Item {
            method,
            name: names.take(&name),
            params,
            result,
        });
    }
    out
}

/// The module of a side's methods, left open for its enums.
fn module(out: &mut String, name: &str, says: &str, items: &[Item<'_>]) {
    out.push('\n');
    doc(out, "", says);
    let _ = write!(out, "pub mod {name} {{\n    use super::{{rpc, types}};\n");
    for item in items {
        out.push('\n');
        describe(out, item.method);
        let name = &item.name;
        let kind = if item.result.is_some() {
            "Request"
        } else {
            "Notification"
        };
        let _ = write!(
            out,
            "    #[derive(Clone, Copy, Debug)]\n    pub enum {name} {{}}\n\n    impl rpc::{kind} for {name} {{\n        const METHOD: &'static str = {};\n        type Params = {};\n",
            literal(&item.method.name),
            item.params
        );
        if let Some(result) = &item.result {
            let _ = writeln!(out, "        type Result = {result};");
        }
        out.push_str("    }\n");
    }
}

/// A method's name in a comment.
fn named(method: &Method) -> String {
    format!("`{}`", one_line(&method.name))
}

/// A method's doc comment: its name, what it does and how settled it is.
fn describe(out: &mut String, method: &Method) {
    let mut text = named(method);
    if let Some(docs) = &method.docs {
        text.push_str("\n\n");
        text.push_str(docs.trim());
    }
    match method.stability {
        // ACP writes that a method is unstable in its description.
        Stability::Stable | Stability::Unstable => {}
        Stability::Deprecated => text.push_str("\n\nDeprecated."),
    }
    doc(out, "    ", &text);
}

/// A method a side's message is read into: its type's path, and its variant.
struct Read<'i> {
    item: &'i Item<'i>,
    path: &'i str,
    variant: String,
}

/// The requests and the notifications of a side.
fn enums(out: &mut String, side: &str, calls: &[Read<'_>]) {
    out.push('\n');
    doc(
        out,
        "    ",
        &format!("A request the `{side}` side answers."),
    );
    out.push_str("    #[derive(Debug)]\n    pub enum Request {\n");
    for call in calls.iter().filter(|c| c.item.result.is_some()) {
        doc(out, "        ", &named(call.item.method));
        let _ = writeln!(
            out,
            "        {}({}, rpc::Reply<{}>),",
            call.variant, call.item.params, call.path
        );
    }
    out.push_str("    }\n\n");
    doc(
        out,
        "    ",
        &format!("A notification the `{side}` side takes."),
    );
    out.push_str("    #[derive(Clone, Debug, PartialEq)]\n    pub enum Notification {\n");
    for call in calls.iter().filter(|c| c.item.result.is_none()) {
        doc(out, "        ", &named(call.item.method));
        let _ = writeln!(out, "        {}({}),", call.variant, call.item.params);
    }
    out.push_str("    }\n");
}

/// `rpc::Side` for a side: a message read into its enums, by its method.
fn reads(out: &mut String, stands: &str, within: &str, calls: &[Read<'_>]) {
    let arms = |request: bool| {
        let mut arms = String::new();
        for call in calls.iter().filter(|c| c.item.result.is_some() == request) {
            let (kind, reply) = if request {
                ("Request", ", to.reply()")
            } else {
                ("Notification", "")
            };
            let read = if call.item.params == "()" {
                "none"
            } else {
                "read"
            };
            let _ = writeln!(
                arms,
                "            {} => Ok({within}::{kind}::{}(call.{read}()?{reply})),",
                literal(&call.item.method.name),
                call.variant
            );
        }
        arms
    };
    let _ = write!(
        out,
        "\nimpl rpc::Side for {stands} {{\n    type Request = {within}::Request;\n    type Notification = {within}::Notification;\n    const CANCEL: Option<rpc::Cancel> = CANCEL;\n\n    fn request<'de, D: serde::Deserializer<'de>>(call: rpc::Call<'_, D>, to: rpc::Ticket) -> Result<Self::Request, rpc::Unread> {{\n        match call.method {{\n{}            _ => Err(rpc::Unread::Method),\n        }}\n    }}\n\n    fn notification<'de, D: serde::Deserializer<'de>>(call: rpc::Call<'_, D>) -> Result<Self::Notification, rpc::Unread> {{\n        match call.method {{\n{}            _ => Err(rpc::Unread::Method),\n        }}\n    }}\n}}\n",
        arms(true),
        arms(false)
    );
}
