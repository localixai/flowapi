//! flowapi's Rust target: each declaration of a [`Program`] printed as a Rust item with serde
//! derives, in one file, `types.rs`. The generated code needs `serde` (with `derive`) and
//! `serde_json`, nothing else. Every type deserializes every value its schema accepts and
//! serializes it back equal, checked against the official JSON Schema Test Suite
//! (`conformance/suite-rust`).

mod cycles;
mod doc;
mod emit;
mod helpers;
mod ident;
mod item;
mod lenient;
mod objects;
mod print;
mod sdk;
mod shape;
mod union;

pub use lenient::{Instead, Lenient};

/// How this target writes names and doc comments, for what another crate prints beside its types.
pub mod text {
    pub use crate::ident::{Taken as Names, literal, pascal, snake};

    /// `text` on one line, as a name is printed in a comment: no line break in it ends the comment.
    #[must_use]
    pub fn one_line(text: &str) -> String {
        text.replace(char::is_control, " ")
    }

    /// `text` as a doc comment, each line indented by `indent`; nothing for an empty one.
    pub fn doc(out: &mut String, indent: &str, text: &str) {
        crate::doc::write(out, indent, &crate::doc::prose(std::iter::once(text)));
    }
}

use flowapi::lower::Capabilities;
use flowapi::{File, IdentifierRules, Output, Program, Target};

/// The Rust target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rust {
    /// The path of the file written.
    pub path: String,
    /// Whether the SDK follows the types: per operation a function that writes its request and
    /// one that reads its response, sending nothing (`sdk.rs`).
    pub sdk: bool,
    /// Whether what reads a type is printed with it, in place of serde's derive: one piece of code
    /// a type, whoever has the value, for a module that reads a large protocol (`item/reader.rs`).
    pub reader: bool,
    /// The properties a protocol says to read whatever they hold, and as what; read so by a
    /// `reader` alone.
    pub lenient: Vec<Lenient>,
    /// Whether a struct has a `new` of its required properties, the others absent.
    pub constructors: bool,
}

impl Default for Rust {
    fn default() -> Self {
        Self::new("types.rs")
    }
}

impl Rust {
    /// The target writing `path`.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            sdk: false,
            reader: false,
            lenient: Vec::new(),
            constructors: false,
        }
    }

    /// The target with the SDK after the types.
    #[must_use]
    pub fn with_sdk(self) -> Self {
        Self { sdk: true, ..self }
    }

    /// The target printing what reads each type, these properties read as a protocol says.
    #[must_use]
    pub fn with_reader(self, lenient: Vec<Lenient>) -> Self {
        Self {
            reader: true,
            lenient,
            ..self
        }
    }

    /// The names no item may take.
    pub(crate) fn reserved(&self) -> &'static [&'static str] {
        match (self.sdk, self.reader) {
            (true, _) => RESERVED_SDK,
            (false, true) => RESERVED_READER,
            (false, false) => RESERVED,
        }
    }

    /// The target with a `new` for each struct that has properties to leave out.
    #[must_use]
    pub fn with_constructors(self) -> Self {
        Self {
            constructors: true,
            ..self
        }
    }
}

/// The names no item may take, and those the SDK adds: its runtime's module.
macro_rules! reserved {
    ($($name:literal,)*) => {
        /// Names no item may take: Rust's keywords, its primitive types, the prelude's types,
        /// variants and traits the output uses (written with their paths, the traits would fail a
        /// build that denies `unused_qualifications`), the crates it names, and the output's own
        /// helpers.
        pub(crate) const RESERVED: &[&str] = &[$($name,)*];
        /// With the SDK: its runtime's module, `sdk`, too.
        pub(crate) const RESERVED_SDK: &[&str] = &[$($name,)* "sdk"];
        /// With what reads each type printed: what that is made of, too.
        pub(crate) const RESERVED_READER: &[&str] = &[
            $($name,)*
            "Read", "Held", "HeldTo", "HeldItems", "HeldEntries", "Hand", "Handed", "Among",
            "Sized", "FnMut",
        ];
    };
}

reserved! {
    "bool",
    "char",
    "str",
    "f32",
    "f64",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "Option",
    "Some",
    "None",
    "Result",
    "Ok",
    "Err",
    "Box",
    "Vec",
    "String",
    "Default",
    "From",
    "Into",
    "Eq",
    "Ord",
    "PartialOrd",
    "BTreeMap",
    "Serialize",
    "Deserialize",
    "Never",
    "deserialize_some",
    "Integer",
    "IntegerRepr",
    "PAST_U64",
    "LEAST_I64",
    "PAST_I128",
    "LEAST_I128",
    "Tagged",
    "IsTag",
    "TagAmong",
    "WithTag",
    "Tag",
    "Here",
    "Soft",
    "Parts",
    "Key",
    "Items",
    "Kept",
    "soft",
    "soft_items",
    "instead",
    "std",
    "core",
    "alloc",
    "serde",
    "serde_json",
    "as",
    "break",
    "const",
    "continue",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "self",
    "Self",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    "async",
    "await",
    "dyn",
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "macro",
    "override",
    "priv",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    "try",
    "gen",
    "_",
}

impl Target for Rust {
    /// The lowering keeps intersections and unions whatever is asked; this target states a
    /// union as an untagged enum and merges an intersection of objects itself (else it is
    /// `serde_json::Value`, sound).
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            intersections: true,
            unions: true,
        }
    }

    fn identifiers(&self) -> IdentifierRules {
        IdentifierRules {
            reserved: self.reserved(),
        }
    }

    fn emit(&self, program: &Program<'_>) -> Output {
        Output {
            files: vec![File {
                path: self.path.clone(),
                text: print::program(program, self),
            }],
            diagnostics: flowapi::Diagnostics::default(),
        }
    }
}
