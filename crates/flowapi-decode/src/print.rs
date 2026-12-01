//! The compiled schemas printed as TypeScript: one function per schema that is not a leaf or a
//! reference (a leaf's tests are printed where its value is read, a reference is its target's
//! function), each taking a value and giving back the value decoded or a `Fail`. The runtime
//! (`print/runtime.ts`) is printed once before them; the constants they share (patterns, compound
//! literals, a union's branches) after them.

#[cfg(test)]
#[path = "print_tests.rs"]
mod tests;

mod apply;
mod array;
mod consts;
mod flow;
mod helpers;
mod leaf;
mod object;
mod seen;

use crate::compile::{Compiled, quote};
use crate::ir::{Body, Checks, Id, Types};
use consts::Consts;
pub(crate) use flow::{collects, unevaluated};
pub(crate) use helpers::runtime;
pub(crate) use leaf::is_leaf;
use std::fmt::Write as _;

/// The runtime: each declaration a decoders file uses is printed once ([`runtime`]).
const RUNTIME: &str = include_str!("print/runtime.ts");

/// The types every decoders file declares, as FA-021's runtime takes them.
pub(crate) const SHAPE: &str = "\
export type Decoded<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: DecodeError }
export interface DecodeError { readonly path: string; readonly message: string }
export type Decoder<T> = (input: unknown) => Decoded<T>
export interface MethodDecoders { readonly requests?: Record<string, { readonly params?: Decoder<unknown>; readonly result?: Decoder<unknown> }>; readonly notifications?: Record<string, Decoder<unknown>> }
";

/// Text printed with indentation.
#[derive(Default)]
pub(super) struct Code {
    text: String,
    depth: usize,
}

impl Code {
    pub(super) fn line(&mut self, s: &str) {
        for _ in 0..self.depth {
            self.text.push_str("  ");
        }
        self.text.push_str(s);
        self.text.push('\n');
    }

    pub(super) fn open(&mut self, s: &str) {
        self.line(s);
        self.depth += 1;
    }

    pub(super) fn close(&mut self, s: &str) {
        self.depth = self.depth.saturating_sub(1);
        self.line(s);
    }
}

/// Where a value sits in the one its schema's function was given, for a refusal's path.
#[derive(Clone, Copy)]
pub(super) enum Seg<'a> {
    /// The value itself.
    Here,
    /// A property named in the schema.
    Key(&'a str),
    /// An item or a property whose index or name is the variable.
    Var(&'a str),
}

impl Seg<'_> {
    /// A refusal with `message` here.
    pub(super) fn fail(self, message: &str) -> String {
        match self {
            Seg::Here => format!("new Fail('', {})", quote(message)),
            Seg::Key(k) => format!(
                "new Fail({}, {})",
                quote(&format!("/{}", step(k))),
                quote(message)
            ),
            Seg::Var(x) => format!("fail({x}, {})", quote(message)),
        }
    }

    /// The refusal `r` from inside, carried out to here.
    pub(super) fn up(self, r: &str) -> String {
        match self {
            Seg::Here => r.to_owned(),
            Seg::Key(k) => format!("{r}.at({})", quote(k)),
            Seg::Var(x) => format!("{r}.at({x})"),
        }
    }
}

/// A JSON Pointer reference token.
fn step(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The printer's state.
pub(crate) struct Printer<'c> {
    pub(super) compiled: &'c Compiled,
    pub(super) transforms: Vec<bool>,
    pub(super) consts: Consts,
    /// The next temporary's number in the function being printed.
    pub(super) temp: usize,
    /// The functions called since it was last taken: by the exported decoders before
    /// [`Printer::functions`], then by each function as it is printed.
    calls: Vec<Id>,
    /// Whether each schema collects what it evaluates ([`flow::collects`]).
    pub(super) collects: Vec<bool>,
    /// Whether the program resolves a `$dynamicRef` through the dynamic scope: then every
    /// function keeps its resource on the scope while it runs, and none is skipped as a reference.
    pub(super) dynamic: bool,
    /// Whether the function being printed records what it evaluates in `h`.
    pub(super) ev: bool,
}

impl<'c> Printer<'c> {
    pub(crate) fn new(compiled: &'c Compiled) -> Self {
        Self {
            transforms: flow::transforms(compiled),
            compiled,
            consts: Consts::default(),
            temp: 0,
            calls: Vec::new(),
            collects: collects(compiled),
            dynamic: compiled.dynamic(),
            ev: false,
        }
    }

    /// The schema whose function a reference to `id` calls: `id`, past the schemas that only
    /// refer to another.
    pub(super) fn target(&self, id: Id) -> Id {
        if self.dynamic {
            return id;
        }
        self.compiled.past_aliases(id)
    }

    /// The function a decoder of `id` calls, which is then printed.
    pub(crate) fn callee(&mut self, id: Id) -> String {
        let target = self.target(id);
        self.calls.push(target);
        self.compiled.name(target).to_owned()
    }

    pub(super) fn changes(&self, id: Id) -> bool {
        self.transforms
            .get(self.target(id).index())
            .copied()
            .unwrap_or(false)
    }

