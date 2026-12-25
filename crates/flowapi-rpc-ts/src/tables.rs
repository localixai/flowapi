//! The method tables of `protocol.ts`: for each side, `<Side>Requests`, each request it handles by
//! its exact name to `{ params, result }` (`params?` where the protocol lets it be left out), and
//! `<Side>Notifications`, each notification it takes to its params; `EitherRequests` and
//! `EitherNotifications` for those either side handles. Then `ProtocolTables`, all of them as the
//! runtime's peer reads them, what the runtime is told of the protocol, and the two constructors
//! typed by the tables. A method's doc comment is its description with `@experimental` or
//! `@deprecated` as its stability says.

use crate::text::{Context, comment, doc, lit, pascal, tags};
use flowapi::Diagnostics;
use flowapi_rpc::{Message, Method, Params, Protocol, Side};
use std::fmt::Write as _;

/// The names `protocol.ts` exports: the tables', then the others'.
pub(crate) struct Names {
    /// Each named side with the start of its tables' names.
    pub(crate) sides: Vec<(String, String)>,
    /// Every type name `protocol.ts` exports.
    pub(crate) types: Vec<String>,
    /// Every value name it exports.
    pub(crate) values: Vec<String>,
}

/// The exported names of `protocol.ts` but the tables'.
const OTHER_TYPES: &[&str] = &[
    "Side",
    "ProtocolTables",
    "MetaKeys",
    "MetaCarriers",
    "ReceivedCarriers",
    "ProtocolErrorData",
    "ProtocolError",
];
const VALUES: &[&str] = &[
    "protocol",
    "createPeer",
    "createPartialPeer",
    "errorMessages",
];

