//! An array schema's checks: the bounds on its length, `uniqueItems`, `prefixItems`, `items`
//! (with `x-deserialize-skip-invalid-items`, which drops a refused item instead of refusing the
//! array) and `contains` with its bounds.

use super::object::Place;
use super::{Code, Printer, Seg, guard, leaf};
use crate::ir::{Checks, Id, Types};

impl Printer<'_> {
    pub(super) fn array(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        let a = &c.array;
        let any = !a.prefix.is_empty()
            || a.items.is_some_and(|i| !self.is_any(i))
            || a.contains.is_some()
            || a.min_items.is_some()
            || a.max_items.is_some()
            || a.unique
            || (self.ev && a.items.is_some());
        if !any || !leaf::admits(c.types, Types::ARRAY) {
            return;
        }
        let guarded = guard(c.types, Types::ARRAY, "Array.isArray(v)", code);
        if let Some(n) = &a.min_items {
            let message = format!("expected at least {n} items");
            code.line(&format!(
                "if (v.length < {n}) return {}",
                Seg::Here.fail(&message)
            ));
        }
        if let Some(n) = &a.max_items {
            let message = format!("expected at most {n} items");
            code.line(&format!(
                "if (v.length > {n}) return {}",
                Seg::Here.fail(&message)
            ));
        }
        if a.unique {
            let message = Seg::Here.fail("expected unique items");
            code.line(&format!("if (!unique(v)) return {message}"));
        }
        for (i, &id) in a.prefix.iter().enumerate() {
            let index = i.to_string();
            code.open(&format!("if (v.length > {i}) {{"));
            let x = self.fresh("x");
            code.line(&format!("const {x} = v[{i}]"));
            let place = Place {
                seg: Seg::Key(&index),
                set: &format!("putItem(o, v, {i}, "),
                never: "no item is allowed here",
            };
            self.value(id, &x, &place, keeps, code);
            code.close("}");
        }
        if let Some(items) = a.items.filter(|&i| !self.is_any(i) || a.skip_invalid) {
            self.items(items, a.prefix.len(), a.skip_invalid, keeps, code);
        }
        if let Some(contains) = &a.contains {
            let n = self.fresh("n");
            let test = self.callee(contains.schema);
            code.line(&format!("let {n} = 0"));
            let record = if self.ev { "; h.some.add(i)" } else { "" };
            code.line(&format!(
                "for (let i = 0; i < v.length; i++) if (!({test}(v[i]) instanceof Fail)) {{ {n}++{record} }}"
            ));
            let min = contains.min.clone().unwrap_or_else(|| String::from("1"));
            let message = format!("expected at least {min} items matching contains");
            code.line(&format!(
                "if ({n} < {min}) return {}",
                Seg::Here.fail(&message)
            ));
            if let Some(max) = &contains.max {
                let message = format!("expected at most {max} items matching contains");
                code.line(&format!(
                    "if ({n} > {max}) return {}",
                    Seg::Here.fail(&message)
                ));
            }
        }
        if self.ev && !a.prefix.is_empty() {
            code.line(&format!("h.items = Math.max(h.items, {})", a.prefix.len()));
        }
        if self.ev && a.items.is_some() {
            code.line("h.items = Infinity");
        }
        if guarded {
            code.close("}");
        }
    }

    /// The items from `from` on. Where they change or are dropped, the array decoded is built
    /// only from the first change on; until then it is the one given.
    fn items(&mut self, id: Id, from: usize, skip: bool, keeps: bool, code: &mut Code) {
        let builds = skip || (keeps && self.changes(id));
        if !builds {
            code.open(&format!("for (let i = {from}; i < v.length; i++) {{"));
            code.line("const x = v[i]");
            self.check(id, "x", Seg::Var("i"), "no item is allowed here", code);
            code.close("}");
            return;
        }
        code.line("let a: unknown[] | undefined");
        code.open(&format!("for (let i = {from}; i < v.length; i++) {{"));
        code.line("const x = v[i]");
        code.line(&format!("const r = {}(x)", self.callee(id)));
        if skip {
            code.open("if (r instanceof Fail) {");
            code.line("a ??= (o as unknown[]).slice(0, i) // x-deserialize-skip-invalid-items");
            code.line("continue");
            code.close("}");
        } else {
            code.line("if (r instanceof Fail) return r.at(i)");
        }
        code.line("if (a) a.push(r)");
        code.line("else if (r !== x) a = [...(o as unknown[]).slice(0, i), r]");
        code.close("}");
        code.line("if (a) o = a");
    }
}
