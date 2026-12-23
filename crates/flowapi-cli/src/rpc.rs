//! `flowapi rpc <protocol.json> [--extend <extension.json>]… -o <dir> [--target ts|rust]
//! [--as <side>] [--only <method>]… [--quiet]`: a JSON-RPC protocol in the ACP convention, its extensions laid over it
//! in order, written as a module into `<dir>`: TypeScript (`flowapi-rpc-ts`: the types, each side's
//! method tables, the `_meta` keys and error codes, the peer and `index.ts`), for one side alone
//! with `--as`; or Rust (`flowapi-rpc-rust`: the same, in `mod.rs`, `protocol.rs`, `types.rs` and
//! `rpc.rs`), always for every side, and with `--only` for the methods it names alone. Each file and every file its
//! references reach is read here; the printers do no I/O. Diagnostics print as `generate`'s
//! types do: errors always, warnings unless `--quiet`.

use crate::args::Command;
use crate::load;
use crate::sdk::fail;
use crate::source::Source;
use flowapi::id::DocId;
use flowapi::{Documents, Severity};
use std::path::Path;
use std::process::ExitCode;

/// What `rpc` was given.
pub(crate) struct Rpc {
    base: String,
    extensions: Vec<String>,
    out: String,
    rust: bool,
    role: Option<String>,
    only: Vec<String>,
    quiet: bool,
}

/// `rpc <protocol> [--extend <extension>]… -o <dir> [--target ts|rust] [--as <side>]
/// [--only <method>]… [--quiet]`.
pub(crate) fn parse(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut base = None;
    let mut extensions = Vec::new();
    let mut out = None;
    let mut rust = false;
    let mut role = None;
    let mut only = Vec::new();
    let mut quiet = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-q" | "--quiet" => quiet = true,
            "-o" | "--out" | "--output" => {
                out = Some(args.next().ok_or("`-o` needs a directory")?);
            }
            "--extend" => extensions.push(args.next().ok_or("`--extend` needs an extension")?),
            "-t" | "--target" => rust = crate::args::target(args.next().as_deref())?,
            "--as" => role = Some(args.next().ok_or("`--as` needs a side")?),
            "--only" => only.push(args.next().ok_or("`--only` needs a method")?),
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag `{flag}` for `rpc`"));
            }
            path => {
                if base.replace(path.to_owned()).is_some() {
                    return Err(String::from(
                        "one protocol at a time: name an extension with `--extend`",
                    ));
                }
            }
        }
    }
    if rust && role.is_some() {
        return Err(String::from(
            "`--as` is TypeScript's: a Rust module is for every side, and `--only` names the methods it is for",
        ));
    }
    if !rust && !only.is_empty() {
        return Err(String::from("`--only` is Rust's: it needs `--target rust`"));
    }
    Ok(Command::Rpc(Rpc {
        base: base.ok_or("`rpc` needs a protocol")?,
        extensions,
        out: out.ok_or("`rpc` needs `-o <dir>`")?,
        rust,
        role,
        only,
        quiet,
    }))
}

/// Runs the command: 0 when written, 1 when a file cannot be read or written or a finding is an
/// error (nothing is written then).
#[expect(clippy::print_stderr, reason = "the protocol's findings")]
pub(crate) fn run(rpc: &Rpc) -> ExitCode {
    let mut texts: Vec<Source> = Vec::new();
    let mut layers: Vec<String> = Vec::new();
    for input in std::iter::once(&rpc.base).chain(&rpc.extensions) {
        // The path as a reference reaches it, so a base an extension names is one document.
        let input = load::normal(Path::new(input))
            .to_string_lossy()
            .into_owned();
        let found = match load::all(&input) {
            Ok(found) => found,
            Err(message) => return fail(&message),
        };
        for source in found {
            if texts.iter().all(|t| t.uri != source.uri) {
                texts.push(source);
            }
        }
        layers.push(input);
    }
    let mut docs = Documents::new();
    let mut ids: Vec<(String, DocId)> = Vec::new();
    for source in &texts {
        match docs.add(source.uri.clone(), source.json()) {
            Ok(id) => ids.push((source.uri.clone(), id)),
            Err(d) => return fail(&format!("{d}\n  at {}", source.describe(d.at.offset))),
        }
    }
    let layers: Vec<DocId> = layers
        .iter()
        .filter_map(|uri| ids.iter().find(|(u, _)| u == uri).map(|(_, id)| *id))
        .collect();
    let (protocol, mut diags) = flowapi_rpc::read(&docs, &layers);
    let files = if diags.has_errors() {
        None
    } else {
        let only: Vec<&str> = rpc.only.iter().map(String::as_str).collect();
        let (files, found) = if !rpc.rust {
            flowapi_rpc_ts::generate(&docs, &protocol, rpc.role.as_deref())
        } else if only.is_empty() {
            flowapi_rpc_rust::generate(&docs, &protocol)
        } else {
            flowapi_rpc_rust::generate_only(&docs, &protocol, &only)
        };
        diags.extend(found);
        files
    };
    for d in diags.all() {
        if d.severity == Severity::Error || !rpc.quiet {
            let at = texts.get(d.at.doc.index()).map_or_else(
                || docs.describe(d.at),
                |source| source.describe(d.at.offset),
            );
            eprintln!("{d}\n  at {at}");
        }
    }
    let Some(files) = files else {
        return fail(&format!(
            "flowapi: {} cannot be read into a protocol: nothing was written",
            rpc.base
        ));
    };
    for file in &files {
        let path = Path::new(&rpc.out).join(&file.path);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, &file.text));
        if let Err(e) = written {
            return fail(&format!("flowapi: cannot write {}: {e}", path.display()));
        }
    }
    ExitCode::SUCCESS
}
