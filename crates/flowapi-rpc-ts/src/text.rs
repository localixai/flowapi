//! What every printer here shares: the protocol with its program, a named type written as
//! `protocol.ts` refers to it (`T.<name>`, the TypeScript target's name), doc comments, names.

use flowapi::graph::Origin;
use flowapi::{Diagnostics, Documents, Loc};
use flowapi_rpc::{Protocol, Stability, TypeRef, Typed};

/// The protocol and its types as the TypeScript target named them.
pub(crate) struct Context<'c, 't> {
    pub(crate) docs: &'c Documents<'t>,
    pub(crate) protocol: &'c Protocol,
    pub(crate) typed: &'c Typed<'t>,
}

impl Context<'_, '_> {
    /// A named type as `protocol.ts` writes it; `unknown`, with a warning, for one the program
    /// declares under no name (none of the model's types: each is a root).
    pub(crate) fn type_ref(&self, ty: TypeRef, diags: &mut Diagnostics) -> String {
        if let Some(name) = self.typed.name_of(ty) {
            return format!("T.{name}");
        }
        let (at, name) = self.protocol.get(ty).map_or_else(
            || (start(), String::new()),
            |n| (self.docs.loc(n.schema.doc, n.schema.node), n.name.clone()),
        );
        let message = format!("`{name}` has no declaration to refer to: printed as `unknown`");
        diags.warn("rpc.ts.unnamed", at, message);
        String::from("unknown")
    }

    /// Where a schema is, for a diagnostic.
    pub(crate) fn loc(&self, at: Origin) -> Loc {
        self.docs.loc(at.doc, at.node)
    }
}

/// The start of the first document: where a finding with no schema of its own is reported.
pub(crate) fn start() -> Loc {
    Loc {
        doc: flowapi::id::DocId::FIRST,
        offset: 0,
    }
}

/// A doc comment of `text`'s lines and then `tags`, each line indented by `indent`; nothing when
/// both are empty. No `*/` in the text can end it early.
pub(crate) fn doc(out: &mut String, indent: &str, text: Option<&str>, tags: &[&str]) {
    let mut lines: Vec<String> = text
        .map(|t| t.trim().lines().map(|l| l.replace("*/", "*\\/")).collect())
        .unwrap_or_default();
    if !lines.is_empty() && !tags.is_empty() {
        lines.push(String::new());
    }
    lines.extend(tags.iter().map(|t| (*t).to_owned()));
    if lines.is_empty() {
        return;
    }
    out.push_str(indent);
    out.push_str("/**\n");
    for line in lines {
        out.push_str(indent);
        out.push_str(" *");
        if !line.trim().is_empty() {
            out.push(' ');
            out.push_str(line.trim_end());
        }
        out.push('\n');
    }
    out.push_str(indent);
    out.push_str(" */\n");
}

/// The doc tags of how settled a method is.
pub(crate) fn tags(stability: Stability) -> &'static [&'static str] {
    match stability {
        Stability::Stable => &[],
        Stability::Unstable => &["@experimental"],
        Stability::Deprecated => &["@deprecated"],
    }
}

/// A side's name as the start of a type's: its words, each capitalized (`agent` is `Agent`).
pub(crate) fn pascal(side: &str) -> String {
    let mut out = String::new();
    for word in side.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "Side");
    }
    out
}

/// A string as a TypeScript string literal.
pub(crate) fn lit(s: &str) -> String {
    flowapi_ts::string_literal(s)
}
