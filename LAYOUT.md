# LAYOUT.md

The map of the repository: what each crate, package and folder holds, and the rule it serves.
[AGENTS.md](AGENTS.md) has the commands and the rules. Read the part for what you are about to
change, and change its line in the same change when a file is added, moved, removed or given
another job.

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
    (operations as types), `reserve.rs` (the strings a `not` keeps from a property),
    `discriminator.rs` (which of a union's members a property's string names).
  - `lower`: the graph made ready for a target: Any/Never edges made canonical, kinds as a
    fixpoint, unions and intersections simplified and merged, direct cycles broken.
  - `program`, `names`: the [`Target`](crates/flowapi/src/program.rs) contract and the one pass
    that names every type (`letters.rs`: what an identifier may hold, of every alphabet).
- `crates/flowapi-ts`: the TypeScript target. `tests/cases/*.json` and the `.ts` kept beside each.
  `src/sdk.rs` the opt-in SDK (`--sdk`): `sdk/request.rs`, `sdk/response.rs` and the runtime
  printed once (`sdk/runtime.ts` writes requests, `sdk/form.ts` their form bodies by the
  Encoding Objects, `sdk/multipart.ts` their `multipart` bodies, `sdk/read.ts` reads responses);
  `tests/sdk/*.json` kept like the cases.
- `crates/flowapi-rust`: the Rust target (serde types). `doc/markdown.rs` a description's Markdown as a
  doc comment, no code block of it a doctest (`tests/hostile.rs`); `union.rs` how a union's members are told
  apart (the value's kind, or the string at one property), `item/told.rs` and `item/read.rs` it
  printed, `item/tried.rs` a union told apart no such way, the member its `discriminator` names tried
  first; `objects.rs` intersections as structs; `lenient.rs` the properties a protocol says to
  read in spite of their value; `item/reader.rs` what reads each type printed with it, in place of
  serde's derive, for a protocol's module (`Rust::with_reader`: one copy of it in a program, whoever
  has the value); `src/print/*.rs` what the output defines beside its types, and `src/print/reader/*.rs`
  the same for such a module, kept as Rust and printed when used (`helpers.rs`). `tests/cases/*.rs`, kept like the TypeScript ones;
  `tests/built.rs` builds four of them under this workspace's lints, and reads values by one.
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
  agree both ways; the site serves a copy at its `$id`, `site/public/schemas/`), `tests/draft/` (`--test draft`), `tests/summary/` (`--test summary`).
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
  error object lists it) as the model's `Cancellation`. `tolerance.rs` what each
  property with a tolerance rule is read as, for a target. `program.rs` builds the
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
- `crates/flowapi-rpc-rust`: a protocol in Rust, for either side (`generate`; `flowapi rpc --target
  rust`): `types.rs` by the Rust target, told by `flowapi_rpc::readings` which properties to read in
  spite of their value; `mod.rs`, the module, which `include!` takes too; `protocol.rs`, per side a type that stands for it, a module of its methods as
  types and the enums of what it is sent (`sides.rs`), then the `_meta` keys and error codes with
  the types of their values (`places.rs`); all of it, or of some methods alone (`generate_only`, the
  command's `--only`). `src/runtime.rs` and `src/runtime/*.rs` the peer, kept as Rust and
  printed as it is into `rpc.rs` and `rpc/`: `wire.rs` JSON-RPC 2.0's messages, `params` and `result` left as text until
  their type is known; `direct.rs` a call or a result read in one pass; `side.rs` what a protocol tells the peer, a call, the reply it waits for;
  `peer.rs` the peer; `event.rs`, `error.rs`, `known.rs` what it gives. No I/O (G5), no runtime, no
  clock. `tests/out/<case>/` the files kept, `rpc.rs` and `rpc/` there links to the runtime (`--test print`,
  FLOWAPI_BLESS=1); `tests/spec.rs` the specification's own examples word for word, `tests/peer.rs`
  the peer, `tests/acp.rs` ACP's messages and each tolerance rule, `tests/odd.rs` what a
  protocol may write that ACP does not.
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
  ends the output, not the command: `tests/pipe_cli.rs`). `src/usage.rs` what a wrong command line is answered with. `src/sdk.rs` the subcommands
  put before the path (`summary`, `config draft|schema|check`; `tests/sdk_cli.rs`);
  `src/generate.rs` `generate`, `generate/disk.rs` what is on disk for the SDK layer's `plan`,
  `generate/apply.rs` the writes, staged first (`tests/generate_cli.rs`; its warnings, the core's
  and the SDK layer's, each once: `tests/generate_warnings_cli.rs`); `src/rpc.rs` `rpc`, a
  protocol and its extensions written as a TypeScript or a Rust module (`tests/rpc_cli.rs`).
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
  (`suites/`), the suite oracle (`suite/`, O3; `suite-rust/` for the Rust target), ACP's values read
  alike in TypeScript and Rust (`rpc-pairs/`, O10), the same oracle run on the other generators (`compare/`; `suite-rust/own/` our own cases in the suite's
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
  ACP's own SDK, written to `bench/results/decode.md` and `decode.json` (budget `decode-vs-zod`);
  `bench/rpc-rust/` a protocol's messages read in Rust beside ACP's own types, written to
  `bench/results/rpc-rust.md` and `rpc-rust.json` (budget `rpc-rust`).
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
