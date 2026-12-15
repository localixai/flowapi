# AGENTS.md

Instructions for AI coding agents working on this repository.

flowapi makes types from API descriptions: Swagger 2.0, OpenAPI 3.0, 3.1 and 3.2 and JSON Schema
read into a type graph that no language knows, then printed by a target (TypeScript or Rust). Its promise is that the types follow the specification: every value a schema accepts, its
type accepts, proven on the official suites. [CONTRIBUTING.md](CONTRIBUTING.md) is what a change has
to keep, and it binds an agent as it binds a person. This file says where things are and how to
work here.

## Layout

- `crates/flowapi`: the core. No I/O, no state between calls, no dependency. Its layers, each a
  module that imports only those below it (`tests/repo.rs` holds the table):
  - `id`, `diag`, `uri`, `json`: ids, diagnostics, RFC 3986 references, our own JSON reader that
    keeps every node's byte offset.
  - `source`: the documents, what each is (`openapi` or `swagger` version, or `$schema`
    dialect), JSON Pointers.
  - `schema`: [`Keyword`](crates/flowapi/src/schema/keyword.rs), every keyword of every dialect;
    where a schema holds schemas (`sub.rs`); the index of `$id`, `$anchor` and big objects.
  - `spec`: what a description names: components, a JSON Schema's root, operations
    (`operations/reader.rs`, `responses.rs`, `style.rs` how a parameter is serialized, and a
    request's form members by their Encoding Objects; Swagger 2.0's bodies, forms (an array
    field by its `collectionFormat`) and media types lifted into the 3.x model in `swagger.rs`).
  - `graph`: schemas into types. `build.rs` (a queue, no recursion), `read.rs` (one keyword),
    `own.rs` (a schema's own values), `narrow.rs` and `literal.rs` (`enum`, `const`), `ops.rs`
    (operations as types).
  - `lower`: the graph made ready for a target: Any/Never edges made canonical, kinds as a
    fixpoint, unions and intersections simplified and merged, direct cycles broken.
  - `program`, `names`: the [`Target`](crates/flowapi/src/program.rs) contract and the one pass
    that names every type.
- `crates/flowapi-ts`: the TypeScript target. `tests/cases/*.json` and the `.ts` kept beside each.
  `src/sdk.rs` the opt-in SDK (`--sdk`): `sdk/request.rs`, `sdk/response.rs` and the runtime
  printed once (`sdk/runtime.ts` writes requests, `sdk/form.ts` their form bodies by the
  Encoding Objects, `sdk/multipart.ts` their `multipart` bodies, `sdk/read.ts` reads responses);
  `tests/sdk/*.json` kept like the cases.
- `crates/flowapi-rust`: the Rust target (serde types). `tests/cases/*.rs`, kept like the TypeScript ones.
  `src/sdk.rs` the opt-in SDK (`--target rust --sdk`): `sdk/request.rs`, `sdk/param.rs` (a
  parameter's style, and a form's members by the description's Encoding Objects, printed into each
  call), `sdk/response.rs`, and the runtime printed once as `pub mod sdk` (`sdk/runtime.rs` and
  `sdk/errors.rs`, its modules `sdk/write.rs`, `sdk/expand.rs` and `sdk/finite.rs`, never compiled
  here: this crate has no serde); `src/print/integer.rs` the `Integer` type printed with the types;
  `tests/sdk/*.rs` kept for the TypeScript SDK's cases and `tests/sdk/names.json`.
- `crates/flowapi-sdk`: the SDK layer, above the targets: what a client needs beside a target's
  SDK, which no type depends on. It reads the documents through the core's public modules
  (`doc.rs`: references followed, each endpoint's Operation Object found again), `servers.rs`
  (3.x `servers` at three levels with variables, a relative URL of another document written from
  the first; 2.0's `host`, `basePath`, `schemes` lifted) and
  `security.rs` (`securitySchemes` or 2.0's `securityDefinitions`; `security/flows.rs` OAuth 2.0's
  flows, `security/requirements.rs` `security` and its names) into `model.rs`,
  and `print.rs` prints the TypeScript table put after `--sdk`'s output (`flowapiServers`,
  `flowapiSecuritySchemes`, `flowapiOperations`), naming the functions as `flowapi-ts` does. No
  I/O (G5). `tests/cases/*.json` and the `.ts` kept beside each (`--test table`, each case's
  `x-flowapi-covers` the ledger's markers); `tests/tsc.mjs` type-checks and imports them after the
  `--sdk` output. The `flowapi-sdk.yml` config, also no I/O: `config/shape.rs` (and
  `shape/schemes.rs`) its format once, as tables that `config/read.rs` validates by,
  `config/build.rs` (`build/members.rs`) reads into `config/model.rs` and `config/schema.rs`
  prints as JSON Schema (`shape/package.rs` the `package` and `readme` tables);
  `config/check.rs` and `config/names.rs` hold it to the description (`config/auth.rs` and
  `auth/usage.rs` its `auth` and `security`, also laid over the description's), `config/issue.rs` the
  issues; `ops.rs` the operations by id and route, `words.rs` names as words, `paging/` the
  pagination a schema fits (`fit.rs`) or suggests (`suggest.rs`), `draft.rs` (`draft/naming.rs`,
  a method's name without its resource's words in `draft/naming/trim.rs`) a first config,
  `prose.rs` a description's CommonMark as plain text, `summary.rs` the compact summary. `tests/config/*.yml` with the issues kept
  beside each (`--test config`), `tests/schema.json` (`--test schema`, the reader and the schema
  agree both ways), `tests/draft/` (`--test draft`), `tests/summary/` (`--test summary`).
  `encoding.rs` a form or `multipart` body's Encoding Objects, put in the table (`encoding/inspect.rs`
  a part's type from its schema, `encoding/swagger.rs` 2.0's forms from the core's
  `Media::encoding`, which alone reads `collectionFormat`; `encoding/print.rs` the table's literal). `client.rs` the whole
  TypeScript client from a config (`client_files`): `client/resources.rs` a class per resource
  (`client/comment.rs` each method's doc comment),
  `client/entry.rs` the client class and `index.ts`, `client/core/*.ts` the runtime (`auth.ts`
  the credentials, `token.ts` OAuth 2.0's client credentials grant), kept as
  TypeScript and printed as it is (each file held to 300 working lines by `tests/client.mjs`).
  `tests/client/<case>/` a config and a description with the client kept beside them
  (`--test client`); `tests/client.mjs` type-checks them and runs `tests/client/*.mjs` against a
  stub `fetch`, each test naming the pitfall it holds. `repo.rs` the whole repository around the
  client (`repo_files`): `repo/package.rs` `package.json`, the TypeScript configs and the
  license, `repo/texts.rs` the scripts, CI, release-please and the repository's `AGENTS.md`,
  `repo/mock.rs` the mock server's routes, `repo/suite.rs` a test per resource, `repo/readme.rs`
  `README.md` (its sections in `readme/sections.rs`, the servers' in `readme/servers.rs`) and `api.md` (`readme/api.rs`), `repo/example.rs` a schema's example value, `repo/lock.rs`
  `.flowapi/lock.json` (the shape the agent plugin reads), `repo/plan.rs` what writing the
  repository changes on disk (`plan`: by the lock and what the host found at each path; every host
  runs it, none decides alone); `repo/files/` the texts printed
  as they are (scripts, `server.mjs`, the licenses); `sha256.rs` our own SHA-256.
  `tests/repo/<case>/` the repository of each client case but its `src/`, kept (`--test repo`);
  `tests/texts.mjs` compiles their README examples and `api.md` signatures against the client
  and refuses a placeholder in their texts.
- `crates/flowapi-rpc`: the JSON-RPC layer, above the core: a protocol read into one model
  (`model.rs`, `protocol.rs`) of its methods by the side that handles them (a request with its
  result, or a notification), error codes with the type of their `data`, `_meta` keys with the
  types they ride on, tolerance rules on the property they govern and state hints, each naming a
  type the protocol holds. `read.rs` reads the ACP convention, one document over the ones before
  it (an extension over its base), references resolved by the core's index: `read/types.rs` the
  `$defs` as named types, `read/scan.rs` the `x-*` marks (an unknown one is a warning),
  `read/methods.rs` `x-methods`, `read/derive.rs` the methods of a document without it from its
  message unions (ACP v1), `read/places.rs` `x-meta` and `x-errors`, `read/cancel.rs` ACP's
  documented cancellation (`$/cancel_request`, `requestId`, -32800 kept where the document's own
  error object lists it) as the model's `Cancellation`. `program.rs` builds the
  named types with the core's pipeline (each a root of `graph::build`), so the core names only a
  JSON Schema's root and needs no change. No I/O (G5). `tests/data/` the ACP schemas, their
  licence and hashes, and an extension written here; `tests/acp.rs`, `tests/extension.rs`,
  `tests/diagnostics.rs` (each finding's code and place).
- `crates/flowapi-rpc-ts`: a protocol in TypeScript, for a client or a server of it, either role
  (`generate`): `types.ts` by the TypeScript target, its routing unions only where a type refers
  to them (`flowapi_rpc::program_keeping`) and never in the index; `protocol.ts`, each side's
  `<Side>Requests` and `<Side>Notifications` by exact method name (`tables.rs`, the doc tags of a
  method's stability), the `_meta` keys and carriers and the error codes (`places.rs`), the
  model's cancellation, and `createPeer` / `createPartialPeer` typed by the tables, which apply
  `decoders.ts` (by `flowapi-decode`) unless given others or `false` (LS-TS-3), and take a host's
  code for a cancelled request only where the protocol names none; `open.rs` each open union
  (a catch-all branch reserving the others' tags by `not`) as `Known<Name>` and `isKnown<Name>`;
  `index.ts` (`index.rs`); `text.rs` what the printers share (a type's name as `protocol.ts`
  writes it, doc comments). With a role (`--as <side>`) the decoders are that side's alone and the
  constructors make its peer alone. `src/runtime/*.ts`
  the peer, kept as TypeScript and printed as it is: frames in (`receive`, `receiveValue`) and out
  (`drain`, `subscribe`), no I/O, timers and the turn given or the platform's; `runtime/queue.ts`
  the wire's order (one queue; after a response a turn passes before the next delivery, so the
  awaiting code runs first; handlers are not serialized) and how a peer stops (`end`: the other
  side is gone, what was received is delivered first; `close`: now), `runtime/inbound.ts` one delivery;
  `runtime/decode.ts` the decoder shape the
  peer applies, by side (`decoders[as]` what arrives, `decoders[to]` results). No I/O (G5). `tests/out/<case>/` the files kept (`--test print`, FLOWAPI_BLESS=1;
  `mini-client` the mini case `--as client`),
  `tests/cases/mini/` a small protocol and extension, `tests/compile/<case>/` what must compile
  and what must not (`fail-*.ts`, the error each names); `tests/tsc.mjs` type-checks the kept
  files under `strict`, compiles them and runs `tests/peer.mjs`, the peer (P<n>).
- `crates/flowapi-decode`: decoders in TypeScript with no dependency, `decode<Name>` per named
  type, that accept exactly what the JSON Schema accepts (not the wider type): compiled from the
  schemas through the core's schema layer (`compile.rs`, `compile/role.rs` every keyword's part,
  matched without `_`, `compile/keywords.rs`, `compile/dynamic.rs` resources and `$dynamicRef`, `compile/literal.rs` a
  schema's JSON value as a JavaScript literal (`__proto__` a computed key),
  `compile/regex.rs` each `pattern` checked as an ECMAScript `u` expression (`regex/class.rs` its
  classes and escapes) with
  `compile/unicode.rs` the property names the engine knows) into `ir.rs`, made smaller by
  `reduce.rs` (`reduce/trivial.rs` the checks no parsed value can fail, each rule's reason there;
  `reduce/merge.rs` schemas that would print the same merged into one, compared by
  `reduce/key.rs`), printed by `print.rs`
  (`print/leaf.rs` a value's own checks, `print/object.rs`, `print/array.rs`, `print/apply.rs`
  the in-place applicators, `print/seen.rs` `unevaluated*`, `print/flow.rs` which schemas change
  a value, collect annotations, or dispatch a union by a `const` tag, `print/consts.rs`,
  `print/helpers.rs` the helpers of `print/runtime.ts` a module calls, and only those; only the
  functions the exported decoders reach are printed, `print_tests.rs`). A
  protocol's `x-deserialize-*` rules on top (`tolerance.rs`, each rule's meaning and its source)
  and its table by side and method (`methods.rs`), as `decoders.ts` beside `types.ts`; for one
  side, only what it receives (`side.rs`: its payloads, the `_meta` values on what they reach). JSON
  Schema 2020-12, every asserting keyword; `format` an annotation (`lib.rs` says why, and why a
  property is read as it is). No I/O (G5). `tests/schemas/*.json` and `tests/protocols/` with the
  `.ts` kept beside each (FLOWAPI_BLESS=1), ACP v2's every rule counted by its marker in memory,
  `tests/patterns.json` a corpus of patterns; `tests/decode.mjs` type-checks the modules
  (`noUnusedLocals` too), runs each rule (D<n>) and holds the patterns to the engine.
- `crates/flowapi-cli`: the `flowapi` command, all of flowapi's I/O. `src/load.rs` the description
  and the files its references reach (a text whose bytes show no reference to another file is not
  parsed for them: the core parses it once), `src/out.rs` standard output (a reader that closes it
  ends the output, not the command: `tests/pipe_cli.rs`). `src/sdk.rs` the subcommands
  put before the path (`summary`, `config draft|schema|check`; `tests/sdk_cli.rs`);
  `src/generate.rs` `generate`, `generate/disk.rs` what is on disk for the SDK layer's `plan`,
  `generate/apply.rs` the writes, staged first (`tests/generate_cli.rs`; its warnings, the core's
  and the SDK layer's, each once: `tests/generate_warnings_cli.rs`); `src/rpc.rs` `rpc`, a
  protocol and its extensions written as a TypeScript module (`tests/rpc_cli.rs`).
- `crates/flowapi-yaml`: a description's text as the core reads it, shared by the command and the
  WebAssembly module: which document is YAML (`is_yaml`), YAML 1.2 read into JSON with each node's
  YAML place (`reader.rs`, `saphyr-parser`), and the line and column of an offset. No I/O (G5).
- `crates/flowapi-wasm`: the core, the TypeScript target and the YAML reader as a WebAssembly
  module for the npm package, behind four exports of its own (`src/abi.rs`: JSON in and out
  through linear memory, no wasm-bindgen); the one crate with `unsafe` (`deny`, not `forbid`;
  `tests/lints.rs`). Its `sdk` feature adds the SDK layer's config commands (`src/sdk.rs`, the
  export `flowapi_sdk`) and `generate`'s two halves, `repo` and `plan` (`src/repo.rs`). Its `rpc`
  feature adds `flowapi rpc` as the export `flowapi_rpc` (`src/rpc.rs`).
- `crates/flowapi-wasm-sdk`: the package's second module, `flowapi-wasm` with `sdk` linked into
  a module of its own (no code, no `unsafe`; `tests/sdk.rs`), so the generator's module stays
  without it. Built in a cargo run of its own: with `-p flowapi-wasm` it would turn `sdk` on.
- `crates/flowapi-wasm-rpc`: the package's third module, `flowapi-wasm` with `rpc` linked the same
  way (`tests/rpc.rs`), so neither of the others carries a protocol's printer and its decoders'.
- `npm/`: `@localix-ai/flowapi`, the modules with a typed API (`src/index.ts`, its requests in
  `src/request.ts`), the files a description reaches read from disk (`src/node.ts`) and the
  `flowapi` command (`src/cli.ts`; `summary` and `config` in `src/sdk-cli.ts`, `generate` in
  `src/generate-cli.ts` with the disk it reads and writes in `src/generate-disk.ts`, `rpc` in
  `src/rpc-cli.ts` over the third module with `readProtocol` in `src/node.ts`; paths joined
  as Rust's in `src/paths.ts`); JSON and YAML.
  `bun run check` in `npm/` builds it and holds it to the Rust command byte for byte.
- `conformance/`: the oracles that hold flowapi to the specifications
  ([conformance/README.md](conformance/README.md)): the official suites' pinned copies
  (`suites/`), the suite oracle (`suite/`, O3; `suite-rust/` for the Rust target), the same
  oracle run on the other generators (`compare/`; `suite-rust/own/` our own cases in the suite's
  format, run beside it), random schemas against flowschema (`props/`, O5), the same two for the
  decoders (`suite-decode/`, O3d: each case's `valid` both ways; `props-decode/`, O5d),
  the OAI's example descriptions (`oai/`, O2), MCP's revisions against its own `schema.ts` and
  examples (`mcp/`, O9, from `suites/mcp/`), the SDK run under Node (`sdk/`, O8; `sdk-rust/` for
  the Rust SDK, its own cases in `sdk-rust/cases.json`), the
  requirements ledger (`ledger/`, O1), the
  TypeScript compiler they check with (`ts/`), and their results (`results/`, `REPORT.md`).
- `bench/`: the benchmarks against the other generators, their budgets and results
  ([bench/README.md](bench/README.md)); `bench/competitors/` the other tools, pinned;
  `bench/decode/` decoding ACP's `session/update` beside `JSON.parse` and the zod validator of
  ACP's own SDK, written to `bench/results/decode.md` and `decode.json` (budget `decode-vs-zod`).
- `plugins/flowapi/`: the agent plugin `flowapi`, a Claude Code plugin and an Agent Plugins
  1.1.0 core package in one folder ([plugins/flowapi/AGENTS.md](plugins/flowapi/AGENTS.md) is
  its guide): the `flowapi` skill (how to use flowapi), the `sdk` skill (`/flowapi:sdk`, an SDK
  repository from a description, checked by its judge), the guard hook that keeps generated
  files out of hand edits, and Node tests. Its version is the workspace's, held by its tests.
  The `flowapi` skill's `references/` are copies of the site's doc pages (`site/content/docs/`),
  `npm/README.md` and the commands' help, written by `plugins/flowapi/scripts/docs.mjs`: an
  installed plugin cannot read outside its folder, so after changing one of those, run the
  script (its test fails until you do).
- `.claude-plugin/marketplace.json`: this repository as a Claude Code marketplace, its one entry
  `plugins/flowapi` (`claude plugin marketplace add localixai/flowapi`).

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
cargo test -p flowapi-decode --test schemas            # the decoders kept for each schema (FLOWAPI_BLESS=1)
cargo test -p flowapi-decode --test protocol           # a protocol's, ACP v2's with every rule (FLOWAPI_BLESS=1)
node crates/flowapi-decode/tests/decode.mjs            # them type-checked, each tolerance rule run; after the above
(cd conformance/suite-decode && cargo run --release)   # O3d, the suite through the decoders; `-- <file>…` a few
(cd conformance/props-decode && cargo run --release)   # O5d, random schemas through the decoders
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
