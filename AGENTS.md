# AGENTS.md

Instructions for AI coding agents working on this repository.

flowapi makes types from API descriptions: Swagger 2.0, OpenAPI 3.0, 3.1 and 3.2 and JSON Schema
read into a type graph that no language knows, then printed by a target (TypeScript or Rust). Its promise is that the types follow the specification: every value a schema accepts, its
type accepts, proven on the official suites. [CONTRIBUTING.md](CONTRIBUTING.md) is what a change has
to keep, and it binds an agent as it binds a person. This file says where things are and how to
work here.

## Layout

`crates/` holds the core (`flowapi`: no I/O, no dependency) and the crates over it, `npm/` the
package, `site/` the website, `plugins/` the Claude Code plugin.
**[LAYOUT.md](LAYOUT.md) is the map of every part**: what each holds and the rule it serves. Read
the part for what you are about to change before opening files to find out, and change its line in
the same change when a file is added, moved, removed or given another job.

## Commands

```sh
scripts/check                         # fmt, clippy, the tests, the wasm builds, the JSON-RPC TypeScript, the oracles
scripts/check --only NAME             # one check; --list names them (o3d, o5d, decode, rpc-tsc, wasm…)
cargo test -p flowapi --test repo     # the repository's rules; also --test json, --lib
cargo test -p flowapi-ts --test print # the TypeScript kept for each case
FLOWAPI_BLESS=1 cargo test -p flowapi-ts --test print   # write the kept TypeScript anew
(cd conformance/ts && npm ci)         # once: the TypeScript compiler the oracles use
(cd conformance/suite && cargo run --release)           # O3 on the JSON Schema suite
node conformance/compare/compare.mjs                   # O3 on the other generators too
(cd conformance/suite-rust && cargo run --release -j 1 --bin suite-rust)   # O3 for Rust
(cd conformance/props && cargo run --release)           # O5, random schemas; `-- <seed>` for another
node conformance/oai/run.mjs                           # O2, after cargo build --release
node conformance/mcp/run.mjs                           # O9, MCP; after cargo build --release
node conformance/sdk/run.mjs --corpus                  # O8, the SDK; after cargo build --release
node bench/competitors/sdk.mjs                         # writing requests against openapi-fetch
cargo test -p flowapi-rust --test sdk                  # the Rust SDK kept for each case (FLOWAPI_BLESS=1)
(cd conformance/sdk-rust && cargo run --release -j 1 --bin sdk-rust)   # O8 for the Rust SDK
(cd conformance/sdk-rust && cargo run --release -j 1 --bin corpus -- --build)   # its corpus
(cd bench/sdk-rust && cargo run --release -j 1)        # writing requests against progenitor's way
cargo test -p flowapi-ts --test fuzz                   # O7, no input panics
cargo test -p flowapi-sdk --test table                 # the SDK layer's tables (FLOWAPI_BLESS=1)
cargo test -p flowapi-sdk --test config                # also --test schema, draft, summary (FLOWAPI_BLESS=1)
cargo test -p flowapi-sdk --test client                # the clients kept in tests/client/ (FLOWAPI_BLESS=1)
node crates/flowapi-sdk/tests/client.mjs               # them type-checked and run against a stub fetch
cargo test -p flowapi-cli --test sdk_cli               # summary and config as the command runs them
cargo test -p flowapi-rpc                              # the JSON-RPC model: ACP v1, v2, an extension, each finding
cargo test -p flowapi-rpc-ts --test print              # the TypeScript of a protocol, kept (FLOWAPI_BLESS=1)
node crates/flowapi-rpc-ts/tests/tsc.mjs               # it type-checked, the compile-fail cases, the peer run
cargo test -p flowapi-rpc-rust --test print            # the Rust of a protocol, kept (FLOWAPI_BLESS=1)
cargo test -p flowapi-rpc-rust                         # it built: JSON-RPC's own examples, the peer, ACP's messages
cargo test -p flowapi-decode --test schemas            # the decoders kept for each schema (FLOWAPI_BLESS=1)
cargo test -p flowapi-decode --test protocol           # a protocol's, ACP v2's with every rule (FLOWAPI_BLESS=1)
node crates/flowapi-decode/tests/decode.mjs            # them type-checked, each tolerance rule run; after the above
(cd conformance/suite-decode && cargo run --release)   # O3d, the suite through the decoders; `-- <file>…` a few
(cd conformance/props-decode && cargo run --release)   # O5d, random schemas through the decoders
node conformance/rpc-pairs/run.mjs                     # O10, ACP's values read alike in TypeScript and Rust; after --test protocol
node bench/decode/run.mjs                              # decoding session/update beside JSON.parse and ACP's zod; after --test protocol
cargo test -p flowapi-cli --test rpc_cli               # `flowapi rpc` as the command runs it, `--as` too
cargo test -p flowapi-sdk --test repo                  # the repositories kept in tests/repo/ (FLOWAPI_BLESS=1)
cargo test -p flowapi-cli --test generate_cli          # generate's writing rules as the command runs them
node crates/flowapi-sdk/tests/tsc.mjs                  # them type-checked after --sdk; after cargo build --release
node crates/flowapi-sdk/tests/texts.mjs                # the kept READMEs and api.md compiled against their clients
cargo run --release -p flowapi-cli -- <description.json> -o types.ts
(cd plugins/flowapi && npm test)      # the agent plugin; its e2e on target/release/flowapi
(cd plugins/flowapi && npm run docs)  # the flowapi skill's references, after a docs change
claude plugin validate . --strict     # the marketplace; in plugins/flowapi, the plugin
bench/run.sh                          # the benchmarks, then held to bench/budgets.json
```

