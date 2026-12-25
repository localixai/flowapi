//! The checks of a schema on a value itself, not on what it holds (`type`, `const`, `enum`, the
//! bounds of a number and a string, `pattern`), each printed as a condition that is true when the
//! value fails it, with the message of the refusal. A schema of these alone is a leaf: its tests
//! are printed where its value is read, with no call.

use super::Consts;
use crate::ir::{Bound, Checks, Lit, Types};

/// A failing condition and its message.
pub(super) struct Test {
    pub(super) cond: String,
    pub(super) message: String,
}

/// Whether a schema checks only the value itself.
pub(crate) fn is_leaf(c: &Checks) -> bool {
    let a = &c.array;
    let o = &c.object;
    a.prefix.is_empty()
        && a.items.is_none()
        && a.contains.is_none()
        && a.min_items.is_none()
        && a.max_items.is_none()
        && !a.unique
        && o.properties.is_empty()
        && o.patterns.is_empty()
        && o.additional.is_none()
        && o.names.is_none()
        && o.required.is_empty()
        && o.dependent_required.is_empty()
        && o.dependent_schemas.is_empty()
        && o.min_properties.is_none()
        && o.max_properties.is_none()
        && c.all.is_empty()
        && c.any.is_none()
        && c.one.is_none()
        && c.not.is_none()
        && c.when.is_none()
        && c.dynamic.is_empty()
        && c.unevaluated_properties.is_none()
        && c.unevaluated_items.is_none()
}

/// The condition that a value `x` is of one of `types`.
pub(super) fn of_types(types: Types, x: &str) -> String {
    let mut parts = Vec::new();
    if types.has(Types::NULL) {
        parts.push(format!("{x} === null"));
    }
    if types.has(Types::BOOLEAN) {
        parts.push(format!("typeof {x} === 'boolean'"));
    }
    if types.has(Types::OBJECT) {
        parts.push(format!("isObject({x})"));
    }
    if types.has(Types::ARRAY) {
        parts.push(format!("Array.isArray({x})"));
    }
    if types.has(Types::NUMBER) {
        parts.push(format!("typeof {x} === 'number'"));
    } else if types.has(Types::INTEGER) {
        parts.push(format!("typeof {x} === 'number' && Number.isInteger({x})"));
    }
    if types.has(Types::STRING) {
        parts.push(format!("typeof {x} === 'string'"));
    }
    parts.join(" || ")
}

/// The names of `types`, for a message.
fn names(types: Types) -> String {
    let all = [
        (Types::NULL, "null"),
        (Types::BOOLEAN, "boolean"),
        (Types::OBJECT, "object"),
        (Types::ARRAY, "array"),
        (Types::NUMBER, "number"),
        (Types::INTEGER, "integer"),
        (Types::STRING, "string"),
    ];
    let names: Vec<&str> = all
        .iter()
        .filter(|(t, _)| types.has(*t) && !(*t == Types::INTEGER && types.has(Types::NUMBER)))
        .map(|(_, n)| *n)
        .collect();
    names.join(" or ")
}

/// Whether values of `kind` pass a schema whose `type` is `types`.
pub(super) fn admits(types: Option<Types>, kind: Types) -> bool {
    types.is_none_or(|t| t.has(kind) || (kind == Types::NUMBER && t.has(Types::INTEGER)))
}

/// Whether the `type` test, printed first, leaves `x` known to be of `kind` for the compiler.
pub(super) fn narrowed(types: Option<Types>, kind: Types) -> bool {
    types.is_some_and(|t| {
        t.only(kind)
            || (kind == Types::NUMBER
                && (t.only(Types::INTEGER) || t.only(Types::NUMBER.with(Types::INTEGER))))
    })
}

/// The tests of a schema's own checks on `x`, in the order printed.
pub(super) fn tests(c: &Checks, x: &str, consts: &mut Consts) -> Vec<Test> {
    let mut out = Vec::new();
    if let Some(t) = c.types {
        out.push(Test {
            cond: format!("!({})", of_types(t, x)),
            message: format!("expected {}", names(t)),
        });
    }
    if let Some(lit) = &c.constant {
        out.push(Test {
            cond: differs(lit, x, consts),
            message: if lit.compound || lit.text.len() > 60 {
                String::from("expected the value of const")
            } else {
                format!("expected {}", lit.text)
            },
        });
    }
    if let Some(values) = &c.values {
        out.push(one_of(values, x, consts));
    }
    numbers(c, x, &mut out);
    strings(c, x, consts, &mut out);
    out
}

