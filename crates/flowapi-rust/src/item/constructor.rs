//! A struct's `new`: its required properties given, the others absent. A struct that leaves nothing
//! out has none, its literal says as much.

use super::INDENT;
use std::fmt::Write as _;

/// A struct's fields, as `new` needs them.
#[derive(Default)]
pub(super) struct Held {
    /// The required ones: identifier and type.
    given: Vec<(String, String)>,
    /// The others, each with what stands for its absence.
    absent: Vec<(String, &'static str)>,
}

impl Held {
    pub(super) fn push(&mut self, ident: &str, ty: &str, required: bool) {
        if required {
            self.given.push((ident.to_owned(), ty.to_owned()));
        } else {
            self.absent.push((ident.to_owned(), "None"));
        }
    }

    /// The map of the properties the schema does not name.
    pub(super) fn extra(&mut self, ident: &str) {
        self.absent.push((ident.to_owned(), "BTreeMap::new()"));
    }

    pub(super) fn print(&self, name: &str, out: &mut String) {
        if self.absent.is_empty() {
            return;
        }
        let args: Vec<String> = (self.given.iter())
            .map(|(ident, ty)| format!("{ident}: {ty}"))
            .collect();
        let idents = self.given.iter().map(|(ident, _)| ident.clone());
        let absent = self
            .absent
            .iter()
            .map(|(ident, no)| format!("{ident}: {no}"));
        let fields: Vec<String> = idents.chain(absent).collect();
        let _ = write!(
            out,
            "\nimpl {name} {{\n{INDENT}/// With its required properties, the others absent.\n{INDENT}pub fn new({}) -> Self {{\n{INDENT}{INDENT}Self {{ {} }}\n{INDENT}}}\n}}\n",
            args.join(", "),
            fields.join(", ")
        );
    }
}
