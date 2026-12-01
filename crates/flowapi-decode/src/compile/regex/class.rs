//! A pattern's classes and escapes under the `u` flag: a class to its `]` with each range's ends
//! single characters in order, the character escapes with their code points, and `\p{…}` held
//! to the names the engine knows.

use super::{ClassAtom, Parser, SYNTAX, Step};
use crate::compile::unicode::{CATEGORIES, LATER_SCRIPTS, LONE, SCRIPTS, knows};

/// A name or value none of the tables holds.
const UNKNOWN: &str = "a Unicode property the engine does not know";
/// A script Unicode 16 or 17 added; the corpus test (`tests/schemas.rs`) tells such a refusal from
/// an invalid pattern by the words "Unicode 16".
const LATER_SCRIPT: &str =
    "a script Unicode 16 or 17 added, which Node.js 20 does not know (the decoders' oldest engine)";

impl Parser {
    /// After `[`: the class to its `]`, each range's ends single characters in order.
    pub(super) fn class(&mut self) -> Step {
        self.eat('^');
        loop {
            let first = match self.peek() {
                None => return Err("a class left open"),
                Some(']') => {
                    self.at += 1;
                    return Ok(());
                }
                Some(_) => self.class_atom()?,
            };
            let range =
                self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|&c| c != ']');
            if !range {
                continue;
            }
            self.at += 1;
            let last = self.class_atom()?;
            match (first, last) {
                (ClassAtom::Char(a), ClassAtom::Char(b)) if a <= b => {}
                (ClassAtom::Char(_), ClassAtom::Char(_)) => return Err("a range out of order"),
                (ClassAtom::Set, _) | (_, ClassAtom::Set) => {
                    return Err("a range with a class at an end");
                }
            }
        }
    }

    fn class_atom(&mut self) -> Result<ClassAtom, &'static str> {
        let c = self.peek().ok_or("a class left open")?;
        self.at += 1;
        if c != '\\' {
            return Ok(ClassAtom::Char(u32::from(c)));
        }
        match self.peek() {
            Some('b') => {
                self.at += 1;
                Ok(ClassAtom::Char(8))
            }
            Some('-') => {
                self.at += 1;
                Ok(ClassAtom::Char(u32::from('-')))
            }
            Some(_) => self.class_escape(true),
            None => Err("a `\\` at the end"),
        }
    }

    /// A character escape or a class escape (`\d`, `\p{…}`), after `\`.
    pub(super) fn class_escape(&mut self, in_class: bool) -> Result<ClassAtom, &'static str> {
        let c = self.peek().ok_or("a `\\` at the end")?;
        self.at += 1;
        let code = match c {
            'd' | 'D' | 's' | 'S' | 'w' | 'W' => return Ok(ClassAtom::Set),
            'p' | 'P' => return self.property().map(|()| ClassAtom::Set),
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'v' => 11,
            'c' => match self.peek() {
                Some(l) if l.is_ascii_alphabetic() => {
                    self.at += 1;
                    u32::from(l) % 32
                }
                Some(_) | None => return Err("an invalid `\\c`"),
            },
            '0' if !self.peek().is_some_and(|d| d.is_ascii_digit()) => 0,
            'x' => self.hex(2)?,
            'u' => self.unicode()?,
            '/' => u32::from('/'),
            c if SYNTAX.contains(c) => u32::from(c),
            _ if in_class => return Err("an escape the `u` flag does not allow in a class"),
            _ => return Err("an escape the `u` flag does not allow"),
        };
        Ok(ClassAtom::Char(code))
    }

    fn hex(&mut self, n: usize) -> Result<u32, &'static str> {
        let mut v = 0;
        for _ in 0..n {
            let d = self
                .peek()
                .and_then(|c| c.to_digit(16))
                .ok_or("an invalid hexadecimal escape")?;
            v = v * 16 + d;
            self.at += 1;
        }
        Ok(v)
    }

    /// After `\u`: `{…}` up to U+10FFFF, or four digits, a surrogate pair read as one.
    fn unicode(&mut self) -> Result<u32, &'static str> {
        if self.eat('{') {
            let mut v: u32 = 0;
            let start = self.at;
            while let Some(d) = self.peek().and_then(|c| c.to_digit(16)) {
                v = v.saturating_mul(16).saturating_add(d);
                self.at += 1;
            }
            if self.at == start || !self.eat('}') || v > 0x10_ffff {
                return Err("an invalid `\\u{…}`");
            }
            return Ok(v);
        }
        let lead = self.hex(4)?;
        let pair = self.chars.get(self.at..self.at + 2) == Some(&['\\', 'u']);
        if (0xd800..0xdc00).contains(&lead) && pair {
            let back = self.at;
            self.at += 2;
            match self.hex(4) {
                Ok(t) if (0xdc00..0xe000).contains(&t) => {
                    return Ok(0x10000 + ((lead - 0xd800) << 10) + (t - 0xdc00));
                }
                Ok(_) | Err(_) => self.at = back,
            }
        }
        Ok(lead)
    }

    /// After `\p` or `\P`: `{Name}` or `{Name=Value}` from the tables.
    fn property(&mut self) -> Step {
        if !self.eat('{') {
            return Err("`\\p` without `{`");
        }
        let mut body = String::new();
        loop {
            match self.peek() {
                Some('}') => break,
                Some(c) => body.push(c),
                None => return Err("`\\p{` left open"),
            }
            self.at += 1;
        }
        self.at += 1;
        match body.split_once('=') {
            None if knows(LONE, &body) => Ok(()),
            Some(("General_Category" | "gc", value)) if knows(CATEGORIES, value) => Ok(()),
            Some(("Script" | "sc" | "Script_Extensions" | "scx", value)) => {
                if knows(SCRIPTS, value) {
                    Ok(())
                } else if knows(LATER_SCRIPTS, value) {
                    Err(LATER_SCRIPT)
                } else {
                    Err(UNKNOWN)
                }
            }
            None | Some(_) => Err(UNKNOWN),
        }
    }
}
