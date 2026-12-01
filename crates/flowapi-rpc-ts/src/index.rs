//! `index.ts`: what the module exports. Every type `types.ts` declares but those the protocol keeps
//! out of its documentation (a routing union), the tables and constructors of `protocol.ts`,
//! `decoders` of `decoders.ts`, and the runtime's names. A declared type whose name `protocol.ts` or the runtime exports is left
//! out, with a warning: it is still `types.ts`'s, imported from there.

use crate::tables::Names;
use crate::text::{Context, start};
use flowapi::Diagnostics;
use flowapi::graph::Origin;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// What `decoders.ts` exports for the peer: the decoders by side and method.
const DECODERS: &str = "decoders";

/// The runtime's exported values, by file.
const RUNTIME_VALUES: &[(&str, &[&str])] =
    &[("runtime/errors.js", &["PeerError", "RpcError", "codes"])];

/// The runtime's exported types, by file.
const RUNTIME_TYPES: &[(&str, &[&str])] = &[
    (
        "runtime/decode.js",
        &[
            "DecodeError",
            "Decoded",
            "Decoder",
            "MethodDecoders",
            "ProtocolDecoders",
        ],
    ),
    ("runtime/errors.js", &["PeerFailure"]),
    (
        "runtime/types.js",
        &[
            "CommonOptions",
            "HandlerContext",
            "Handlers",
            "Hooks",
            "NotificationContext",
            "NotificationHandlers",
            "NotificationsOf",
            "NotifyArgs",
            "ParamsOf",
            "PartialPeerOptions",
            "Peer",
            "PeerIssue",
            "PeerOptions",
            "ProgressConvention",
            "ProtocolDescriptor",
            "RequestArgs",
            "RequestOptions",
            "RequestsOf",
            "ResultOf",
            "RpcId",
            "SideOf",
            "SideTables",
            "SignalLike",
            "Tables",
            "Timers",
        ],
    ),
];

pub(crate) fn print(ctx: &Context<'_, '_>, names: &Names, diags: &mut Diagnostics) -> String {
    let taken: BTreeSet<&str> = RUNTIME_VALUES
        .iter()
        .chain(RUNTIME_TYPES)
        .flat_map(|(_, list)| list.iter().copied())
        .chain(names.types.iter().map(String::as_str))
        .chain(names.values.iter().map(String::as_str))
        .chain([DECODERS])
        .collect();
    let internal: BTreeSet<_> = ctx
        .protocol
        .types()
        .iter()
        .filter(|t| t.internal)
        .map(|t| (t.schema.doc, t.schema.node))
        .collect();
    let program = ctx.typed.program();
    let mut types = Vec::new();
    for decl in program.decls() {
        let origin = program.get(decl.ty).origin;
        if origin.is_some_and(|o| internal.contains(&(o.doc, o.node))) {
            continue;
        }
        if taken.contains(decl.name.as_str()) {
            let at = origin.map_or_else(start, |o: Origin| ctx.loc(o));
            let message = format!(
                "the type `{}` is named as the module's own export: index.ts leaves it out, import it from types.ts",
                decl.name
            );
            diags.warn("rpc.ts.name", at, message);
            continue;
        }
        types.push(decl.name.as_str());
    }
    let mut out = String::from(crate::HEADER);
    out.push('\n');
    list(&mut out, "export type", &types, "./types.js");
    let tables: Vec<&str> = names.types.iter().map(String::as_str).collect();
    list(&mut out, "export type", &tables, "./protocol.js");
    let values: Vec<&str> = names.values.iter().map(String::as_str).collect();
    list(&mut out, "export", &values, "./protocol.js");
    list(&mut out, "export", &[DECODERS], "./decoders.js");
    for (file, names) in RUNTIME_VALUES {
        list(&mut out, "export", names, file);
    }
    for (file, names) in RUNTIME_TYPES {
        list(&mut out, "export type", names, file);
    }
    out
}

/// One `export … from` of `names`, one name a line; nothing when there are none.
fn list(out: &mut String, export: &str, names: &[&str], from: &str) {
    if names.is_empty() {
        return;
    }
    let from = if from.starts_with('.') {
        from.to_owned()
    } else {
        format!("./{from}")
    };
    let _ = writeln!(out, "{export} {{");
    for name in names {
        let _ = writeln!(out, "  {name},");
    }
    let _ = writeln!(out, "}} from \"{from}\";");
}
