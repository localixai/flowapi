# Security

## Reporting a vulnerability

Please report it privately through
[GitHub's security advisories](https://github.com/localixai/flowapi/security/advisories/new),
never in a public issue. Say what an attacker can do and how to reproduce it: the description or
protocol you ran flowapi on, and what it did. You will get an answer within a week; a fix goes out
as a patch release with credit to you, unless you prefer otherwise.

Only the latest release is supported.

## What flowapi can reach

flowapi reads API descriptions and protocol schemas that may come from anywhere, and prints code.
It never runs what it reads.

- The core and the printers do no I/O: no file, socket, process, thread, clock or environment
  (G5, checked by `crates/flowapi/tests/repo.rs` and the WebAssembly build). The command line is the
  shell around them: it reads the description you name and writes the files you name with `-o` or
  `--out`.
- No panic on any input, and no input exhausts the stack: the graph is built from a queue and the
  JSON reader bounds nesting at 512 levels (G1).
- The same input prints the same bytes (G4).
- The code it prints is yours to review before you run it. flowapi itself sends no request.
