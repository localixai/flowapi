//! The constants a decoders file declares once after its functions, however many use each: a
//! pattern's `RegExp`, a compound literal compared by structure, an `enum`'s values, a union's
//! branches and its table by tag.

use crate::compile::quote;
use crate::ir::Lit;
use std::collections::HashMap;

/// The module's constants, each declared once however many functions use it.
#[derive(Default)]
pub(crate) struct Consts {
    pub(super) decls: Vec<String>,
    by_text: HashMap<String, String>,
}

impl Consts {
    fn add(&mut self, prefix: &str, key: String, ty: &str, value: &str) -> String {
        if let Some(name) = self.by_text.get(&key) {
            return name.clone();
        }
        let name = format!("{prefix}{}", self.decls.len() + 1);
        self.decls.push(format!("const {name}: {ty} = {value}"));
        self.by_text.insert(key, name.clone());
        name
    }

    pub(super) fn literal(&mut self, lit: &Lit) -> String {
        self.add("K", format!("K{}", lit.text), "unknown", &lit.text)
    }

    pub(super) fn pattern(&mut self, p: &str) -> String {
        let value = format!("new RegExp({}, 'u')", quote(p));
        self.add("P", format!("P{p}"), "RegExp", &value)
    }

    pub(super) fn values(&mut self, values: &[Lit], set: bool) -> String {
        let list: Vec<&str> = values.iter().map(|v| v.text.as_str()).collect();
        let list = format!("[{}]", list.join(", "));
        if set {
            let value = format!("new Set<unknown>({list})");
            self.add("E", format!("S{list}"), "ReadonlySet<unknown>", &value)
        } else {
            self.add("E", format!("A{list}"), "readonly unknown[]", &list)
        }
    }

    pub(super) fn branches(&mut self, names: &[&str]) -> String {
        let list = format!("[{}]", names.join(", "));
        self.add("B", format!("B{list}"), "readonly Check[]", &list)
    }

    pub(super) fn table(&mut self, entries: &[(String, String)]) -> String {
        let list: Vec<String> = entries
            .iter()
            .map(|(k, b)| format!("[{}, {b}]", quote(k)))
            .collect();
        let value = format!("new Map<string, readonly Check[]>([{}])", list.join(", "));
        self.add(
            "T",
            format!("T{value}"),
            "ReadonlyMap<string, readonly Check[]>",
            &value,
        )
    }

    pub(super) fn anchors(&mut self, entries: &[(u32, String)]) -> String {
        let list: Vec<String> = entries.iter().map(|(r, f)| format!("[{r}, {f}]")).collect();
        let value = format!("new Map<number, Check>([{}])", list.join(", "));
        self.add(
            "D",
            format!("D{value}"),
            "ReadonlyMap<number, Check>",
            &value,
        )
    }
}
