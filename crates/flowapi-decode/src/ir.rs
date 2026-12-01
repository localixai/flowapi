//! What a decoder checks, compiled from the schemas: one [`Node`] per schema reached, its checks
//! grouped by the kind of value they apply to, and an [`Id`] for each schema it holds. Nothing
//! here knows a keyword's spelling or TypeScript's: the compiler fills it, the printer prints it.

/// A compiled schema: an index into [`Compiled::nodes`](crate::compile::Compiled).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Id(u32);

impl Id {
    /// The node at `index`; `None` past `u32::MAX` nodes.
    pub(crate) fn new(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self)
    }

    /// Its index.
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// One schema.
#[derive(Debug)]
pub(crate) struct Node {
    /// Its JSON Pointer in its document, for the comment above its function.
    pub(crate) pointer: String,
    /// The schema resource it is in (its base URI's index): the dynamic scope `$dynamicRef`
    /// looks through is made of these.
    pub(crate) resource: u32,
    /// How many other schemas were merged into this one (`reduce`), named in that comment.
    pub(crate) copies: u32,
    /// What it accepts.
    pub(crate) body: Body,
}

/// What a schema accepts.
#[derive(Debug)]
pub(crate) enum Body {
    /// Every value: `true`, `{}`, or a schema of annotations only.
    Any,
    /// No value: `false`.
    Never,
    /// The values its checks all pass.
    Checks(Box<Checks>),
}

/// The JSON types `type` names, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Types(u8);

impl Types {
    pub(crate) const NULL: Self = Self(1);
    pub(crate) const BOOLEAN: Self = Self(2);
    pub(crate) const OBJECT: Self = Self(4);
    pub(crate) const ARRAY: Self = Self(8);
    pub(crate) const NUMBER: Self = Self(16);
    pub(crate) const INTEGER: Self = Self(32);
    pub(crate) const STRING: Self = Self(64);

    /// The type a name names; `None` for a name JSON Schema does not define.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "null" => Self::NULL,
            "boolean" => Self::BOOLEAN,
            "object" => Self::OBJECT,
            "array" => Self::ARRAY,
            "number" => Self::NUMBER,
            "integer" => Self::INTEGER,
            "string" => Self::STRING,
            _ => return None,
        })
    }

    /// Both sets.
    #[must_use]
    pub(crate) fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every type of `other` is in this set.
    pub(crate) fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The set as bits, for a key that compares schemas (`reduce`).
    pub(crate) fn bits(self) -> u8 {
        self.0
    }

    /// Whether the set is exactly `other`.
    pub(crate) fn only(self, other: Self) -> bool {
        self.0 == other.0
    }
}

/// A JSON value written in a schema, as a JavaScript literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lit {
    /// The literal: a JSON text JavaScript reads as the same value.
    pub(crate) text: String,
    /// Whether it is an array or an object, compared by structure rather than by `===`.
    pub(crate) compound: bool,
    /// Its text when it is a string, for a discriminating property.
    pub(crate) string: Option<String>,
}

/// A bound on a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    Minimum,
    ExclusiveMinimum,
    Maximum,
    ExclusiveMaximum,
    MultipleOf,
}

/// Every check of one schema. A number is kept as the literal written, which JavaScript reads.
#[derive(Debug, Default)]
pub(crate) struct Checks {
    pub(crate) types: Option<Types>,
    pub(crate) constant: Option<Lit>,
    pub(crate) values: Option<Vec<Lit>>,
    pub(crate) numbers: Vec<(Bound, String)>,
    pub(crate) min_length: Option<String>,
    pub(crate) max_length: Option<String>,
    pub(crate) patterns: Vec<String>,
    pub(crate) array: Array,
    pub(crate) object: Object,
    /// `allOf`'s schemas and the `$ref`'s target: each must pass.
    pub(crate) all: Vec<Id>,
    pub(crate) any: Option<Vec<Id>>,
    pub(crate) one: Option<Vec<Id>>,
    pub(crate) not: Option<Id>,
    pub(crate) when: Option<When>,
    /// `$dynamicRef`s whose target is a `$dynamicAnchor`: resolved through the dynamic scope.
    pub(crate) dynamic: Vec<Dynamic>,
    /// `unevaluatedProperties`: the properties no other keyword of this schema (or of a schema
    /// applied in place to the same value, and passing) evaluated.
    pub(crate) unevaluated_properties: Option<Id>,
    /// `unevaluatedItems`, the same for items.
    pub(crate) unevaluated_items: Option<Id>,
}

