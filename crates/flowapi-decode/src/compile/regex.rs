//! Whether a `pattern` is an ECMAScript regular expression under the `u` flag (ECMA-262
//! §22.2.1 with `[UnicodeMode]`, no Annex B), the flag the decoders compile it with: an invalid one
//! would throw where its module loads, so it is refused when generating. The walk keeps its own
//! state, groups as a count, with no recursion (G1).

mod class;

/// The first error in `pattern`, with the character it is at; `None` when it is valid.
pub(crate) fn check(pattern: &str) -> Option<String> {
    let mut p = Parser {
        chars: pattern.chars().collect(),
        at: 0,
        captures: 0,
        names: Vec::new(),
        backrefs: 0,
        named: Vec::new(),
    };
    match p.pattern() {
        Err(e) => Some(format!("{e} at character {}", p.at)),
        Ok(()) if p.backrefs > p.captures => Some(format!(
            "a backreference to group {} of {} groups",
            p.backrefs, p.captures
        )),
        Ok(()) => p
            .named
            .iter()
            .find(|n| !p.names.contains(n))
            .map(|n| format!("a backreference to group `{n}`, which no group names")),
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    captures: usize,
    names: Vec<String>,
    backrefs: usize,
    named: Vec<String>,
}

type Step = Result<(), &'static str>;

/// Why a valid modifier group is refused; the corpus test (`tests/schemas.rs`) tells such a refusal
/// from an invalid pattern by the words "ECMAScript 2025".
pub(crate) const LATER_MODIFIERS: &str =
    "a modifier group, which ECMAScript 2025 added and Node.js 20 and 22 do not compile";

/// A character of a class, or a class escape (`\d`, `\p{…}`), which cannot end a range.
enum ClassAtom {
    Char(u32),
    Set,
}

const SYNTAX: &str = "^$\\.*+?()[]{}|";

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        self.at += usize::from(hit);
        hit
    }

    fn pattern(&mut self) -> Step {
        // Whether each open group is a lookaround, which no quantifier may follow.
        let mut groups: Vec<bool> = Vec::new();
        let mut quantifiable = false;
        while let Some(c) = self.peek() {
            self.at += 1;
            quantifiable = match c {
                '|' | '^' | '$' => false,
                '(' => {
                    groups.push(self.group()?);
                    false
                }
                ')' => !groups.pop().ok_or("a `)` with no group open")?,
                '[' => {
                    self.class()?;
                    true
                }
                '*' | '+' | '?' => {
                    if !quantifiable {
                        return Err("nothing to repeat");
                    }
                    self.eat('?');
                    false
                }
                '{' => {
                    if !quantifiable {
                        return Err("nothing to repeat");
                    }
                    self.braces()?;
                    self.eat('?');
                    false
                }
                '}' | ']' => return Err("a lone `}` or `]`"),
                '\\' => self.escape()?,
                _ => true,
            };
        }
        if groups.is_empty() {
            Ok(())
        } else {
            Err("a group left open")
        }
    }

    /// After `(`: what the group is. `true` for a lookaround.
    fn group(&mut self) -> Result<bool, &'static str> {
        if !self.eat('?') {
            self.captures += 1;
            return Ok(false);
        }
        match self.peek() {
            Some(':') => self.at += 1,
            Some('=' | '!') => {
                self.at += 1;
                return Ok(true);
            }
            Some('<') => {
                self.at += 1;
                if self.eat('=') || self.eat('!') {
                    return Ok(true);
                }
                let name = self.name()?;
                if self.names.contains(&name) {
                    return Err("a group name used twice");
                }
                self.names.push(name);
                self.captures += 1;
            }
            Some(_) => return Err(self.modifiers()),
            None => return Err("a group left open"),
        }
        Ok(false)
    }

    /// After `(?` with no other group's mark: `(?ims-ims:` is a modifier group, which ECMAScript
    /// 2025 added. The decoders target the engines of Node.js 20 and later and of the browsers
    /// of the same years (ECMAScript 2024), where such a pattern throws as its module loads, so a
    /// valid one is refused for that, and anything else as an invalid group.
    fn modifiers(&mut self) -> &'static str {
        let mut seen = String::new();
        let mut minus = false;
        let mut count = [0usize; 2];
        loop {
            match self.peek() {
                Some(c @ ('i' | 'm' | 's')) if !seen.contains(c) => {
                    seen.push(c);
                    count[usize::from(minus)] += 1;
                }
                Some('-') if !minus => minus = true,
                Some(':') if !minus || count != [0, 0] => return LATER_MODIFIERS,
                Some(_) | None => return "an invalid group",
            }
            self.at += 1;
        }
    }

    /// A group name and its closing `>`.
    fn name(&mut self) -> Result<String, &'static str> {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            self.at += 1;
            if c == '>' {
                return if name.is_empty() {
                    Err("an empty group name")
                } else {
                    Ok(name)
                };
            }
            let start = c == '$' || c == '_' || c.is_alphabetic();
            let next =
                !name.is_empty() && (c.is_alphanumeric() || c == '\u{200c}' || c == '\u{200d}');
            if !start && !next {
                return Err("an invalid group name");
            }
            name.push(c);
        }
        Err("a group name left open")
    }

    /// After `{` of a quantifier: `n}`, `n,}` or `n,m}` with `n <= m`.
    fn braces(&mut self) -> Step {
        let low = self.digits().ok_or("a lone `{`")?;
        if self.eat('}') {
            return Ok(());
        }
        if !self.eat(',') {
            return Err("a lone `{`");
        }
        if self.eat('}') {
            return Ok(());
        }
        let high = self.digits().ok_or("a lone `{`")?;
        if !self.eat('}') {
            return Err("a lone `{`");
        }
        if low > high {
            Err("a quantifier whose bounds are out of order")
        } else {
            Ok(())
        }
    }

    /// A run of digits as a number, saturating.
    fn digits(&mut self) -> Option<u64> {
        let start = self.at;
        let mut n: u64 = 0;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(u64::from(d));
            self.at += 1;
        }
        (self.at > start).then_some(n)
    }

    /// After `\` outside a class. `true` when what it is takes a quantifier.
    fn escape(&mut self) -> Result<bool, &'static str> {
        let c = self.peek().ok_or("a `\\` at the end")?;
        match c {
            'b' | 'B' => {
                self.at += 1;
                Ok(false)
            }
            '1'..='9' => {
                let n = self.digits().unwrap_or(0);
                self.backrefs = self.backrefs.max(usize::try_from(n).unwrap_or(usize::MAX));
                Ok(true)
            }
            'k' => {
                self.at += 1;
                if !self.eat('<') {
                    return Err("`\\k` without a group name");
                }
                let name = self.name()?;
                self.named.push(name);
                Ok(true)
            }
            _ => self.class_escape(false).map(|_| true),
        }
    }
}
