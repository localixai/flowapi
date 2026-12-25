//! One document as the core is given it: a JSON text as it is, or a YAML text read into JSON with
//! the YAML place of every node, and the line and column of a byte offset into it, counted alike
//! for both.

use crate::reader::{self, Error, Marks};
use std::borrow::Cow;
use std::cell::OnceCell;

/// The code of the diagnostic a host reports for a YAML text JSON cannot hold, beside the core's
/// `json.syntax`.
pub const CODE: &str = "yaml.syntax";

/// A document's text as the core reads it.
#[derive(Debug)]
pub struct Text<'t> {
    json: Cow<'t, str>,
    /// For a YAML document, the YAML place of each JSON node.
    marks: Option<Marks>,
    /// Places of the JSON text to count from, found on the first question: a run with no
    /// diagnostic pays nothing, one with thousands reads the text once.
    stops: OnceCell<Vec<Stop>>,
}

/// A byte offset with its line and column.
#[derive(Clone, Copy, Debug)]
struct Stop {
    offset: usize,
    line: usize,
    column: usize,
}

/// The bytes after which a line is given another stop: a JSON text may be one line of megabytes.
const STRIDE: usize = 4096;

/// Every line's start, and a stop each `STRIDE` bytes in a longer line, in the text's order.
fn stops(text: &str) -> Vec<Stop> {
    let mut last = Stop {
        offset: 0,
        line: 1,
        column: 1,
    };
    let mut out = vec![last];
    let (mut line, mut column) = (1, 1);
    for (at, c) in text.char_indices() {
        if c == '\n' {
            (line, column) = (line + 1, 1);
        } else {
            column += 1;
        }
        let offset = at + c.len_utf8();
        if c == '\n' || offset - last.offset >= STRIDE {
            last = Stop {
                offset,
                line,
                column,
            };
            out.push(last);
        }
    }
    out
}

impl<'t> Text<'t> {
    /// Reads the document named `uri`: YAML when `is_yaml` says so, read into JSON; any other
    /// text is the core's to read as JSON, as it is.
    ///
    /// # Errors
    ///
    /// When a YAML text is not YAML, or holds what JSON cannot.
    pub fn read(uri: &str, text: Cow<'t, str>) -> Result<Self, Error> {
        if !is_yaml(uri, &text) {
            return Ok(Self {
                json: text,
                marks: None,
                stops: OnceCell::new(),
            });
        }
        let json = reader::to_json(&text)?;
        Ok(Self {
            json: Cow::Owned(json.text),
            marks: Some(json.marks),
            stops: OnceCell::new(),
        })
    }

    /// The JSON text the core reads.
    #[must_use]
    pub fn json(&self) -> &str {
        &self.json
    }

    /// The line and column (both from 1, the column in characters) of a byte offset into the
    /// JSON text: for a YAML document, the YAML's place of the node there.
    #[must_use]
    pub fn place(&self, offset: u32) -> (usize, usize) {
        if let Some((line, column)) = self.marks.as_ref().and_then(|m| m.place(offset)) {
            return (line as usize, column as usize);
        }
        let offset = offset as usize;
        let stops = self.stops.get_or_init(|| stops(&self.json));
        let next = stops.partition_point(|s| s.offset <= offset);
        next.checked_sub(1)
            .and_then(|i| stops.get(i))
            .and_then(|s| Some((s, self.json.get(s.offset..offset)?)))
            .map_or((1, 1), |(s, rest)| {
                (s.line, s.column + rest.chars().count())
            })
    }
}

/// Whether the document named `uri` is YAML: by its extension (`.yaml`, `.yml`, in any case), or,
/// under any other name than `.json`, when its text does not open with `{` or `[`. The extension
/// is that of the last segment of a path or URI, after `/` or `\`.
#[must_use]
pub fn is_yaml(uri: &str, text: &str) -> bool {
    match extension(uri).map(str::to_ascii_lowercase).as_deref() {
        Some("yaml" | "yml") => true,
        Some("json") => false,
        Some(_) | None => !text
            .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
            .starts_with(['{', '[']),
    }
}

/// The extension of a name's last segment, as a path's: none for `.hidden`, none without a dot.
fn extension(uri: &str) -> Option<&str> {
    let name = uri.rsplit(['/', '\\']).next().unwrap_or(uri);
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(extension)
}
