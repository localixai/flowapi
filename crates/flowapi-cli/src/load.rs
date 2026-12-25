//! The description and every file its references reach by a relative path, read before the
//! core runs: the core is given JSON text, never a path. A YAML file, the description or one a
//! `$ref` names, is read into JSON first (`source.rs`). The npm package reads them in the same
//! order under the same URIs (`npm/src/node.ts`).

use crate::source::Source;
use flowapi::json::{self, Tree, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Each file (its path as given, then as reached) with its JSON, the description first.
pub(crate) fn all(input: &str) -> Result<Vec<Source>, String> {
    let mut out: Vec<Source> = Vec::new();
    let mut queue: Vec<PathBuf> = vec![PathBuf::from(input)];
    // Each path met, by its one spelling (the description keeps the one given, which its
    // diagnostics name): whether it is a file still to be read. Looked up, never walked (G4).
    let mut unread: HashMap<PathBuf, bool> = HashMap::new();
    while let Some(path) = queue.pop() {
        if unread.insert(normal(&path), false) == Some(false) {
            continue;
        }
        let source = Source::read(&path)?;
        if may_reach(source.json())
            && let Ok(tree) = json::parse(source.json())
        {
            for reference in external_refs(&tree) {
                if !follows(&reference) {
                    continue;
                }
                let (resource, _) = flowapi::uri::split_fragment(&reference);
                // A reference is a URI: `a%20b.yaml` is the file `a b.yaml`.
                let resource = flowapi::uri::decoded(resource);
                let next = normal(
                    &path
                        .parent()
                        .unwrap_or_else(|| Path::new(""))
                        .join(resource.as_ref()),
                );
                let read = unread.entry(next.clone()).or_insert_with(|| next.is_file());
                if *read {
                    queue.push(next);
                }
            }
        }
        out.push(source);
    }
    Ok(out)
}

/// Whether a JSON text may name another file: a `"$ref"` or `"$schema"` key whose value is a
/// reference `all` would follow (not `#…`, not an absolute URI). Without a `\u` escape in the text
/// a key can only be written as itself, and in valid JSON the bytes `"$ref"` are that string and
/// nothing else, so the bytes answer; a text with an escape, or a value with one, is parsed
/// (`external_refs`). A bundled description is then parsed once, by the core, not twice.
fn may_reach(text: &str) -> bool {
    if text.contains("\\u") {
        return true;
    }
    // One pass over the text for both keys: each `$` after a `"` (a byte search, many times
    // faster than one for the two bytes), then what follows it.
    text.match_indices('$').any(|(at, _)| {
        let quoted = at.checked_sub(1).and_then(|i| text.as_bytes().get(i)) == Some(&b'"');
        let rest = text.get(at + 1..).filter(|_| quoted).unwrap_or_default();
        let Some(after) = rest
            .strip_prefix("ref\"")
            .or_else(|| rest.strip_prefix("schema\""))
        else {
            return false;
        };
        let Some(value) = after.trim_start().strip_prefix(':').map(str::trim_start) else {
            return false;
        };
        let Some(value) = value.strip_prefix('"') else {
            return true;
        };
        let value = value.split('"').next().unwrap_or_default();
        value.contains('\\') || follows(value)
    })
}

/// Whether `all` reads the file a reference names: a relative one, not a fragment alone.
fn follows(reference: &str) -> bool {
    let (resource, _) = flowapi::uri::split_fragment(reference);
    !(resource.is_empty() || resource.contains("://") || resource.starts_with("urn:"))
}

/// Every `$ref` of a tree that names another document.
fn external_refs(tree: &Tree<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..tree.len() {
        let Some(node) = flowapi::id::NodeId::new(i) else {
            continue;
        };
        if !matches!(tree.value(node), Value::Object(_)) {
            continue;
        }
        // A `$ref`'s target, and a `$schema`'s meta-schema (its `$vocabulary` says what the
        // schema's keywords mean).
        for key in ["$ref", "$schema"] {
            if let Some(r) = tree.get(node, key).and_then(|n| tree.as_str(n))
                && !r.starts_with('#')
            {
                out.push(r.into_owned());
            }
        }
    }
    out
}

/// A path with its `.` and `..` taken out, as written (no file is read): `a/../c.json` is
/// `c.json`, so a file reached two ways is one document under one URI.
pub(crate) fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                // A `..` cancels the name before it, never another `..`: `../../x` stays so.
                let last = out.components().next_back();
                if matches!(last, Some(std::path::Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push("..");
                }
            }
            std::path::Component::Normal(_)
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                out.push(part.as_os_str());
            }
        }
    }
    out
}
