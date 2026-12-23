//! Reads lines of `<type> <JSON>`, ACP values, into the types flowapi prints for ACP, and writes a
//! line for each: the value written back, or `!` and why it was refused. `run.mjs` holds the lines
//! to what the TypeScript decoders make of the same values.

#[rustfmt::skip]
#[path = "../../../crates/flowapi-rpc-rust/tests/out/acp/mod.rs"]
mod acp;

use acp::types;
use serde::{Serialize, de::DeserializeOwned};
use std::io::{BufRead, Write};

/// The value read as `T` and written back.
fn read<T: DeserializeOwned + Serialize>(json: &str) -> String {
    serde_json::from_str::<T>(json)
        .and_then(|value| serde_json::to_string(&value))
        .unwrap_or_else(|e| format!("!{e}"))
}

fn main() -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (name, json) = line.split_once(' ').unwrap_or((&line, ""));
        let read = match name {
            "UpdateSessionNotification" => read::<types::UpdateSessionNotification>(json),
            "CreateElicitationRequest" => read::<types::CreateElicitationRequest>(json),
            "InitializeResponse" => read::<types::InitializeResponse>(json),
            "RequestPermissionRequest" => read::<types::RequestPermissionRequest>(json),
            "NewSessionResponse" => read::<types::NewSessionResponse>(json),
            _ => String::from("!no such type"),
        };
        writeln!(out, "{read}")?;
    }
    Ok(())
}
