//! The `flowapi` command, the shell around the core: it reads the description and the files its
//! references name, hands their text to the core, prints what was found and writes the output.
//! All the I/O of flowapi is here (G5).

mod args;
mod generate;
mod load;
mod out;
mod rpc;
mod sdk;
mod source;
mod usage;

use flowapi::{Documents, Severity};
use std::process::ExitCode;

#[expect(clippy::print_stderr, reason = "the command's errors")]
fn main() -> ExitCode {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let args = match args::parse(given.iter().cloned()) {
        Ok(args::Command::Help) => return printed(&format!("{}\n", args::HELP)),
        Ok(args::Command::Version) => {
            return printed(&format!("flowapi {}\n", env!("CARGO_PKG_VERSION")));
        }
        Ok(args::Command::Generate(a)) => a,
        Ok(args::Command::Sdk(command)) => return sdk::run(command),
        Ok(args::Command::Rpc(command)) => return rpc::run(&command),
        Err(message) => {
            eprintln!("{}", usage::wrong(&message, &given, args::HELP));
            return ExitCode::from(2);
        }
    };
    let texts = match load::all(&args.input) {
        Ok(t) => t,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let mut docs = Documents::new();
    for source in &texts {
        if let Err(d) = docs.add(source.uri.clone(), source.json()) {
            eprintln!("{d}\n  at {}", source.describe(d.at.offset));
            return ExitCode::FAILURE;
        }
    }
    let path = args.output.clone().unwrap_or_else(|| String::from("-"));
    let target: Box<dyn flowapi::Target> = if args.rust {
        let rust = flowapi_rust::Rust::new(path);
        Box::new(if args.sdk { rust.with_sdk() } else { rust })
    } else {
        let ts = flowapi_ts::TypeScript::new(path);
        Box::new(if args.sdk { ts.with_sdk() } else { ts })
    };
    let (output, diags) = flowapi::generate(&docs, target.as_ref());
    for d in diags.all() {
        if d.severity == Severity::Error || !args.quiet {
            let at = texts.get(d.at.doc.index()).map_or_else(
                || docs.describe(d.at),
                |source| source.describe(d.at.offset),
            );
            eprintln!("{d}\n  at {at}");
        }
    }
    let Some(output) = output else {
        return ExitCode::FAILURE;
    };
    for file in &output.files {
        let written = if file.path == "-" {
            out::print(&file.text)
        } else {
            std::fs::write(&file.path, &file.text)
                .map_err(|e| format!("cannot write {}: {e}", file.path))
        };
        if let Err(message) = written {
            eprintln!("flowapi: {message}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Success once `text` is printed; the error, and failure, when it cannot be.
#[expect(clippy::print_stderr, reason = "the command's errors")]
fn printed(text: &str) -> ExitCode {
    match out::print(text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