    pub(super) fn fresh(&mut self, prefix: &str) -> String {
        self.temp += 1;
        format!("{prefix}{}", self.temp)
    }

    /// Every function the exported decoders reach, in the order the schemas were compiled. Which
    /// function calls which is known only once each is printed, and one that nothing exported
    /// reaches would still mark what it calls: so all are printed once to find the calls, then
    /// those reached from the exported roots are printed again, with only their constants.
    pub(crate) fn functions(&mut self) -> String {
        let roots = std::mem::take(&mut self.calls);
        let ids: Vec<Id> = (0..self.compiled.nodes.len())
            .map_while(Id::new)
            .filter(|&id| self.target(id) == id)
            .collect();
        let mut edges: Vec<Vec<Id>> = vec![Vec::new(); self.compiled.nodes.len()];
        let consts = std::mem::take(&mut self.consts);
        for &id in &ids {
            self.function(id, &mut Code::default());
            if let Some(e) = edges.get_mut(id.index()) {
                *e = std::mem::take(&mut self.calls);
            }
        }
        self.consts = consts;
        let mut reached = vec![false; self.compiled.nodes.len()];
        let mut stack = roots;
        while let Some(id) = stack.pop() {
            match reached.get_mut(id.index()) {
                Some(seen) if !*seen => *seen = true,
                _ => continue,
            }
            stack.extend(edges.get(id.index()).into_iter().flatten().copied());
        }
        let mut code = Code::default();
        for id in ids {
            if reached.get(id.index()).copied().unwrap_or(false) {
                self.function(id, &mut code);
            }
        }
        self.calls.clear();
        code.text
    }

    /// The constants, declared after the functions they name.
    pub(crate) fn constants(&self) -> String {
        let mut out = String::new();
        for d in &self.consts.decls {
            let _ = writeln!(out, "{d}");
        }
        out
    }

    fn function(&mut self, id: Id, code: &mut Code) {
        let Some(node) = self.compiled.node(id) else {
            return;
        };
        self.temp = 0;
        let pointer = node.pointer.replace("*/", "*\\/");
        let more = match node.copies {
            0 => String::new(),
            n => format!(", and {n} more"),
        };
        code.line(&format!("/** #{pointer}{more} */"));
        let name = self.compiled.name(id);
        let collects = self.collects.get(id.index()).copied().unwrap_or(false);
        let param = if collects { ", s?: Seen" } else { "" };
        code.open(&format!("function {name}(v: unknown{param}): unknown {{"));
        if self.dynamic {
            code.line(&format!("scope.push({})", node.resource));
            code.open("try {");
        }
        match &node.body {
            Body::Any => code.line("return v"),
            Body::Never => code.line(&format!(
                "return {}",
                Seg::Here.fail("no value is allowed here")
            )),
            Body::Checks(c) => {
                let keeps = self.changes(id);
                self.ev = collects || unevaluated(self.compiled, c);
                if keeps {
                    code.line("let o: unknown = v");
                }
                if self.ev {
                    code.line("const h = new Seen()");
                }
                self.body(c, keeps, code);
                if collects {
                    code.line("if (s) s.add(h)");
                }
                self.ev = false;
                code.line(if keeps { "return o" } else { "return v" });
            }
        }
        if self.dynamic {
            code.close("} finally {");
            code.depth += 1;
            code.line("scope.pop()");
            code.close("}");
        }
        code.close("}");
        code.line("");
    }

    fn body(&mut self, c: &Checks, keeps: bool, code: &mut Code) {
        for t in leaf::tests(c, "v", &mut self.consts) {
            code.line(&format!(
                "if ({}) return {}",
                t.cond,
                Seg::Here.fail(&t.message)
            ));
        }
        self.array(c, keeps, code);
        self.object(c, keeps, code);
        self.applicators(c, keeps, code);
        self.unevaluated(c, keeps, code);
    }

    /// Statements that check `x` against `id` and return its refusal at `seg`, for a schema
    /// whose value is not kept or does not change. `never` is the message where `id` is `false`.
    pub(super) fn check(&mut self, id: Id, x: &str, seg: Seg<'_>, never: &str, code: &mut Code) {
        let target = self.target(id);
        let compiled = self.compiled;
        match compiled.node(target).map(|n| &n.body) {
            None | Some(Body::Any) => {}
            Some(Body::Never) => code.line(&format!("return {}", seg.fail(never))),
            Some(Body::Checks(c)) if is_leaf(c) => {
                for t in leaf::tests(c, x, &mut self.consts) {
                    code.line(&format!("if ({}) return {}", t.cond, seg.fail(&t.message)));
                }
            }
            Some(Body::Checks(_)) => {
                let r = self.fresh("r");
                code.line(&format!("const {r} = {}({x})", self.callee(id)));
                code.line(&format!("if ({r} instanceof Fail) return {}", seg.up(&r)));
            }
        }
    }
}

/// Whether a schema's `type` leaves only `kind`, so its checks need no guard.
pub(super) fn guard(types: Option<Types>, kind: Types, test: &str, code: &mut Code) -> bool {
    if leaf::narrowed(types, kind) {
        return false;
    }
    code.open(&format!("if ({test}) {{"));
    true
}
