//! Doc comments from a schema's title and description, their Markdown made safe for rustdoc
//! (`markdown.rs`).

mod markdown;

pub(crate) use markdown::prose;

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
