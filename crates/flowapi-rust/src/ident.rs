//! Identifiers made Rust's: items and variants in upper camel case, fields in snake case, both
//! kept clear of the language's keywords; a name taken once is numbered the next time.

use flowapi::names::letters::{camel, continues, lower, plain, silent, starts};
use std::collections::BTreeSet;

/// Rust's keywords, strict and reserved, in every edition up to 2024.
pub(crate) const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
];

/// The keywords a raw identifier (`r#type`) cannot spell.
const NOT_RAW: &[&str] = &["crate", "self", "Self", "super"];

/// Names already given in one scope; a name given again is numbered.
#[derive(Clone, Debug, Default)]
pub struct Taken(BTreeSet<String>);

impl Taken {
    /// A scope where `names` are already given.
    #[must_use]
    pub fn of<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        Self(names.into_iter().map(str::to_owned).collect())
    }

    /// `base` if it is free, else `base2`, `base3`, and so on; the one returned is now given.
    pub fn take(&mut self, base: &str) -> String {
        let mut candidate = base.to_owned();
        let mut n = 1;
        while self.0.contains(&candidate) {
            n += 1;
            candidate = format!("{base}{n}");
        }
        self.0.insert(candidate.clone());
        candidate
    }
}

/// The fields' identifiers of a struct whose keys are `names`, in order, and the scope they
/// leave for what follows (`extra`). The SDK reads a field by the same identifiers.
pub(crate) fn fields<'a>(names: impl IntoIterator<Item = &'a str>) -> (Vec<String>, Taken) {
    let mut taken = Taken::default();
    let idents = names.into_iter().map(|n| taken.take(&snake(n))).collect();
    (idents, taken)
}

/// `pet owner`, `pet-owner`, `pet_owner` and `petOwner` are `PetOwner`; what holds no
/// letter or digit, of any alphabet, is `fallback`, and a name that starts with a digit is given
/// `prefix`.
#[must_use]
pub fn pascal(text: &str, fallback: &str, prefix: &str) -> String {
    let out = camel(text);
    match out.chars().next() {
        None => fallback.to_owned(),
        Some(c) if starts(c) => out,
        Some(_) => format!("{prefix}{out}"),
    }
}

/// `petOwner`, `Pet-Owner` and `HTTPServer` are `pet_owner`, `pet_owner` and `http_server`; a
/// keyword is written raw (`r#type`), or with `_` after it where Rust allows no raw form.
#[must_use]
pub fn snake(text: &str) -> String {
    let chars: Vec<char> = text.chars().filter(|&c| !silent(c)).map(plain).collect();
    let mut out = String::with_capacity(text.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if !continues(c) {
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            continue;
        }
        if c.is_uppercase() && i > 0 && !out.is_empty() && !out.ends_with('_') {
            let prev = chars.get(i - 1).copied().unwrap_or(' ');
            let next = chars.get(i + 1).copied().unwrap_or(' ');
            if prev.is_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_uppercase() && next.is_lowercase())
            {
                out.push('_');
            }
        }
        out.push(lower(c));
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        return String::from("field");
    }
    if !out.starts_with(starts) {
        out.insert(0, '_');
    }
    if NOT_RAW.contains(&out.as_str()) {
        out.push('_');
    } else if KEYWORDS.contains(&out.as_str()) {
        out.insert_str(0, "r#");
    }
    out
}

/// Whether serde reads a name as `key` from the identifier it is given, with no `rename`. Of one
/// beyond ASCII rustc tells serde the normal form, which may not be the key's own characters.
pub(crate) fn says(ident: &str, key: &str) -> bool {
    ident.is_ascii() && ident == key
}

/// What rustc's own casing lint is told of an item that names a type as the description does
/// (`foo_bar`): nothing where every one of `names` is in camel case, as the lint reads it. Clippy
/// is told of the `allow` itself, which a strict project denies.
pub(crate) fn cased<'a>(names: impl IntoIterator<Item = &'a str>) -> &'static str {
    let camel = |name: &str| {
        let name = name.trim_matches('_');
        !name.contains('_') && !name.starts_with(char::is_lowercase)
    };
    if names.into_iter().all(camel) {
        ""
    } else {
        "#[allow(non_camel_case_types, clippy::allow_attributes, clippy::allow_attributes_without_reason)]\n"
    }
}

/// A Rust string literal of `text`: `{:?}` writes one, escapes included.
#[must_use]
pub fn literal(text: &str) -> String {
    format!("{text:?}")
}
