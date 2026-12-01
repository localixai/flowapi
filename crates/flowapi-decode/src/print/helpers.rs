//! The runtime's declarations a module uses, and only those, so that a consumer compiling with
//! `noUnusedLocals` accepts the module. `runtime.ts` is a list of declarations separated by blank
//! lines (none inside one); each is kept when the printed code or a kept declaration names it.
//! A name counts where it is called (`name(`), or for a class or a type and the scope, wherever it
//! is written outside a comment, never after a `.` or inside a word.

use super::RUNTIME;

/// The runtime's declarations `code` needs, in the runtime's order.
pub(crate) fn runtime(code: &str) -> String {
    let chunks: Vec<(&str, &str)> = RUNTIME
        .split("\n\n")
        .filter(|c| !c.trim().is_empty())
        .map(|c| (declared(c), c))
        .collect();
    let code = without_comments(code);
    let mut kept = vec![false; chunks.len()];
    let mut stack: Vec<usize> = (0..chunks.len())
        .filter(|&i| chunks.get(i).is_some_and(|(n, _)| uses(&code, n)))
        .collect();
    while let Some(i) = stack.pop() {
        let Some(slot) = kept.get_mut(i) else {
            continue;
        };
        if *slot {
            continue;
        }
        *slot = true;
        let Some((own, text)) = chunks.get(i) else {
            continue;
        };
        let body = without_comments(text);
        for (j, (name, _)) in chunks.iter().enumerate() {
            if name != own && uses(&body, name) {
                stack.push(j);
            }
        }
    }
    let mut out = String::new();
    for ((_, text), keep) in chunks.iter().zip(&kept) {
        if *keep {
            out.push_str(text.trim_matches('\n'));
            out.push_str("\n\n");
        }
    }
    out
}

/// The name a declaration declares.
fn declared(chunk: &str) -> &str {
    for line in chunk.lines() {
        for word in ["class ", "type ", "const ", "function "] {
            if let Some(rest) = line.strip_prefix(word) {
                let end = rest.find(|c: char| !is_ident(c)).unwrap_or(rest.len());
                return rest.get(..end).unwrap_or("");
            }
        }
    }
    ""
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// The text without its comment lines (`/** … */` blocks and `//` lines).
fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|l| {
            let t = l.trim_start();
            !(t.starts_with("/**")
                || t.starts_with("* ")
                || t == "*"
                || t.starts_with("*/")
                || t.starts_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` names `name` as code: called, or (a class, a type, the scope) written.
fn uses(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let bare = name.starts_with(|c: char| c.is_ascii_uppercase()) || name == "scope";
    let mut from = 0;
    while let Some(at) = text.get(from..).and_then(|t| t.find(name)) {
        let start = from + at;
        let end = start + name.len();
        from = end;
        let before = text.get(..start).and_then(|t| t.chars().next_back());
        let after = text.get(end..).and_then(|t| t.chars().next());
        let starts = before.is_none_or(|c| !is_ident(c) && c != '.' && c != '"' && c != '\'');
        let ends = after.is_none_or(|c| !is_ident(c));
        if starts && ends && (bare || matches!(after, Some('(' | '<'))) {
            return true;
        }
    }
    false
}