/// The tests of a `propertyNames` schema on a name `x`: those of [`tests`] but the `type` test
/// where `type` admits strings, as it is printed first and a name in a parsed object is always a
/// string, so it could never fail. The rest can, and is kept.
pub(super) fn name_tests(c: &Checks, x: &str, consts: &mut Consts) -> Vec<Test> {
    let mut out = tests(c, x, consts);
    if c.types.is_some_and(|t| t.has(Types::STRING)) && !out.is_empty() {
        out.remove(0);
    }
    out
}

fn differs(lit: &Lit, x: &str, consts: &mut Consts) -> String {
    if lit.compound {
        format!("!equal({x}, {})", consts.literal(lit))
    } else {
        format!("{x} !== {}", lit.text)
    }
}

fn one_of(values: &[Lit], x: &str, consts: &mut Consts) -> Test {
    let short = values.len() <= 6 && values.iter().all(|v| !v.compound && v.text.len() <= 40);
    let message = if short {
        let list: Vec<&str> = values.iter().map(|v| v.text.as_str()).collect();
        format!("expected one of {}", list.join(", "))
    } else {
        String::from("expected one of the values of enum")
    };
    let cond = if values.is_empty() {
        String::from("true")
    } else if values.iter().any(|v| v.compound) {
        format!(
            "!{}.some((e) => equal({x}, e))",
            consts.values(values, false)
        )
    } else if values.len() > 6 {
        format!("!{}.has({x})", consts.values(values, true))
    } else {
        let parts: Vec<String> = values
            .iter()
            .map(|v| format!("{x} === {}", v.text))
            .collect();
        format!("!({})", parts.join(" || "))
    };
    Test { cond, message }
}

fn numbers(c: &Checks, x: &str, out: &mut Vec<Test>) {
    if c.numbers.is_empty() || !admits(c.types, Types::NUMBER) {
        return;
    }
    let guard = if narrowed(c.types, Types::NUMBER) {
        String::new()
    } else {
        format!("typeof {x} === 'number' && ")
    };
    for (bound, n) in &c.numbers {
        let (cond, message) = match bound {
            Bound::Minimum => (format!("{x} < {n}"), format!("expected at least {n}")),
            Bound::ExclusiveMinimum => (format!("{x} <= {n}"), format!("expected more than {n}")),
            Bound::Maximum => (format!("{x} > {n}"), format!("expected at most {n}")),
            Bound::ExclusiveMaximum => (format!("{x} >= {n}"), format!("expected less than {n}")),
            Bound::MultipleOf => (
                format!("!multiple({x}, {n})"),
                format!("expected a multiple of {n}"),
            ),
        };
        out.push(Test {
            cond: format!("{guard}{cond}"),
            message,
        });
    }
}

fn strings(c: &Checks, x: &str, consts: &mut Consts, out: &mut Vec<Test>) {
    if !admits(c.types, Types::STRING) {
        return;
    }
    let guard = if narrowed(c.types, Types::STRING) {
        String::new()
    } else {
        format!("typeof {x} === 'string' && ")
    };
    if let Some(n) = &c.min_length {
        out.push(Test {
            cond: format!("{guard}length({x}) < {n}"),
            message: format!("expected at least {n} characters"),
        });
    }
    if let Some(n) = &c.max_length {
        out.push(Test {
            cond: format!("{guard}{x}.length > {n} && length({x}) > {n}"),
            message: format!("expected at most {n} characters"),
        });
    }
    for p in &c.patterns {
        // A regular expression repeating a group runs out of stack (V8) or answers false
        // (JavaScriptCore) on a string of millions of characters; base64, the one such pattern
        // that carries whole files, is checked by a loop with the same answer.
        let test = if p == BASE64 {
            format!("!base64({x})")
        } else {
            format!("!{}.test({x})", consts.pattern(p))
        };
        out.push(Test {
            cond: format!("{guard}{test}"),
            message: format!("expected a string matching /{p}/"),
        });
    }
}

/// Canonical padded base64 (RFC 4648 section 4, unused bits zero), as schemas write it.
const BASE64: &str =
    "^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$";