pub(crate) fn names(protocol: &Protocol) -> Names {
    let sides: Vec<(String, String)> = protocol
        .sides()
        .iter()
        .map(|s| (s.clone(), pascal(s)))
        .collect();
    let mut types = Vec::new();
    for start in sides.iter().map(|(_, p)| p.as_str()).chain(["Either"]) {
        types.push(format!("{start}Requests"));
        types.push(format!("{start}Notifications"));
    }
    types.extend(OTHER_TYPES.iter().map(|s| (*s).to_owned()));
    Names {
        sides,
        types,
        values: VALUES.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// The imports, `Side` and each side's tables.
pub(crate) fn print(
    out: &mut String,
    ctx: &Context<'_, '_>,
    names: &Names,
    diags: &mut Diagnostics,
) {
    out.push_str("\nimport type * as T from \"./types.js\";\n");
    out.push_str(
        "import { createPartialPeer as partialPeer, createPeer as fullPeer } from \"./runtime/peer.js\";\n",
    );
    out.push_str("import type { PartialPeerOptions, Peer, PeerOptions, ProtocolDescriptor } from \"./runtime/types.js\";\n");
    out.push_str("import { decoders } from \"./decoders.js\";\n");
    let sides: Vec<String> = names.sides.iter().map(|(s, _)| lit(s)).collect();
    out.push_str("\n/** A side of the protocol: the one that handles a message. */\n");
    let union = if sides.is_empty() {
        String::from("never")
    } else {
        sides.join(" | ")
    };
    let _ = writeln!(out, "export type Side = {union};");
    for (side, start) in &names.sides {
        let named = Side::Named(side.clone());
        let what = format!("the `{}` side", comment(side));
        side_tables(out, ctx, start, &what, &named, diags);
    }
    side_tables(out, ctx, "Either", "either side", &Side::Either, diags);
}

/// One side's two tables: the methods it handles, not those of either side.
fn side_tables(
    out: &mut String,
    ctx: &Context<'_, '_>,
    start: &str,
    what: &str,
    side: &Side,
    diags: &mut Diagnostics,
) {
    let methods: Vec<&Method> = ctx
        .protocol
        .methods()
        .iter()
        .filter(|m| &m.side == side)
        .collect();
    let _ = write!(
        out,
        "\n/** The requests {what} handles: each by its method to its params and result. */\nexport interface {start}Requests {{\n"
    );
    for m in &methods {
        let Message::Request(r) = &m.message else {
            continue;
        };
        doc(out, "  ", m.docs.as_deref(), tags(m.stability));
        let params = match r.params {
            Params::Absent => String::from("params?: undefined"),
            Params::Schema { ty, required } => {
                let mark = if required { "" } else { "?" };
                format!("params{mark}: {}", ctx.type_ref(ty, diags))
            }
        };
        let result = ctx.type_ref(r.result, diags);
        let partial = r
            .partial
            .map(|p| format!("; partial: {}", ctx.type_ref(p, diags)))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  {}: {{ {params}; result: {result}{partial} }};",
            lit(&m.name)
        );
    }
    let _ = write!(
        out,
        "}}\n\n/** The notifications {what} takes: each by its method to its params. */\nexport interface {start}Notifications {{\n"
    );
    for m in &methods {
        let Message::Notification(p) = &m.message else {
            continue;
        };
        doc(out, "  ", m.docs.as_deref(), tags(m.stability));
        let params = match p {
            Params::Absent => String::from("undefined"),
            Params::Schema { ty, required: true } => ctx.type_ref(*ty, diags),
            Params::Schema {
                ty,
                required: false,
            } => format!("{} | undefined", ctx.type_ref(*ty, diags)),
        };
        let _ = writeln!(out, "  {}: {params};", lit(&m.name));
    }
    out.push_str("}\n");
}

/// `ProtocolTables`, `protocol` and the constructors: for `role`, of that side's peer alone.
pub(crate) fn peer(out: &mut String, names: &Names, protocol: &Protocol, role: Option<&str>) {
    out.push_str("\n/** Every table of the protocol, as the peer reads them. */\nexport interface ProtocolTables {\n  sides: {\n");
    for (side, start) in &names.sides {
        let _ = writeln!(
            out,
            "    {}: {{ requests: {start}Requests; notifications: {start}Notifications }};",
            lit(side)
        );
    }
    out.push_str(
        "  };\n  either: { requests: EitherRequests; notifications: EitherNotifications };\n",
    );
    let cancel = protocol.cancellation();
    let method = cancel.map_or_else(|| String::from("never"), |c| lit(&c.method));
    let _ = writeln!(out, "  cancel: {method};\n}}");
    out.push_str(
        "\n/**\n * What the peer is told of the protocol: the notification that cancels a request, where it has\n * one, its property naming the request, and the code a cancelled request is answered with; and the\n * notifications each side takes, so that one it does not know is told of.\n */\n",
    );
    out.push_str("export const protocol: ProtocolDescriptor = {\n");
    if let Some(c) = cancel {
        let code = c.code.map(|n| format!(", code: {n}")).unwrap_or_default();
        let _ = writeln!(
            out,
            "  cancel: {{ method: {}, id: {}{code} }},",
            lit(&c.method),
            lit(&c.id)
        );
    }
    out.push_str("  notifications: {\n");
    for (side, _) in &names.sides {
        // A module for one side makes its peer alone.
        if role.is_some_and(|r| r != side) {
            continue;
        }
        let named = Side::Named(side.clone());
        let taken: Vec<String> = protocol
            .handled_by(&named)
            .filter(|m| matches!(m.message, Message::Notification(_)))
            .map(|m| lit(&m.name))
            .collect();
        let _ = writeln!(out, "    {}: [{}],", lit(side), taken.join(", "));
    }
    out.push_str("  },\n};\n");
    // The host names a cancelled request's error only where the protocol names none.
    let options = if cancel.is_some_and(|c| c.code.is_some()) {
        " & { readonly cancelled?: never }"
    } else {
        ""
    };
    let side = role.map_or_else(|| String::from("Side"), lit);
    let what = role.map_or_else(
        || String::from("A peer of side `as`"),
        |r| {
            format!(
                "A peer of side `{}`, the one this module was written for,",
                comment(r)
            )
        },
    );
    // Written at once, so that nothing in the side's name is read as a place of this text.
    let _ = write!(
        out,
        "
/**
 * {what} talking to side `to`, with a handler for every request its side handles:
 * one left out does not compile. What arrives is read by the protocol's decoders (`decoders.ts`)
 * before any handler or caller sees it, unless `decoders` names others, or `false` for none.
 */
export function createPeer<As extends {side}, To extends Exclude<Side, As>>(options: PeerOptions<ProtocolTables, As, To>{options}): Peer<ProtocolTables, As, To> {{
  return fullPeer<ProtocolTables, As, To>(protocol, {{ ...options, decoders: options.decoders ?? decoders }});
}}

/**
 * A peer with any of its handlers: a request it has none for is answered \"method not found\".
 * Its decoders as `createPeer`'s.
 */
export function createPartialPeer<As extends {side}, To extends Exclude<Side, As>>(options: PartialPeerOptions<ProtocolTables, As, To>{options}): Peer<ProtocolTables, As, To> {{
  return partialPeer<ProtocolTables, As, To>(protocol, {{ ...options, decoders: options.decoders ?? decoders }});
}}
"
    );
}
