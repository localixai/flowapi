//! One keyword read into a schema's [`Checks`], by its [`Role`]. A value of the wrong shape is an
//! error naming the keyword: the schema is invalid, and a decoder that guessed would not be exact.

use super::Compiler;
use super::literal::literal;
use super::role::{List, Map, One, Role, Size, role};
use crate::ir::{Checks, Contains, Prop, Types, When};
use flowapi::id::NodeId;
use flowapi::json::{Tree, Value};
use flowapi::schema::{Keyword, Resource};

impl Compiler<'_, '_> {
    /// Reads `keyword`, whose value is `value`, into `checks`.
    pub(super) fn keyword(
        &mut self,
        tree: &Tree<'_>,
        scope: &Resource,
        key: &str,
        keyword: Keyword,
        value: NodeId,
        checks: &mut Checks,
    ) {
        match role(keyword) {
            Role::Annotation | Role::Partner => {}
            Role::DynamicRef => match tree.as_str(value) {
                Some(r) => self.dynamic_ref(scope, &r, value, checks),
                None => self.shape(scope, value, key, "a string"),
            },
            Role::Type => checks.types = self.types(tree, scope, value),
            Role::Enum => match tree.value(value) {
                Value::Array(_) => {
                    let values = tree.items(value).iter().map(|&n| literal(tree, n));
                    checks.values = Some(values.collect());
                }
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Object(_) => self.shape(scope, value, key, "an array"),
            },
            Role::Const => checks.constant = Some(literal(tree, value)),
            Role::Pattern => match tree.as_str(value) {
                Some(p) => {
                    self.regex(scope, value, &p);
                    checks.patterns.push(p.into_owned());
                }
                None => self.shape(scope, value, key, "a string"),
            },
            Role::UniqueItems => checks.array.unique = tree.as_bool(value) == Some(true),
            Role::Required => checks.object.required = self.strings(tree, scope, value, key),
            Role::DependentRequired => {
                for m in tree.members(value) {
                    let name = tree
                        .string(m.key)
                        .map(|k| k.into_owned())
                        .unwrap_or_default();
                    let list = self.strings(tree, scope, m.value, key);
                    checks.object.dependent_required.push((name, list));
                }
            }
            Role::Bound(bound) => {
                if let Some(n) = self.number(tree, scope, value, key) {
                    checks.numbers.push((bound, n));
                }
            }
            Role::Size(size) => self.size(tree, scope, value, key, size, checks),
            Role::Ref => match tree.as_str(value) {
                Some(r) => checks.all.extend(self.resolve(scope, &r, value)),
                None => self.shape(scope, value, key, "a string"),
            },
            Role::List(list) => self.list(tree, scope, value, key, list, checks),
            Role::One(one) => self.one(tree, scope, value, one, checks),
            Role::Map(map) => self.map(tree, scope, value, map, checks),
        }
    }

    fn types(&mut self, tree: &Tree<'_>, scope: &Resource, value: NodeId) -> Option<Types> {
        let names: Vec<NodeId> = match tree.value(value) {
            Value::Array(_) => tree.items(value).to_vec(),
            Value::String(_) => vec![value],
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {
                self.shape(scope, value, "type", "a string or an array of strings");
                return None;
            }
        };
        let mut types = Types::default();
        for n in names {
            match tree.as_str(n).and_then(|s| Types::named(&s)) {
                Some(t) => types = types.with(t),
                None => self.shape(scope, n, "type", "one of JSON Schema's seven type names"),
            }
        }
        Some(types)
    }

    fn strings(&mut self, tree: &Tree<'_>, scope: &Resource, v: NodeId, key: &str) -> Vec<String> {
        let list: Vec<String> = tree
            .items(v)
            .iter()
            .filter_map(|&n| tree.as_str(n).map(|s| s.into_owned()))
            .collect();
        let all = matches!(tree.value(v), Value::Array(_)) && list.len() == tree.items(v).len();
        if !all {
            self.shape(scope, v, key, "an array of strings");
        }
        list
    }

