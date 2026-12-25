//! A description's Markdown, as rustdoc is given it. Rustdoc compiles and runs every code block
//! that is not marked as something else, and the text is not its reader's: so each fence is written
//! anew, marked `text` alone (`text,rust` is run), with its lines and its end inside the quote or
//! the list item it opened in, and no other line is code by its indent. A fence only opens where
//! Markdown surely reads one, since an end read as an opening would make code of what follows it: on
//! a line of its own after HTML or before a marker, and nowhere after a comment, a `<pre>` or their
//! like that its own line leaves open. A list item's next lines are indented under its marker:
//! Markdown reads them the same either way, and clippy asks for the indent (`doc_lazy_continuation`).
//! A bare `http(s)://` address becomes an autolink, as rustdoc asks (`bare_urls`).

/// Texts written as Markdown, as rustdoc reads it, an empty line between two.
pub(crate) fn prose<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut page = Page::default();
    for text in texts {
        if !page.lines.is_empty() {
            page.end_block();
        }
        for line in text.lines() {
            // A bare carriage return is an error in a doc comment; other controls are spaces.
            let line: String = line
                .chars()
                .filter(|&c| c != '\r')
                .map(|c| if c.is_control() && c != '\t' { ' ' } else { c })
                .collect();
            page.line(&line);
        }
        page.close();
    }
    let mut lines = page.lines;
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// The lines written, and what the next one is in.
#[derive(Default)]
struct Page {
    lines: Vec<String>,
    fence: Option<Fence>,
    html: Html,
    /// The width of the marker of the list item whose paragraph the last line is in.
    item: Option<usize>,
}

/// An open code block: its mark, and what each of its lines opens with, to be in the quote or the
/// list item it is in.
struct Fence {
    mark: String,
    within: String,
}

/// Whether the lines may be raw HTML, in which nothing is Markdown.
#[derive(Default, PartialEq, Eq)]
enum Html {
    #[default]
    No,
    /// Up to an empty line.
    Block,
    /// Up to its own end, which is looked for on the line it opens on alone (`RAW`).
    Rest,
}

impl Page {
    /// An empty line.
    fn end_block(&mut self) {
        self.lines.push(String::new());
        self.item = None;
        if self.html == Html::Block {
            self.html = Html::No;
        }
    }

    fn line(&mut self, line: &str) {
        if let Some(fence) = &self.fence {
            let code = inside(line, &fence.within);
            if closes(code.trim(), &fence.mark) {
                self.close();
            } else {
                let line = format!("{}{code}", fence.within);
                self.lines.push(line.trim_end().to_owned());
            }
            return;
        }
        let line = line.trim();
        if line.is_empty() {
            self.end_block();
            return;
        }
        let at = containers(line);
        self.html(at.rest);
        match mark(at.rest) {
            Some(mark) if self.html == Html::Rest => {
                let rest = at.rest.strip_prefix(mark).unwrap_or_default();
                self.text(&format!("{}\\{mark}{rest}", at.opens));
            }
            Some(mark) => {
                let after_text = self.lines.last().is_some_and(|l| !l.is_empty());
                if after_text && (self.html == Html::Block || !at.opens.is_empty()) {
                    self.end_block();
                }
                self.item = None;
                let opens = if at.boxed {
                    self.lines.push(at.opens.trim_end().to_owned());
                    &at.within
                } else {
                    &at.opens
                };
                self.lines.push(format!("{opens}{mark}text"));
                self.fence = Some(Fence {
                    mark: mark.to_owned(),
                    within: at.within,
                });
            }
            None if notes_code(at.rest) => self.text(&format!("{}\\{}", at.opens, at.rest)),
            None if at.indented => self.text(format!("{}{}", at.opens, at.rest).trim_end()),
            None => self.text(line),
        }
    }

    /// A line that is no code.
    fn text(&mut self, line: &str) {
        let mut line = autolink(line);
        if self.html == Html::Rest || opens_block(&line) {
            self.item = None;
        } else if let Some(width) = marker(&line) {
            self.item = Some(width);
        } else if let Some(width) = self.item {
            line.insert_str(0, &" ".repeat(width));
        }
        self.lines.push(line);
    }

    /// Whether HTML opens on a line that holds `text` after its markers.
    fn html(&mut self, text: &str) {
        let Some(tag) = text.strip_prefix('<').filter(|_| self.html != Html::Rest) else {
            return;
        };
        match raw(tag) {
            // Ended where it opened: the next line is in what this one was.
            Some((after, end)) if after.contains(end) => {}
            Some(_) => self.html = Html::Rest,
            None => self.html = Html::Block,
        }
    }

    /// The end of the open code block, if one is open.
    fn close(&mut self) {
        if let Some(fence) = self.fence.take() {
            self.lines.push(format!("{}{}", fence.within, fence.mark));
        }
    }
}

/// HTML an empty line does not end: what it opens with after its `<`, and what ends it, as rustdoc
/// looks for it (in lower case, the tag's own name).
const RAW: [(&str, &str); 8] = [
    ("!--", "-->"),
    ("![CDATA[", "]]>"),
    ("!", ">"),
    ("?", "?>"),
    ("pre", "</pre>"),
    ("script", "</script>"),
    ("style", "</style>"),
    ("textarea", "</textarea>"),
];

