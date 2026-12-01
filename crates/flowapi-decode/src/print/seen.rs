//! `unevaluatedProperties` and `unevaluatedItems`, printed after every other keyword of their
//! schema: what `h` holds then is what this schema and those applied in place to the same value
//! (and passing) evaluated, so the rest is checked against the `unevaluated*` schema, which then
//! has evaluated everything.

use super::object::Place;
use super::{Code, Printer, Seg, guard, leaf};
use crate::ir::{Checks, Types};

impl Printer<'_> {
    pub(super) fn unevaluated(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        if !self.ev {
            return;
        }
        if let Some(u) = c.unevaluated_properties
            && leaf::admits(c.types, Types::OBJECT)
        {
            let guarded = guard(c.types, Types::OBJECT, "isObject(v)", code);
            if !self.is_any(u) {
                code.open("if (!h.all) {");
                code.open("for (const k of keys(v)) {");
                code.line("if (h.props.has(k)) continue");
                code.line("const x = v[k]");
                let place = Place {
                    seg: Seg::Var("k"),
                    set: "put(o, v, k, ",
                    never: "property is not allowed: no other keyword evaluated it",
                };
                self.value(u, "x", &place, keeps, code);
                code.close("}");
                code.close("}");
            }
            code.line("h.all = true");
            if guarded {
                code.close("}");
            }
        }
        if let Some(u) = c.unevaluated_items
            && leaf::admits(c.types, Types::ARRAY)
        {
            let guarded = guard(c.types, Types::ARRAY, "Array.isArray(v)", code);
            if !self.is_any(u) {
                code.open("for (let i = h.items; i < v.length; i++) {");
                code.line("if (h.some.has(i)) continue");
                code.line("const x = v[i]");
                let place = Place {
                    seg: Seg::Var("i"),
                    set: "putItem(o, v, i, ",
                    never: "item is not allowed: no other keyword evaluated it",
                };
                self.value(u, "x", &place, keeps, code);
                code.close("}");
            }
            code.line("h.items = Infinity");
            if guarded {
                code.close("}");
            }
        }
    }
}
