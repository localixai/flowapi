//! What the output defines beside its types ([`Helper`]): the text of each, printed after the types
//! when one of them uses it.

use std::collections::BTreeSet;

/// An item the file defines only when a type uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Helper {
    /// The type of no value.
    Never,
    /// What reads a present field as `Some`.
    Some,
    /// The JSON integer.
    Integer,
    /// What reads a union told apart by a property.
    Tagged,
    /// What gives a member that has a field for the tag its tag again.
    WithField,
    /// What writes a member that has no field for its tag.
    WithTag,
    /// What hands a value to a type that may be an `Option`.
    Here,
    /// What reads an array of a fixed length, for a type with its `Read`.
    Tuples,
    /// What reads a value its type may refuse.
    Soft,
    /// What reads an array without the items its type refuses.
    SoftItems,
    /// What reads a default in a value's place.
    Instead,
}

const NEVER: &str = "\
/// No value: what a schema allows none of. It deserializes nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Never {}

impl Serialize for Never {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match *self {}
    }
}

impl<'de> Deserialize<'de> for Never {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom(\"no value is allowed here\"))
    }
}
";

const NEVER_READ: &str = "\
impl Read for Never {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        Err(held.refused(\"no value\"))
    }
}
";

/// What the output defines beside its types, each printed when a type uses it, in this order.
const HELPERS: &[(Helper, &[&str])] = &[
    (Helper::Never, &[NEVER]),
    (Helper::Some, &[SOME]),
    (Helper::Tagged, &[include_str!("print/tagged.rs")]),
    (Helper::WithField, &[include_str!("print/with_field.rs")]),
    (Helper::WithTag, &[include_str!("print/with_tag.rs")]),
    (Helper::Here, &[include_str!("print/here.rs")]),
    (
        Helper::Integer,
        &[
            include_str!("print/integer.rs"),
            include_str!("print/integer_de.rs"),
        ],
    ),
];

/// The same beside types with their `Read` printed ([`crate::Rust::reader`]).
const READER: &[(Helper, &[&str])] = &[
    (Helper::Never, &[NEVER, NEVER_READ]),
    (Helper::Tuples, &[include_str!("print/reader/tuples.rs")]),
    (Helper::Tagged, &[include_str!("print/reader/tagged.rs")]),
    (Helper::WithTag, &[include_str!("print/with_tag.rs")]),
    (Helper::Soft, &[include_str!("print/reader/soft.rs")]),
    (Helper::SoftItems, &[include_str!("print/reader/items.rs")]),
    (Helper::Instead, &[include_str!("print/reader/instead.rs")]),
    (
        Helper::Integer,
        &[
            include_str!("print/integer.rs"),
            include_str!("print/reader/integer.rs"),
        ],
    ),
];

/// What every type with its `Read` printed is read by.
const READ: &[&str] = &[
    include_str!("print/reader/held.rs"),
    include_str!("print/reader/std.rs"),
];

/// A file printed into the output without the `//!` lines it opens with, which say what the
/// file is here: in the output they would be inner doc comments where none may be.
pub(crate) fn printed(text: &str) -> &str {
    let mut rest = text;
    while let Some(line) = rest.strip_prefix("//!") {
        rest = line.split_once('\n').map_or("", |(_, after)| after);
    }
    rest.trim_start_matches('\n')
}

const SOME: &str = "\
/// A present field read as `Some`, `null` among its values: absent stays `None`.
fn deserialize_some<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
";

/// The helpers used, in a fixed order.
pub(crate) fn print(used: &BTreeSet<Helper>, reader: bool, out: &mut String) {
    let (always, table) = if reader {
        (READ, READER)
    } else {
        (&[][..], HELPERS)
    };
    let used = table.iter().filter(|(helper, _)| used.contains(helper));
    for text in always.iter().chain(used.flat_map(|(_, texts)| *texts)) {
        out.push('\n');
        out.push_str(printed(text));
    }
}