impl Checks {
    /// Whether no check is set: the schema accepts every value.
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty() && self.only_all()
    }

    /// The one schema this one only refers to (`$ref`, or `allOf` of one), when it checks
    /// nothing else: its function is that schema's.
    pub(crate) fn alias(&self) -> Option<Id> {
        match self.all.as_slice() {
            [one] if self.only_all() => Some(*one),
            _ => None,
        }
    }

    /// Whether every check but `all` is unset.
    fn only_all(&self) -> bool {
        let a = &self.array;
        let o = &self.object;
        let array = a.prefix.is_empty()
            && a.items.is_none()
            && a.contains.is_none()
            && a.min_items.is_none()
            && a.max_items.is_none()
            && !a.unique;
        let object = o.properties.is_empty()
            && o.patterns.is_empty()
            && o.additional.is_none()
            && o.names.is_none()
            && o.required.is_empty()
            && o.dependent_required.is_empty()
            && o.dependent_schemas.is_empty()
            && o.min_properties.is_none()
            && o.max_properties.is_none();
        let value = self.types.is_none()
            && self.constant.is_none()
            && self.values.is_none()
            && self.numbers.is_empty()
            && self.min_length.is_none()
            && self.max_length.is_none()
            && self.patterns.is_empty();
        let applied =
            self.any.is_none() && self.one.is_none() && self.not.is_none() && self.when.is_none();
        let unevaluated = self.dynamic.is_empty()
            && self.unevaluated_properties.is_none()
            && self.unevaluated_items.is_none();
        array && object && value && applied && unevaluated
    }
}

/// A `$dynamicRef` to a `$dynamicAnchor`.
#[derive(Debug)]
pub(crate) struct Dynamic {
    /// The anchor's name.
    pub(crate) name: String,
    /// The schema it reaches when no resource of the dynamic scope has the anchor.
    pub(crate) own: Id,
}

/// `if`, `then` and `else`.
#[derive(Debug)]
pub(crate) struct When {
    pub(crate) test: Id,
    pub(crate) then: Option<Id>,
    pub(crate) otherwise: Option<Id>,
}

/// The checks that apply to an array.
#[derive(Debug, Default)]
pub(crate) struct Array {
    pub(crate) prefix: Vec<Id>,
    pub(crate) items: Option<Id>,
    /// `x-deserialize-skip-invalid-items` on this schema: an item `items` refuses is dropped.
    pub(crate) skip_invalid: bool,
    pub(crate) contains: Option<Contains>,
    pub(crate) min_items: Option<String>,
    pub(crate) max_items: Option<String>,
    pub(crate) unique: bool,
}

/// `contains` with its bounds.
#[derive(Debug)]
pub(crate) struct Contains {
    pub(crate) schema: Id,
    pub(crate) min: Option<String>,
    pub(crate) max: Option<String>,
}

/// The checks that apply to an object.
#[derive(Debug, Default)]
pub(crate) struct Object {
    pub(crate) properties: Vec<Prop>,
    pub(crate) patterns: Vec<(String, Id)>,
    pub(crate) additional: Option<Id>,
    pub(crate) names: Option<Id>,
    pub(crate) required: Vec<String>,
    pub(crate) dependent_required: Vec<(String, Vec<String>)>,
    pub(crate) dependent_schemas: Vec<(String, Id)>,
    pub(crate) min_properties: Option<String>,
    pub(crate) max_properties: Option<String>,
}

/// A property `properties` names.
#[derive(Debug)]
pub(crate) struct Prop {
    pub(crate) key: String,
    pub(crate) schema: Id,
    /// What the protocol's tolerance rules make of a value its schema refuses, or of `null`.
    pub(crate) lenient: Lenient,
}

/// A property's tolerance, from the rules on its schema ([`crate::tolerance`]).
#[derive(Debug, Default)]
pub(crate) struct Lenient {
    /// `x-deserialize-default-on-error`: what a refused value is read as.
    pub(crate) on_error: Option<Fallback>,
    /// `x-deserialize-default-on-null`: what `null` is read as.
    pub(crate) on_null: Option<Lit>,
}

/// What a property is read as in place of its value.
#[derive(Debug)]
pub(crate) enum Fallback {
    /// Left out: an optional property without a `default`.
    Drop,
    /// This value.
    Value(Lit),
}
