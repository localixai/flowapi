//! Doc comments from a schema's title and description. Rustdoc reads them as Markdown and runs
//! an unmarked code block as a Rust test, so a fence without a language is marked `text` and a
//! line is never indented into a code block. A list item's next lines are indented under its
//! marker: Markdown reads them the same either way, and clippy asks for the indent
//! (`doc_lazy_continuation`). A bare `http(s)://` address becomes an autolink, as rustdoc asks
//! (`bare_urls`).

use flowapi::graph::Type;

/// What a doc comment says of a type.
#[derive(Clone, Copy)]
pub(crate) struct Says {
    /// The schema's title and description.
    pub(crate) text: bool,
    /// The keywords the type does not check.
    pub(crate) lossy: bool,
    /// An intersection that was widened.
    pub(crate) widened: bool,
}

/// The lines of a type's documentation.
pub(crate) fn lines(ty: &Type<'_>, says: Says) -> Vec<String> {
    let texts = [ty.title.as_deref(), ty.description.as_deref()];
    let mut out = prose(texts.into_iter().flatten().filter(|_| says.text));
    if says.text && ty.deprecated {
        out.push(String::from("Deprecated."));
    }
    let mut unchecked: Vec<&str> = if says.lossy {
        ty.lossy.iter().map(|k| k.name()).collect()
    } else {
        Vec::new()
    };
    if says.widened {
        unchecked.push("allOf");
    }
    if !unchecked.is_empty() {
        out.push(format!(
            "Not checked by this type: {}.",
            unchecked.join(", ")
        ));
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// Texts written as Markdown, as rustdoc reads it, an empty line between two.
pub(crate) fn prose<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fenced = false;
    for text in texts {
        if !out.is_empty() {
            out.push(String::new());
        }
        let mut item = None;
        for line in text.lines() {
            let was_fenced = fenced;
            let mut line = clean(line, &mut fenced);
            item = if was_fenced || fenced || line.is_empty() || opens_block(&line) {
                None
            } else if let Some(width) = marker(&line) {
                Some(width)
            } else {
                if let Some(width) = item {
                    line.insert_str(0, &" ".repeat(width));
                }
                item
            };
            out.push(line);
        }
    }
    if fenced {
        out.push(String::from("```"));
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// The width of the list marker a line opens with (`- `, `* `, `+ `, `1. `, `1) `), if any.
fn marker(line: &str) -> Option<usize> {
    if ["- ", "* ", "+ "].iter().any(|m| line.starts_with(m)) {
        return Some(2);
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line.get(digits..)?;
    let ordered = (1..10).contains(&digits) && (rest.starts_with(". ") || rest.starts_with(") "));
    ordered.then_some(digits + 2)
}

/// Whether a line starts a block of its own (a heading, a quote, a table row, a rule, HTML),
/// which ends a list item's paragraph rather than continuing it.
fn opens_block(line: &str) -> bool {
    line.starts_with(['#', '>', '|', '<', '=', '_'])
        || (line.starts_with(['-', '*', '+']) && marker(line).is_none())
}

fn clean(line: &str, fenced: &mut bool) -> String {
    // A bare carriage return is an error in a doc comment; other controls are spaces.
    let text: String = line
        .chars()
        .filter(|&c| c != '\r')
        .map(|c| if c.is_control() && c != '\t' { ' ' } else { c })
        .collect();
    let trimmed = text.trim();
    if let Some(info) = trimmed.strip_prefix("```") {
        let opening = !*fenced;
        *fenced = opening;
        return if opening && info.trim().is_empty() {
            String::from("```text")
        } else {
            trimmed.to_owned()
        };
    }
    if *fenced {
        text.trim_end().to_owned()
    } else {
        autolink(trimmed)
    }
}

/// The line with each bare `http://` or `https://` address in `<…>`, its closing punctuation
/// left outside; an address in inline code, in `<…>` or in a link's `(…)` is left as it is.
fn autolink(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut code = false;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        code ^= c == '`';
        let bare = !code
            && (rest.starts_with("https://") || rest.starts_with("http://"))
            && !out.ends_with(['<', '(', '[', '"', '\'']);
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let url = rest
            .get(..end)
            .map(|u| u.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']));
        let after = match url {
            Some(url) if bare => {
                out.push('<');
                out.push_str(url);
                out.push('>');
                rest.get(url.len()..)
            }
            _ => {
                out.push(c);
                rest.get(c.len_utf8()..)
            }
        };
        // Each turn takes at least one character: the loop ends.
        rest = after.unwrap_or_default();
    }
    out
}

/// The lines written as `///` comments, each indented by `indent`.
pub(crate) fn write(out: &mut String, indent: &str, lines: &[String]) {
    for line in lines {
        out.push_str(indent);
        out.push_str("///");
        if !line.is_empty() {
            out.push(' ');
            out.push_str(line);
        }
        out.push('\n');
    }
}
