//! URI references resolved against a base (RFC 3986 §5.2), and split from their fragment. The
//! documents' own URIs and every `$id` are only names: nothing is ever fetched (G5).

/// `reference` resolved against `base`, both as written; the result keeps the reference's
/// fragment, if any.
///
/// Where neither has a scheme, both are paths of files, which the RFC leaves out: `a//b` is `a/b`
/// and `//a/b` is `/a/b`, as whoever reads the files names them.
#[must_use]
pub fn resolve(base: &str, reference: &str) -> String {
    let r = Parts::of(reference);
    if r.scheme.is_some() {
        return r.join(&remove_dots(r.path));
    }
    let b = Parts::of(base);
    let (r, b, clean): (_, _, fn(&str) -> String) = if b.scheme.is_none() {
        (r.of_file(reference), b.of_file(base), file_path)
    } else {
        (r, b, remove_dots)
    };
    let (authority, path, query) = if r.authority.is_some() {
        (r.authority, clean(r.path), r.query)
    } else if r.path.is_empty() {
        (b.authority, b.path.to_owned(), r.query.or(b.query))
    } else if r.path.starts_with('/') {
        (b.authority, clean(r.path), r.query)
    } else {
        (b.authority, clean(&merge(&b, r.path)), r.query)
    };
    Parts {
        scheme: b.scheme,
        authority,
        path: &path,
        query,
        fragment: r.fragment,
    }
    .join(&path)
}

/// A URI split at its fragment: the resource, and the fragment without its `#`.
#[must_use]
pub fn split_fragment(uri: &str) -> (&str, &str) {
    uri.split_once('#').unwrap_or((uri, ""))
}

/// The one name of the resource a URI names, for comparing two spellings of it: without the
/// fragment, percent-decoded (`a%20b.json` is the document `a b.json`), without `.` and `..`
/// (`./api.json` is `api.json`) and, in the path of a file, without a doubled slash
/// (`specs//api.json` is `specs/api.json`).
#[must_use]
pub fn name(uri: &str) -> std::borrow::Cow<'_, str> {
    let resource = decoded(split_fragment(uri).0);
    let parts = Parts::of(&resource);
    let respelled = parts.path.split('/').any(|s| matches!(s, "." | ".."))
        || (parts.scheme.is_none() && resource.contains("//"));
    if respelled {
        std::borrow::Cow::Owned(resolve("", &resource))
    } else {
        resource
    }
}

/// A URI with its percent-escapes decoded; an escape that is not UTF-8 or not two hex digits is kept as written.
#[must_use]
pub fn decoded(uri: &str) -> std::borrow::Cow<'_, str> {
    if !uri.contains('%') {
        return std::borrow::Cow::Borrowed(uri);
    }
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .filter(|h| h.iter().all(u8::is_ascii_hexdigit))
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b, hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_or(std::borrow::Cow::Borrowed(uri), std::borrow::Cow::Owned)
}

struct Parts<'u> {
    scheme: Option<&'u str>,
    authority: Option<&'u str>,
    path: &'u str,
    query: Option<&'u str>,
    fragment: Option<&'u str>,
}

impl<'u> Parts<'u> {
    fn of(uri: &'u str) -> Self {
        let (rest, fragment) = match uri.split_once('#') {
            Some((rest, f)) => (rest, Some(f)),
            None => (uri, None),
        };
        let (rest, query) = match rest.split_once('?') {
            Some((rest, q)) => (rest, Some(q)),
            None => (rest, None),
        };
        let (scheme, rest) = match rest.split_once(':') {
            Some((s, rest)) if is_scheme(s) => (Some(s), rest),
            Some(_) | None => (None, rest),
        };
        let (authority, path) = match rest.strip_prefix("//") {
            Some(after) => {
                let end = after.find('/').unwrap_or(after.len());
                (after.get(..end), after.get(end..).unwrap_or(""))
            }
            None => (None, rest),
        };
        Self {
            scheme,
            authority,
            path,
            query,
            fragment,
        }
    }

    /// These parts of `uri`, which has no scheme, as a file's: what looks like an authority is the
    /// start of its path.
    fn of_file(self, uri: &'u str) -> Self {
        let path = uri.split(['?', '#']).next().unwrap_or_default();
        Self {
            authority: None,
            path,
            ..self
        }
    }

    fn join(&self, path: &str) -> String {
        let mut out = String::new();
        if let Some(s) = self.scheme {
            out.push_str(s);
            out.push(':');
        }
        if let Some(a) = self.authority {
            out.push_str("//");
            out.push_str(a);
        }
        out.push_str(path);
        if let Some(q) = self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

fn is_scheme(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn merge(base: &Parts<'_>, path: &str) -> String {
    if base.authority.is_some() && base.path.is_empty() {
        return format!("/{path}");
    }
    match base.path.rfind('/') {
        Some(i) => format!("{}{path}", base.path.get(..=i).unwrap_or("")),
        None => path.to_owned(),
    }
}

/// [`remove_dots`] in the path of a file, where an empty segment is no folder: it goes first, or a
/// `..` would cancel it and not the name before it.
fn file_path(path: &str) -> String {
    let mut single = String::with_capacity(path.len());
    for c in path.chars() {
        if c != '/' || !single.ends_with('/') {
            single.push(c);
        }
    }
    remove_dots(&single)
}

/// RFC 3986 §5.2.4; in a path that is not absolute, which the RFC leaves out, a `..` with no name
/// before it to cancel stays, as in the path of a file above the current folder.
fn remove_dots(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let absolute = path.starts_with('/');
    let segments: Vec<&str> = path.split('/').collect();
    let last = segments.len().saturating_sub(1);
    for (i, segment) in segments.iter().enumerate() {
        match *segment {
            "." => {
                if i == last {
                    out.push("");
                }
            }
            ".." => {
                if !absolute && out.last().is_none_or(|s| *s == "..") {
                    out.push("..");
                } else if out.len() > usize::from(absolute) {
                    out.pop();
                }
                if i == last {
                    out.push("");
                }
            }
            other => out.push(other),
        }
    }
    let joined = out.join("/");
    if absolute && !joined.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}
