//! An object schema's checks: `required`, `properties` (with the tolerance rules on them),
//! `dependentRequired`, `dependentSchemas`, and the walk over the object's own keys for
//! `patternProperties`, `additionalProperties`, `propertyNames` and the bounds on their count.

use super::{Code, Printer, Seg, guard, leaf};
use crate::compile::quote;
use crate::ir::{Body, Checks, Fallback, Id, Lit, Object, Prop, Types};

/// The names an object inherits from `Object.prototype`: reading one of them from a value that
/// does not hold it gives the inherited member, so only these are asked with `Object.hasOwn`.
const INHERITED: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// Where a value sits and how a change to it is kept.
pub(super) struct Place<'a> {
    /// Its place, for a refusal's path.
    pub(super) seg: Seg<'a>,
    /// The call that sets it in `o`, without the value and the closing parenthesis.
    pub(super) set: &'a str,
    /// The refusal's message where its schema is `false`.
    pub(super) never: &'a str,
}

/// A property found by walking the object's keys.
const KEY: Place<'static> = Place {
    seg: Seg::Var("k"),
    set: "put(o, v, k, ",
    never: "property is not allowed",
};

/// The condition that `x`, read from `v` under `key`, is there.
fn present(x: &str, key: &str) -> String {
    if INHERITED.contains(&key) {
        format!("{x} !== undefined && Object.hasOwn(v, {})", quote(key))
    } else {
        format!("{x} !== undefined")
    }
}

/// The condition that `v` holds `key`.
fn holds(key: &str) -> String {
    present(&format!("v[{}]", quote(key)), key)
}

/// The condition that `v` does not hold `key`.
fn absent(key: &str) -> String {
    let x = format!("v[{}]", quote(key));
    if INHERITED.contains(&key) {
        format!("!({})", present(&x, key))
    } else {
        format!("{x} === undefined")
    }
}

