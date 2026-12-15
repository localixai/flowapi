//! The command's standard output. A reader that closes it early (`flowapi … | head`) ends the
//! output, not the command: `print!` would panic there (G1), and the rest is not wanted anyway.

use std::io::{ErrorKind, Write};

/// Writes `text` to standard output. A closed pipe is the reader's choice, not an error; any
/// other failure is, with what the system said.
pub(crate) fn print(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => {
            Err(format!("flowapi: cannot write to standard output: {e}"))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}