/// What follows the opening of such HTML on its line, and what ends it.
fn raw(tag: &str) -> Option<(&str, &'static str)> {
    RAW.iter().find_map(|&(open, end)| {
        let (name, after) = tag.split_at_checked(open.len())?;
        // A longer name is another tag's: `<prefix>`.
        let whole =
            open.starts_with(['!', '?']) || after.is_empty() || after.starts_with([' ', '\t', '>']);
        (whole && name.eq_ignore_ascii_case(open)).then_some((after, end))
    })
}

/// The run of three or more backticks or tildes that makes a line a fence. After backticks, one
/// more on the line makes it inline code.
fn mark(line: &str) -> Option<&str> {
    let c = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let info = line.trim_start_matches(c);
    let mark = line.strip_suffix(info)?;
    (mark.len() >= 3 && !(c == '`' && info.contains('`'))).then_some(mark)
}

/// Whether a line is a footnote that may open with code, fenced or by its indent: escaped, it reads
/// the same and is a footnote no longer.
fn notes_code(line: &str) -> bool {
    let note = line.strip_prefix("[^").and_then(|l| l.split_once("]:"));
    note.is_some_and(|(_, text)| {
        ["```", "~~~", "    ", "\t"]
            .iter()
            .any(|c| text.contains(c))
    })
}

/// Whether a line of a code block ends it: its mark alone, as long or longer.
fn closes(line: &str, mark: &str) -> bool {
    line.starts_with(mark)
        && mark
            .chars()
            .next()
            .is_some_and(|c| line.chars().all(|l| l == c))
}

/// A line without the markers and the indent `within` it stands behind, as far as it has them.
fn inside<'l>(line: &'l str, within: &str) -> &'l str {
    within.chars().fold(line, |rest, c| match c {
        '>' => rest.trim_start().strip_prefix('>').unwrap_or(rest),
        _ => rest.strip_prefix(' ').unwrap_or(rest),
    })
}

/// A line's quote and list markers, and what follows them.
struct Containers<'l> {
    /// The markers, a space after each, and the box of a task (`[ ]`).
    opens: String,
    /// What puts another line behind them.
    within: String,
    rest: &'l str,
    /// Whether a marker was followed by an indent that could make code of the rest or the next line.
    indented: bool,
    /// Whether a fence stands after a task's box.
    boxed: bool,
}

fn containers(line: &str) -> Containers<'_> {
    let mut at = Containers {
        opens: String::new(),
        within: String::new(),
        rest: line,
        indented: false,
        boxed: false,
    };
    loop {
        let quote = at.rest.starts_with('>');
        let width = if quote { Some(2) } else { marker(at.rest) };
        let Some((sign, after)) = width.and_then(|w| at.rest.split_at_checked(w - 1)) else {
            return at;
        };
        at.opens.push_str(sign);
        at.opens.push(' ');
        if quote {
            at.within.push_str("> ");
        } else {
            at.within.push_str(&" ".repeat(sign.len() + 1));
        }
        // Each turn takes a marker: the loop ends.
        at.rest = after.trim_start_matches([' ', '\t']);
        let indent = after.strip_suffix(at.rest).unwrap_or_default();
        // The next line of the paragraph is put behind the marker and one space (`Page::text`): four
        // columns or more, after a number of two digits, are code where the item starts further.
        let most = if sign.len() > 2 { 1 } else { 4 };
        at.indented |= indent.len() > most || indent.contains('\t');
        if let Some((task, after)) = task(at.rest).filter(|_| !quote) {
            at.rest = after.trim_start_matches([' ', '\t']);
            at.boxed = mark(at.rest).is_some();
            if at.boxed || at.rest.starts_with('>') || marker(at.rest).is_some() {
                at.opens.push('\\');
                at.indented = true;
            }
            at.opens.push_str(task);
            at.indented |= after.len() > at.rest.len() + 1 || after.starts_with('\t');
            return at;
        }
    }
}

/// The box of the task a list item opens with, and what follows it. One rustdoc reads a fence or
/// another marker there as a block, the next as text: before either the box is escaped, which reads
/// the same and is a task's no longer, and a fence goes to a line of its own in the item.
fn task(item: &str) -> Option<(&'static str, &str)> {
    let (state, after) = item.strip_prefix('[')?.split_once(']')?;
    let task = match state {
        "x" | "X" => "[x] ",
        " " | "\t" => "[ ] ",
        _ => return None,
    };
    (after.is_empty() || after.starts_with([' ', '\t'])).then_some((task, after))
}

/// The width of the list marker a line opens with (`- `, `* `, `+ `, `1. `, `1) `), if any.
fn marker(line: &str) -> Option<usize> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let signs: &[char] = match digits {
        0 => &['-', '*', '+'],
        1..10 => &['.', ')'],
        _ => return None,
    };
    let after = line.get(digits..)?.strip_prefix(signs)?;
    after.starts_with([' ', '\t']).then_some(digits + 2)
}

/// Whether a line starts a block of its own (a heading, a quote, a table row, a rule, HTML),
/// which ends a list item's paragraph rather than continuing it.
fn opens_block(line: &str) -> bool {
    line.starts_with(['#', '>', '|', '<', '=', '_'])
        || (line.starts_with(['-', '*', '+']) && marker(line).is_none())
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
