//! Reads the JSON-RPC 2.0 specification's page, as its authors publish it, into a [`Doc`].
//!
//! The headings are its `h2`s and `h3`s, each with the anchor its `id` gives; what comes before the
//! first (the menu, the table of contents) states nothing. A term and its description (`dt`, `dd`)
//! are a field, the members of an object; so is a row of the table of error codes, by its code. A
//! paragraph and a list item are prose. `pre` is an example.

use crate::doc::{Doc, Heading, Unit, UnitKind};
use crate::text::collapse;
use crate::xml::decode;

/// What the text being read belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    /// Between the elements that hold text.
    None,
    Heading(usize),
    Prose,
    Term,
    Description,
    Cell,
}

#[derive(Default)]
struct Reader {
    doc: Doc,
    text: String,
    line: usize,
    anchor: String,
    /// The `dt` whose `dd` is next.
    term: String,
    /// The cells of the table's row.
    row: Vec<String>,
}

/// Reads the page.
pub fn read(source: &str) -> Doc {
    let mut reader = Reader::default();
    let mut block = Block::None;
    let (mut rest, mut line) = (source, 1);
    while let Some((text, after)) = rest.split_once('<') {
        // A line's end in the page is a space; `<br>` ends a line of the text.
        reader.text.push_str(&decode(text).replace('\n', " "));
        line += text.matches('\n').count();
        let closes = if after.starts_with("!--") { "-->" } else { ">" };
        let Some((tag, after)) = after.split_once(closes) else {
            break;
        };
        let name = tag
            .split(|c: char| c.is_whitespace())
            .next()
            .unwrap_or_default();
        let opens = match name {
            "h2" => Block::Heading(2),
            "h3" => Block::Heading(3),
            "p" | "li" => Block::Prose,
            "dt" => Block::Term,
            "dd" => Block::Description,
            "td" => Block::Cell,
            _ => Block::None,
        };
        line += tag.matches('\n').count();
        rest = after;
        if opens != Block::None {
            block = opens;
            reader.text.clear();
            reader.line = line;
            reader.anchor = attribute(tag, "id");
        } else if name == "br" {
            reader.text.push('\n');
        } else if name == "tr" {
            reader.row.clear();
        } else if matches!(name, "/h2" | "/h3" | "/p" | "/li" | "/dt" | "/dd" | "/td") {
            reader.close(block);
            block = Block::None;
        } else if name == "/tr" {
            reader.end_row();
        } else if name == "pre" || name == "script" || name == "style" {
            let end = format!("</{name}>");
            let (skipped, after) = rest.split_once(&end).unwrap_or((rest, ""));
            line += skipped.matches('\n').count();
            rest = after;
        }
    }
    reader.doc
}

/// An attribute of a tag; empty when it has none.
fn attribute(tag: &str, name: &str) -> String {
    tag.split_once(&format!("{name}=\""))
        .and_then(|(_, value)| value.split_once('"'))
        .map(|(value, _)| value.to_owned())
        .unwrap_or_default()
}

impl Reader {
    fn close(&mut self, block: Block) {
        let text = collapse(&self.text.replace("&nbsp;", " "));
        self.text.clear();
        match block {
            Block::Heading(level) => self.heading(level, &text),
            Block::Prose => self.unit(UnitKind::Prose, text),
            Block::Term => self.term = text,
            Block::Description => {
                let name = std::mem::take(&mut self.term);
                self.unit(field(name), text);
            }
            Block::Cell => self.row.push(text),
            Block::None => {}
        }
    }

    fn heading(&mut self, level: usize, text: &str) {
        let title = text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
        // An `h3` is under the `h2` before it.
        let parent = (level == 3)
            .then(|| {
                let above = |h: &Heading| h.parent.is_none();
                self.doc.headings.iter().rposition(above)
            })
            .flatten();
        self.doc.headings.push(Heading {
            title: title.to_owned(),
            component: self.anchor.replace('_', "-"),
            base: true,
            anchor: self.anchor.clone(),
            parent,
            line: self.line,
        });
    }

    fn unit(&mut self, kind: UnitKind, text: String) {
        let Some(heading) = self.doc.headings.len().checked_sub(1) else {
            return;
        };
        self.doc.units.push(Unit {
            heading: Some(heading),
            line: self.line,
            kind,
            text,
        });
    }

    fn end_row(&mut self) {
        let mut cells = std::mem::take(&mut self.row).into_iter();
        if let Some(name) = cells.next() {
            let says = cells.collect::<Vec<_>>().join(". ");
            self.unit(field(name), says);
        }
    }
}

fn field(name: String) -> UnitKind {
    UnitKind::Field {
        name,
        patterned: false,
        anchor: None,
    }
}