## Rules

Each rule has an id; cite it in a commit or a review that touches it. A rule marked _checked_
fails the checks when broken.

- **G1** _checked_ (lints, `tests/print.rs` deep inputs): no panic in working code, and no input
  exhausts the stack: the graph is built from a queue, walks keep their own stacks, the reader
  bounds nesting at 512 levels, inline printing at `names::MAX_INLINE`.
- **G2** _checked_ (`wildcard_enum_match_arm`, O1): no keyword is dropped in silence. Every
  keyword is a variant of `Keyword`, matched without `_`: given a type, recorded in
  `Type::lossy`, or named an annotation.
- **G3** _checked_ (O3 for both targets, O5): a type accepts every value its schema accepts:
  soundness is 100% of the suite's valid cases and of O5's. Precision, the share of invalid cases a
  type rejects, never falls.
- **G4** _checked_ (`tests/print.rs`, `disallowed-types`): the same input prints the same bytes.
  A hash map is looked up, never walked into output.
- **G5** _checked_ (`tests/repo.rs`, the wasm build): the core and the targets do no I/O: no
  file, socket, process, thread, clock or environment. The CLI is the shell.
- **G6** _checked_ (`clippy.toml`): no shared mutable state and no `Rc`: the arenas hold every
  node, an edge is an id.
- **G7**: the input is never changed; each stage takes the one before by value and returns a new
  value.
- **G8**: a diagnostic names the document, the byte offset (the CLI adds line and column), the
  rule (a requirement id or our code) and what the data holds.
- **G9** _checked_ (`tests/repo.rs`): a layer imports only those below it; a target sees only a
  `Program`.
- **G10** _checked_ (`tests/repo.rs`, lints): at most 300 lines of working code per file and 100
  per function, 7,000 in the core; `x.rs` beside `x/`, never `x/mod.rs`; unit tests in
  `x_tests.rs` beside `x.rs`.
- **G11**: no dependency in the core or the targets without a reason written beside it.
- **G12** _checked_ (`bench`, `check`): the budgets of `bench/budgets.json` hold. A figure in the
  README comes from `bench/results/` or `conformance/results/`, never typed by hand.
- **G13** _checked_ (`conformance/ledger`): the requirements ledger is a snapshot of the
  specifications; its report is written by a script; an unknown requirement id is an error.

## Before you say it is done

- `scripts/check` passes; for a change to the graph or a target, O3's soundness is still 100%
  and its precision did not fall (`conformance/results/suite.md` in the diff says so).
- The kept TypeScript of a changed case is read like code (`git diff crates/flowapi-ts/tests`).
- For a change to the decoders, or to the JSON-RPC reader or printer they are written from:
  `node crates/flowapi-decode/tests/decode.mjs`, and O3d with no failure and O5d agreeing on every
  value (`conformance/results/suite-decode.md` and `props-decode.md` in the diff say so). For a
  change to the peer: `node crates/flowapi-rpc-ts/tests/tsc.mjs`. For a change to either that the
  npm package carries: the third module built (`cargo build --release -p flowapi-wasm-rpc --target
  wasm32-unknown-unknown`, a run of its own) and `bun run check` in `npm/`. `scripts/check` runs
  all of these but `bun run check` (CI runs that after it), each as a check of its own: `wasm`
  (the three modules), `rpc-tsc`, `decode`, `o3d`, `o5d`; `scripts/check --only NAME` runs one
  (`--list` names them all), `decode` after `test`, which writes what it reads.
- A user-visible change has a line under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md).