impl Printer<'_> {
    pub(super) fn object(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        let o = &c.object;
        let walks = !o.patterns.is_empty()
            || o.additional.is_some_and(|a| !self.is_any(a))
            || o.names.is_some_and(|n| !self.is_any(n))
            || o.min_properties.is_some()
            || o.max_properties.is_some();
        let any = walks
            || !o.required.is_empty()
            || !o.properties.is_empty()
            || !o.dependent_required.is_empty()
            || !o.dependent_schemas.is_empty()
            || (self.ev && o.additional.is_some());
        if !any || !leaf::admits(c.types, Types::OBJECT) {
            return;
        }
        let guarded = guard(c.types, Types::OBJECT, "isObject(v)", code);
        for k in &o.required {
            let message = format!("missing property `{k}`");
            code.line(&format!(
                "if ({}) return {}",
                absent(k),
                Seg::Here.fail(&message)
            ));
        }
        for p in &o.properties {
            self.property(p, keeps, code);
        }
        for (k, needs) in &o.dependent_required {
            for n in needs {
                let message = format!("property `{n}` is required when `{k}` is present");
                let cond = format!("{} && {}", holds(k), absent(n));
                code.line(&format!("if ({cond}) return {}", Seg::Here.fail(&message)));
            }
        }
        for (k, id) in &o.dependent_schemas {
            code.open(&format!("if ({}) {{", holds(k)));
            self.apply(*id, keeps, code);
            code.close("}");
        }
        if walks {
            self.walk(c, keeps, code);
        }
        if self.ev && o.additional.is_some() {
            code.line("h.all = true");
        }
        if guarded {
            code.close("}");
        }
    }

    fn property(&mut self, p: &Prop, keeps: bool, code: &mut Code) {
        let lenient = p.lenient.on_error.is_some() || p.lenient.on_null.is_some();
        let key = quote(&p.key);
        if !lenient && self.is_any(p.schema) {
            if self.ev {
                let cond = holds(&p.key);
                code.line(&format!("if ({cond}) h.props.add({key})"));
            }
            return;
        }
        let x = self.fresh("x");
        code.line(&format!("const {x} = v[{key}]"));
        code.open(&format!("if ({}) {{", present(&x, &p.key)));
        if self.ev {
            code.line(&format!("h.props.add({key})"));
        }
        if let Some(lit) = &p.lenient.on_null {
            code.open(&format!("if ({x} === null) {{"));
            code.line(&format!(
                "o = put(o, v, {key}, {}) // x-deserialize-default-on-null",
                lit.text
            ));
            code.close("} else {");
            code.depth += 1;
        }
        if let Some(fallback) = &p.lenient.on_error {
            let r = self.fresh("r");
            code.line(&format!("const {r} = {}({x})", self.callee(p.schema)));
            let instead = match fallback {
                Fallback::Drop => format!("drop(o, v, {key})"),
                Fallback::Value(lit) => format!("put(o, v, {key}, {})", lit.text),
            };
            code.line(&format!(
                "if ({r} instanceof Fail) o = {instead} // x-deserialize-default-on-error"
            ));
            code.line(&format!("else if ({r} !== {x}) o = put(o, v, {key}, {r})"));
        } else {
            let place = Place {
                seg: Seg::Key(&p.key),
                set: &format!("put(o, v, {key}, "),
                never: &format!("property `{}` is not allowed", p.key),
            };
            self.value(p.schema, &x, &place, keeps, code);
        }
        if p.lenient.on_null.is_some() {
            code.close("}");
        }
        code.close("}");
    }

    /// Checks `x` against `id`; where the schema changes it and the value is kept, the change is
    /// recorded in `o` by `place.set`, a call the decoded value ends.
    pub(super) fn value(
        &mut self,
        id: Id,
        x: &str,
        place: &Place<'_>,
        keeps: bool,
        code: &mut Code,
    ) {
        if keeps && self.changes(id) {
            let r = self.fresh("r");
            code.line(&format!("const {r} = {}({x})", self.callee(id)));
            code.line(&format!(
                "if ({r} instanceof Fail) return {}",
                place.seg.up(&r)
            ));
            code.line(&format!("if ({r} !== {x}) o = {}{r})", place.set));
        } else {
            self.check(id, x, place.seg, place.never, code);
        }
    }

    /// The loop over the object's own keys.
    fn walk(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        let o = &c.object;
        if let Some(n) = &o.min_properties {
            let message = format!("expected at least {n} properties");
            code.line(&format!(
                "if (keys(v).length < {n}) return {}",
                Seg::Here.fail(&message)
            ));
        }
        if let Some(n) = &o.max_properties {
            let message = format!("expected at most {n} properties");
            code.line(&format!(
                "if (keys(v).length > {n}) return {}",
                Seg::Here.fail(&message)
            ));
        }
        let additional = o.additional.filter(|&a| !self.is_any(a));
        let names = o.names.filter(|&n| !self.is_any(n));
        if o.patterns.is_empty() && additional.is_none() && names.is_none() {
            return;
        }
        code.open("for (const k of keys(v)) {");
        if let Some(n) = names {
            self.name(n, code);
        }
        if !o.patterns.is_empty() || additional.is_some() {
            code.line("const x = v[k]");
        }
        if additional.is_some() {
            code.line(&format!("let seen = {}", self.known(o)));
        }
        for (pattern, id) in &o.patterns {
            let p = self.consts.pattern(pattern);
            code.open(&format!("if ({p}.test(k)) {{"));
            if additional.is_some() {
                code.line("seen = true");
            }
            if self.ev {
                code.line("h.props.add(k)");
            }
            self.value(*id, "x", &KEY, keeps, code);
            code.close("}");
        }
        if let Some(a) = additional {
            code.open("if (!seen) {");
            self.value(a, "x", &KEY, keeps, code);
            code.close("}");
        }
        code.close("}");
    }

    /// Checks the name `k` against `propertyNames`' schema `id`; a leaf's tests are printed by
    /// [`leaf::name_tests`], without the `type` test no name can fail.
    fn name(&mut self, id: Id, code: &mut Code) {
        let compiled = self.compiled;
        let seg = Seg::Var("k");
        match compiled.node(self.target(id)).map(|n| &n.body) {
            Some(Body::Checks(c)) if leaf::is_leaf(c) => {
                for t in leaf::name_tests(c, "k", &mut self.consts) {
                    code.line(&format!("if ({}) return {}", t.cond, seg.fail(&t.message)));
                }
            }
            Some(_) | None => self.check(id, "k", seg, "no property name is allowed here", code),
        }
    }

    /// The condition that `k` is a property `properties` names.
    fn known(&mut self, o: &Object) -> String {
        let names: Vec<String> = o.properties.iter().map(|p| quote(&p.key)).collect();
        match names.len() {
            0 => String::from("false"),
            1..=8 => names
                .iter()
                .map(|n| format!("k === {n}"))
                .collect::<Vec<_>>()
                .join(" || "),
            _ => {
                let lits: Vec<Lit> = o
                    .properties
                    .iter()
                    .map(|p| Lit {
                        text: quote(&p.key),
                        compound: false,
                        string: Some(p.key.clone()),
                    })
                    .collect();
                format!("{}.has(k)", self.consts.values(&lits, true))
            }
        }
    }
}
