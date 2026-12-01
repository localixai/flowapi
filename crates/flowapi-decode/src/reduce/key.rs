//! A schema written as a key that two schemas share exactly when their checks are equal and the
//! schemas they hold are in the same classes: every check in a fixed order, each string with its
//! length before it and each list with its count, so no two different schemas write the same key.
//! Written by hand rather than derived, which keeps the WebAssembly module small.

use crate::ir::{Body, Bound, Checks, Fallback, Id, Lit};
use std::fmt::Write as _;

/// The key of `body`, each schema it holds written as its class in `class`.
pub(super) fn key(body: &Body, class: &[u32]) -> String {
    let mut k = Key {
        out: String::new(),
        class,
    };
    match body {
        Body::Any => k.out.push('A'),
        Body::Never => k.out.push('N'),
        Body::Checks(c) => k.checks(c),
    }
    k.out
}

struct Key<'a> {
    out: String,
    class: &'a [u32],
}

impl Key<'_> {
    fn checks(&mut self, c: &Checks) {
        self.out.push('C');
        let _ = write!(
            self.out,
            "t{}",
            c.types.map_or(0, |t| u16::from(t.bits()) + 1)
        );
        self.opt_lit(c.constant.as_ref());
        match &c.values {
            Some(values) => self.lits(values),
            None => self.out.push('-'),
        }
        let _ = write!(self.out, "[{}", c.numbers.len());
        for (bound, n) in &c.numbers {
            self.out.push(match bound {
                Bound::Minimum => 'm',
                Bound::ExclusiveMinimum => 'n',
                Bound::Maximum => 'M',
                Bound::ExclusiveMaximum => 'N',
                Bound::MultipleOf => 'x',
            });
            self.text(n);
        }
        self.opt_text(c.min_length.as_deref());
        self.opt_text(c.max_length.as_deref());
        self.texts(&c.patterns);
        self.array(c);
        self.object(c);
        self.ids(&c.all);
        self.opt_ids(c.any.as_deref());
        self.opt_ids(c.one.as_deref());
        self.opt_id(c.not);
        match &c.when {
            Some(w) => {
                self.id(w.test);
                self.opt_id(w.then);
                self.opt_id(w.otherwise);
            }
            None => self.out.push('-'),
        }
        let _ = write!(self.out, "[{}", c.dynamic.len());
        for d in &c.dynamic {
            self.text(&d.name);
            self.id(d.own);
        }
        self.opt_id(c.unevaluated_properties);
        self.opt_id(c.unevaluated_items);
    }

    fn array(&mut self, c: &Checks) {
        let a = &c.array;
        self.ids(&a.prefix);
        self.opt_id(a.items);
        self.out.push(if a.skip_invalid { 's' } else { '-' });
        match &a.contains {
            Some(x) => {
                self.id(x.schema);
                self.opt_text(x.min.as_deref());
                self.opt_text(x.max.as_deref());
            }
            None => self.out.push('-'),
        }
        self.opt_text(a.min_items.as_deref());
        self.opt_text(a.max_items.as_deref());
        self.out.push(if a.unique { 'u' } else { '-' });
    }

    fn object(&mut self, c: &Checks) {
        let o = &c.object;
        let _ = write!(self.out, "[{}", o.properties.len());
        for p in &o.properties {
            self.text(&p.key);
            self.id(p.schema);
            match &p.lenient.on_error {
                Some(Fallback::Drop) => self.out.push('d'),
                Some(Fallback::Value(lit)) => self.lit(lit),
                None => self.out.push('-'),
            }
            self.opt_lit(p.lenient.on_null.as_ref());
        }
        let _ = write!(self.out, "[{}", o.patterns.len());
        for (pattern, id) in &o.patterns {
            self.text(pattern);
            self.id(*id);
        }
        self.opt_id(o.additional);
        self.opt_id(o.names);
        self.texts(&o.required);
        let _ = write!(self.out, "[{}", o.dependent_required.len());
        for (name, needs) in &o.dependent_required {
            self.text(name);
            self.texts(needs);
        }
        let _ = write!(self.out, "[{}", o.dependent_schemas.len());
        for (name, id) in &o.dependent_schemas {
            self.text(name);
            self.id(*id);
        }
        self.opt_text(o.min_properties.as_deref());
        self.opt_text(o.max_properties.as_deref());
    }

    fn text(&mut self, s: &str) {
        let _ = write!(self.out, "'{}:{s}", s.len());
    }

    fn opt_text(&mut self, s: Option<&str>) {
        match s {
            Some(s) => self.text(s),
            None => self.out.push('-'),
        }
    }

    fn texts(&mut self, list: &[String]) {
        let _ = write!(self.out, "[{}", list.len());
        list.iter().for_each(|s| self.text(s));
    }

    /// A literal: its text, which its other fields are read from, and those too.
    fn lit(&mut self, lit: &Lit) {
        self.out.push(if lit.compound { 'L' } else { 'l' });
        self.text(&lit.text);
        self.opt_text(lit.string.as_deref());
    }

    fn opt_lit(&mut self, lit: Option<&Lit>) {
        match lit {
            Some(lit) => self.lit(lit),
            None => self.out.push('-'),
        }
    }

    fn lits(&mut self, list: &[Lit]) {
        let _ = write!(self.out, "[{}", list.len());
        list.iter().for_each(|l| self.lit(l));
    }

    fn id(&mut self, id: Id) {
        let class = self.class.get(id.index()).copied().unwrap_or(u32::MAX);
        let _ = write!(self.out, "#{class}");
    }

    fn opt_id(&mut self, id: Option<Id>) {
        match id {
            Some(id) => self.id(id),
            None => self.out.push('-'),
        }
    }

    fn ids(&mut self, list: &[Id]) {
        let _ = write!(self.out, "[{}", list.len());
        list.iter().for_each(|&id| self.id(id));
    }

    fn opt_ids(&mut self, list: Option<&[Id]>) {
        match list {
            Some(list) => self.ids(list),
            None => self.out.push('-'),
        }
    }
}
