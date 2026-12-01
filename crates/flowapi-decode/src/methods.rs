//! A protocol's decoders by side and method, in the shape the runtime takes (`ProtocolDecoders`:
//! a `MethodDecoders` per named side, as a method's name alone is ambiguous across sides): for
//! each request the side handles, the decoder of its `params` and of the result its answer holds;
//! for each notification it takes, the decoder of its `params`. A method either side handles is
//! under every named side. For one role, its own side holds only what it reads (params) and every
//! other side only the results of the requests it handles, which the role sends.

use crate::compile::quote;
use flowapi_rpc::{Message, Method, Params, Protocol, Side, TypeRef};
use std::fmt::Write as _;

/// The decoder of `params` a method without them takes, printed where one is.
const ABSENT: &str = "\
/** The decoder of a message that takes no `params`: it must leave them out. */
const absent: Decoder<undefined> = (input) =>
  input === undefined ? { ok: true, value: undefined } : { ok: false, error: { path: '', message: 'the method takes no params' } }

";

/// The decoder of `params` a method may leave out, printed where one is.
const OPTIONAL: &str = "\
/** A decoder of `params` the message may leave out, read as `{}` when it does. */
const optional =
  <T>(decode: Decoder<T>): Decoder<T> =>
  (input) =>
    decode(input === undefined ? {} : input)

";

/// The table, `decoder` naming the decoder of each type a method names; for `role`, its part.
pub(crate) fn tables(
    protocol: &Protocol,
    role: Option<&str>,
    decoder: &dyn Fn(TypeRef) -> String,
) -> String {
    let mut out = String::new();
    out.push_str(
        "/** What each side reads: the params of what it handles, the results of its answers. */\n",
    );
    out.push_str("export const decoders: ProtocolDecoders = {\n");
    for side in protocol.sides() {
        let named = Side::Named(side.clone());
        let methods: Vec<&Method> = protocol.handled_by(&named).collect();
        // What this table holds for `role`: params where it is the side, results where not.
        let reads = role.is_none_or(|r| r == side);
        let answers = role.is_none_or(|r| r != side);
        let _ = writeln!(out, "  {}: {{", quote(side));
        out.push_str("    requests: {\n");
        for m in &methods {
            if let Message::Request(r) = &m.message {
                let mut parts = Vec::new();
                if reads {
                    parts.push(format!("params: {}", params(&r.params, decoder)));
                }
                if answers {
                    parts.push(format!("result: {}", decoder(r.result)));
                }
                let _ = writeln!(out, "      {}: {{ {} }},", quote(&m.name), parts.join(", "));
            }
        }
        out.push_str("    },\n");
        // A side the role only sends requests to has no notifications for it to read.
        if reads {
            out.push_str("    notifications: {\n");
            for m in &methods {
                if let Message::Notification(p) = &m.message {
                    let _ = writeln!(out, "      {}: {},", quote(&m.name), params(p, decoder));
                }
            }
            out.push_str("    },\n");
        }
        out.push_str("  },\n");
    }
    out.push_str("}\n\n");
    let mut head = String::new();
    if out.contains(": absent") {
        head.push_str(ABSENT);
    }
    if out.contains("optional(") {
        head.push_str(OPTIONAL);
    }
    head + &out
}

fn params(p: &Params, decoder: &dyn Fn(TypeRef) -> String) -> String {
    match p {
        Params::Absent => String::from("absent"),
        Params::Schema { ty, required } => {
            let d = decoder(*ty);
            if *required {
                d
            } else {
                format!("optional({d})")
            }
        }
    }
}
