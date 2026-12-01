//! The schemas applied in place to the value a function was given: `allOf` and `$ref`, `anyOf`
//! and `oneOf` (dispatched by a tag where every branch fixes one), `not`, `if`/`then`/`else`, and
//! `$dynamicRef` through the dynamic scope. Where the function collects what it evaluates (`h`),
//! each passing schema's evaluation is added to it: `anyOf` runs every branch then, as 2020-12's
//! annotations need, `if`'s count only when it passes, and `not`'s never.

use super::{Code, Printer, Seg, flow, leaf};
use crate::compile::quote;
use crate::ir::{Body, Checks, Id};

impl Printer<'_> {
    /// The call of `id`'s function on `v`, given `h` when it collects.
    fn call(&mut self, id: Id, h: &str) -> String {
        let f = self.callee(id);
        let collects = self
            .collects
            .get(self.target(id).index())
            .copied()
            .unwrap_or(false);
        if self.ev && collects && self.records(id) {
            format!("{f}(v, {h})")
        } else {
            format!("{f}(v)")
        }
    }

    /// Whether `id`'s function would record anything: not a leaf's or `true`'s.
    fn records(&self, id: Id) -> bool {
        match self.compiled.node(self.target(id)).map(|n| &n.body) {
            Some(Body::Checks(c)) => !leaf::is_leaf(c),
            Some(Body::Any | Body::Never) | None => false,
        }
    }

    /// Checks `v` against `id` and keeps what it changed in `o`.
    pub(super) fn apply(&mut self, id: Id, keeps: bool, code: &mut Code) {
        let records = self.ev && self.records(id);
        if (keeps && self.changes(id)) || records {
            let r = self.fresh("r");
            let call = self.call(id, "h");
            code.line(&format!("const {r} = {call}"));
            code.line(&format!("if ({r} instanceof Fail) return {r}"));
            if keeps && self.changes(id) {
                code.line(&format!("o = merge(v, o, {r})"));
            }
        } else {
            self.check(id, "v", Seg::Here, "no value is allowed here", code);
        }
    }

    pub(super) fn applicators(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        for &id in &c.all {
            self.apply(id, keeps, code);
        }
        for d in &c.dynamic {
            let table = self.anchors(&d.name);
            let own = self.callee(d.own);
            let r = self.fresh("r");
            let h = if self.ev { ", h" } else { "" };
            code.line(&format!("const {r} = dynamic({table}, {own})(v{h})"));
            code.line(&format!("if ({r} instanceof Fail) return {r}"));
            if keeps {
                code.line(&format!("o = merge(v, o, {r})"));
            }
        }
        for (list, union) in [(&c.any, "first"), (&c.one, "only")] {
            let Some(branches) = list else { continue };
            let call = self.union(branches, union);
            let r = self.fresh("r");
            code.line(&format!("const {r} = {call}"));
            code.line(&format!("if ({r} instanceof Fail) return {r}"));
            if keeps && branches.iter().any(|&b| self.changes(b)) {
                code.line(&format!("o = merge(v, o, {r})"));
            }
        }
        if let Some(not) = c.not {
            let call = if self.is_any(not) {
                String::from("v")
            } else {
                format!("{}(v)", self.callee(not))
            };
            let message = Seg::Here.fail("matches the schema of not");
            code.line(&format!("if (!({call} instanceof Fail)) return {message}"));
        }
        if let Some(w) = &c.when {
            self.when(w, keeps, code);
        }
    }

    fn when(&mut self, w: &crate::ir::When, keeps: bool, code: &mut Code) {
        let seen = self.ev && self.records(w.test);
        if w.then.is_none() && w.otherwise.is_none() && !seen {
            return;
        }
        if seen {
            code.line("const t = new Seen()");
        }
        let call = self.call(w.test, "t");
        code.open(&format!("if ({call} instanceof Fail) {{"));
        if let Some(e) = w.otherwise {
            self.apply(e, keeps, code);
        }
        code.close("} else {");
        code.depth += 1;
        if seen {
            code.line("h.add(t)");
        }
        if let Some(t) = w.then {
            self.apply(t, keeps, code);
        }
        code.close("}");
    }

    pub(super) fn is_any(&self, id: Id) -> bool {
        matches!(
            self.compiled.node(self.target(id)).map(|n| &n.body),
            Some(Body::Any)
        )
    }

    /// The table a `$dynamicRef` to `name` looks its anchor up in, by resource.
    fn anchors(&mut self, name: &str) -> String {
        let compiled = self.compiled;
        let list = compiled.anchors.iter().find(|(n, _)| n == name);
        let entries: Vec<(u32, String)> = list
            .map(|(_, l)| l.iter().map(|&(rid, id)| (rid, self.callee(id))).collect())
            .unwrap_or_default();
        self.consts.anchors(&entries)
    }

    /// The call that runs a union's branches: all of them, or those its tag leaves.
    fn union(&mut self, branches: &[Id], run: &str) -> String {
        let (run, h) = match (self.ev, run) {
            (true, "first") => ("firstSeen", ", h"),
            (true, _) => ("onlySeen", ", h"),
            (false, _) => (run, ""),
        };
        let names: Vec<String> = branches.iter().map(|&b| self.callee(b)).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let all = self.consts.branches(&refs);
        let Some(d) = flow::dispatch(self.compiled, branches) else {
            return format!("{run}(v, {all}{h})");
        };
        let mut entries = Vec::new();
        for (tag, ids) in &d.table {
            let names: Vec<String> = ids.iter().map(|&b| self.callee(b)).collect();
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            entries.push((tag.clone(), self.consts.branches(&refs)));
        }
        let rest: Vec<String> = d.rest.iter().map(|&b| self.callee(b)).collect();
        let refs: Vec<&str> = rest.iter().map(String::as_str).collect();
        let rest = self.consts.branches(&refs);
        let table = self.consts.table(&entries);
        let key = quote(&d.key);
        format!("{run}(v, pick(v, {key}, {table}, {rest}, {all}){h})")
    }
}