    fn number(
        &mut self,
        tree: &Tree<'_>,
        scope: &Resource,
        v: NodeId,
        key: &str,
    ) -> Option<String> {
        match tree.value(v) {
            Value::Number(span) => Some(tree.raw(span).to_owned()),
            Value::Null
            | Value::Bool(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => {
                self.shape(scope, v, key, "a number");
                None
            }
        }
    }

    fn size(
        &mut self,
        tree: &Tree<'_>,
        scope: &Resource,
        v: NodeId,
        key: &str,
        size: Size,
        c: &mut Checks,
    ) {
        let n = self.number(tree, scope, v, key);
        let slot = match size {
            Size::MinLength => &mut c.min_length,
            Size::MaxLength => &mut c.max_length,
            Size::MinItems => &mut c.array.min_items,
            Size::MaxItems => &mut c.array.max_items,
            Size::MinProperties => &mut c.object.min_properties,
            Size::MaxProperties => &mut c.object.max_properties,
        };
        *slot = n;
    }

    fn list(
        &mut self,
        tree: &Tree<'_>,
        scope: &Resource,
        v: NodeId,
        key: &str,
        list: List,
        c: &mut Checks,
    ) {
        let is_array = matches!(tree.value(v), Value::Array(_));
        if !is_array || tree.items(v).is_empty() {
            self.shape(scope, v, key, "a non-empty array of schemas");
            return;
        }
        let ids: Vec<_> = tree
            .items(v)
            .iter()
            .filter_map(|&n| self.child(scope, n))
            .collect();
        match list {
            List::AllOf => c.all.extend(ids),
            List::AnyOf => c.any = Some(ids),
            List::OneOf => c.one = Some(ids),
            List::PrefixItems => c.array.prefix = ids,
        }
    }

    fn one(&mut self, tree: &Tree<'_>, scope: &Resource, v: NodeId, one: One, c: &mut Checks) {
        let Some(id) = self.child(scope, v) else {
            return;
        };
        let partner = |key: &str| tree.get(scope.node, key);
        match one {
            One::Not => c.not = Some(id),
            One::If => {
                let then = partner("then").and_then(|n| self.child(scope, n));
                let otherwise = partner("else").and_then(|n| self.child(scope, n));
                c.when = Some(When {
                    test: id,
                    then,
                    otherwise,
                });
            }
            One::Items => {
                c.array.items = Some(id);
                c.array.skip_invalid = self.skips_invalid_items(scope);
            }
            One::Contains => {
                let min =
                    partner("minContains").and_then(|n| self.number(tree, scope, n, "minContains"));
                let max =
                    partner("maxContains").and_then(|n| self.number(tree, scope, n, "maxContains"));
                c.array.contains = Some(Contains {
                    schema: id,
                    min,
                    max,
                });
            }
            One::AdditionalProperties => c.object.additional = Some(id),
            One::PropertyNames => c.object.names = Some(id),
            One::UnevaluatedProperties => c.unevaluated_properties = Some(id),
            One::UnevaluatedItems => c.unevaluated_items = Some(id),
        }
    }

    fn map(&mut self, tree: &Tree<'_>, scope: &Resource, v: NodeId, map: Map, c: &mut Checks) {
        for m in tree.members(v) {
            let key = tree
                .string(m.key)
                .map(|k| k.into_owned())
                .unwrap_or_default();
            let Some(id) = self.child(scope, m.value) else {
                continue;
            };
            match map {
                Map::Properties => {
                    let lenient = self.lenient(tree, scope, &key, m.value);
                    c.object.properties.push(Prop {
                        key,
                        schema: id,
                        lenient,
                    });
                }
                Map::PatternProperties => {
                    self.regex(scope, m.value, &key);
                    c.object.patterns.push((key, id));
                }
                Map::DependentSchemas => c.object.dependent_schemas.push((key, id)),
            }
        }
    }

    /// An error where a pattern is not a regular expression the `u` flag reads on every engine the
    /// decoders target (Node.js 20 and later, ECMAScript 2024).
    fn regex(&mut self, scope: &Resource, at: NodeId, pattern: &str) {
        if let Some(why) = super::regex::check(pattern) {
            let message = format!(
                "`{pattern}` is not a regular expression the decoders' engines compile with the `u` flag: {why}"
            );
            self.error(scope.doc, at, "decode.pattern", message);
        }
    }

    /// An error for a keyword whose value is not what JSON Schema 2020-12 says it is.
    fn shape(&mut self, scope: &Resource, at: NodeId, key: &str, expected: &str) {
        let message = format!("`{key}` must be {expected}");
        self.error(scope.doc, at, "decode.schema", message);
    }
}
