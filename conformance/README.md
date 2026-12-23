# Conformance

## O3: the JSON-Schema-Test-Suite through the TypeScript compiler

The official [JSON-Schema-Test-Suite](suites/json-schema-test-suite/SOURCE.md) is a list of
groups, each a schema and cases of data marked valid or invalid. The oracle generates flowapi's
TypeScript type for every group that applies to JSON Schema 2020-12 and asks the TypeScript
compiler whether each case's data fits that type.

- **Soundness (O3).** Every valid case must fit the type. The target is 100%: a valid case the
  type rejects is a bug in flowapi.
- **Precision (O3′).** The share of invalid cases the type rejects, per keyword file. Many
  keywords (`minimum`, `pattern`, `uniqueItems`, ...) have no TypeScript type, so 100% is out of
  reach; the number must not go down.

How a group is checked:

1. Its `compatibility` must admit 2020-12 (the suite README's algorithm); groups tagged
   `format-assertion` are left out, since 2020-12 reads `format` as an annotation.
2. Its schema is added as the first document, under
   `https://json-schema.org/flowapi-suite/<file>/<group>.json`, and each of its `externalSchemas`
   under its own retrieval URI (`http://localhost:1234/...`). No `$schema` is added: flowapi
   reads a schema without one as 2020-12.
3. The output goes to `out/<file>-<group>.ts`, followed by one line per case,
   `const c<i>: Root = <data>;`. The data is a fresh literal, so TypeScript's excess-property
   check applies to it.
4. One compiler run checks every file: `tsc --strict --exactOptionalPropertyTypes --noEmit
   --target es2022 --skipLibCheck`. Each diagnostic is mapped back to its case by file and line.

A group whose generation reports an error, or panics, is a generation error. A group whose
generated types do not compile (a diagnostic above the first case line) is invalid TypeScript.
Both are failures, listed by group, and their cases are not counted.

## Running it

    cd conformance/ts && npm ci              # once: TypeScript 7, pinned in package-lock.json
    cd conformance/suite && cargo run --release

It takes well under a second. The command prints the totals and writes:

- `results/suite.md`: a row per keyword file, the totals, then every unsound case (file, group,
  case, data, the compiler's first line), every invalid-TypeScript group and every generation
  error.
- `results/suite.json`: the same counts per file, with each unsound case's full compiler message.
- `out/`: the generated files, ignored by git. To see why a case failed, open its file or run the
  compiler on it alone.

Both results are written sorted and without times or paths, so a change to flowapi shows up as
a diff of `results/`. Commit them with the change that moved them.

## Reading the table

| Column | Meaning |
| --- | --- |
| Groups | Groups in the file, for every dialect. |
| Run | Those that apply to 2020-12 and are not `format-assertion`. |
| Gen. errors | Run groups flowapi refused or panicked on. |
| Invalid TS | Generated groups whose types do not compile. |
| Valid / Accepted / Sound % | Valid cases, those the type accepts, the share. |
| Invalid / Rejected / Precision % | Invalid cases, those the type rejects, the share. |

Percentages are rounded down, so 100.0 means every case.

## O3d and O5d: the decoders, both ways

A type may accept more than its schema; the decoders `flowapi rpc` prints for a JSON-RPC
protocol (`crates/flowapi-decode`) may not. Their oracles hold them to exactly what the schema
accepts, valid and invalid alike, with no list of exceptions.

[`suite-decode/`](suite-decode/) (O3d) takes every group of the same suite that O3 runs, compiles
its schema into a decoder (`decodeRoot`, with its `externalSchemas` as O3 adds them) and decodes
every case's data under Node in one run ([`suite-decode/src/run.mjs`](suite-decode/src/run.mjs)).
A valid case refused or an invalid case accepted is a failure. Groups tagged `format-assertion`
are left out as in O3, and the `format-*` files run, since the decoders read `format` as the
annotation 2020-12 makes it. A group whose schema uses a keyword the decoders do not check yet, or
names a meta-schema other than 2020-12's, is out of scope: counted and named by the generator's
own error. Any other error is a failure.

[`props-decode/`](props-decode/) (O5d) takes O5's random schemas from the same seed, 600 of them
with 12 values each, and compares flowschema's verdict on each value with the decoder's. A value
one accepts and the other refuses is a failure; a schema with a keyword flowschema does not check,
or the decoders do not check yet, is left out and counted.

    cd conformance/ts && npm ci              # once, as for O3
    cd conformance/suite-decode && cargo run --release     # `-- <file>…`: those files, nothing written
    cd conformance/props-decode && cargo run --release     # `-- <seed> [schemas]`: another sample

They write `results/suite-decode.md` and `results/props-decode.md` and exit 1 on any failure.
`scripts/check` does not run them yet; a change to the decoders runs both.

## O8: the SDK, run

`flowapi --sdk` prints functions, so its oracle runs them. [`sdk/run.mjs`](sdk/run.mjs) turns
each row of OpenAPI 3.2.1's "Style Examples" table ([`suites/style-examples.json`](suites/style-examples.json),
written from the pinned text by [`sdk/extract.mjs`](sdk/extract.mjs); `--check` says whether it is
stale) and each case of [`sdk/cases.json`](sdk/cases.json) into an operation, generates the SDK,
type-checks and compiles it with the pinned TypeScript (`strict`, `exactOptionalPropertyTypes`),
and calls every request and response function under Node, comparing the strings exactly; a query
or a form body is also parsed back with WHATWG's `URLSearchParams`, a path percent-decoded. The
table's path parameter sits after a literal `x` in its segment (`/s<line>p/x{color}`): the table
is about the expansion, and a whole segment its undefined column leaves empty or `.` is refused. The
cases are the specification's own examples (Appendix C, the Parameter Object Examples) and the
pitfalls other generators' tests and changelogs show they fixed; each names the requirements it
covers, which the ledger reads. Some are refusals: a value the SDK must not write (a CR, LF or
NUL in a header or a `style: cookie` cookie, a path segment left empty or made `.` or `..`, NaN or
an infinity, written `{ "$number": "NaN" }` since JSON has none) expects
`refused: { location, parameter, reason }`. A case runs in 3.0.4, 3.1.2 and 3.2.1 unless it names its
versions (Swagger 2.0's `collectionFormat`, 3.2's `cookie` and `querystring`). `--corpus` also
generates the SDK of GitHub's, Stripe's and Cloudflare's descriptions (`bench/data`, from
`bench/corpus/fetch.sh`) and type-checks each.

    cargo build --release && node conformance/sdk/run.mjs --corpus

It writes `results/sdk.md` and exits 1 on any difference. Without `--corpus` (as `scripts/check`
runs it) it checks and prints and leaves the file as the last whole run wrote it.

The Rust SDK (`flowapi --target rust --sdk`) has its own run, [`sdk-rust/`](sdk-rust/), a crate
outside the workspace. It makes the same descriptions from the same table and cases, plus its own
([`sdk-rust/cases.json`](sdk-rust/cases.json): numbers as JavaScript writes them, integers past
2^53 and past `i64`, enums, a struct's member order, a media range's body), generates each version's SDK with
the flowapi crates into one generated crate with the SDKs kept by
`crates/flowapi-rust/tests/sdk.rs`, builds it once (`-j 1`; a warning about it is a difference),
and runs every call, comparing as `run.mjs` does. An object with no named properties is a
`BTreeMap` in Rust, its members in key order: the calls that changes are held to
[`sdk-rust/order.json`](sdk-rust/order.json). The TypeScript SDK takes a form body's Encoding
Objects with the body (its client passes the description's); the Rust SDK prints them from the
description, so a call whose `encoding` differs from its case's runs against an operation of its
own, `c<i>e<j>`, with the call's Encoding Objects written in. Swagger 2.0's `formData` parameters
are given as the form body they are lifted into. Its `corpus` binary times generating the SDK of
GitHub's, Stripe's and Cloudflare's descriptions (never compiled: rustc needs more than 16 GB for GitHub's types)
and, with `--build`, builds Slack's under `/usr/bin/time -v`.

    cd conformance/sdk-rust && cargo run --release -j 1 --bin sdk-rust
    cd conformance/sdk-rust && cargo run --release -j 1 --bin corpus -- --build

They write `results/sdk-rust.md` (exit 1 on any difference) and `results/sdk-rust-corpus.md`.

## O9: MCP, the Model Context Protocol

[`suites/mcp/`](suites/mcp/SOURCE.md) holds each MCP revision as MCP publishes it: `schema.json`,
which flowapi reads, `schema.ts`, the source that JSON Schema is generated from, and the examples
a revision ships (one directory per type). [`mcp/run.mjs`](mcp/run.mjs) generates both targets
from every `schema.json`:

- **TypeScript, against `schema.ts`.** For every type both files export, tsc checks that a value
  of the official type is a value of ours (sound) and the reverse (precise). TypeScript's `object`
  is read as `{ [key: string]: unknown }`, a JSON object, as `{"type": "object"}` says: `object`
  admits arrays too, which the JSON Schema does not.
- **Rust, built and run.** One crate with a module per revision, built with no warning (MCP's large
  unions under `clippy::large_enum_variant`, not boxed by a guess at their size), and every example
  read into its type and written back equal by JSON's equality.

Where MCP's own two files disagree, flowapi follows `schema.json`; the types that are then not
sound against `schema.ts` are listed in [`mcp/known.json`](mcp/known.json) with why (2026-07-28:
`JSONValue` lost `null` on its way to `schema.json`). The run fails when that set changes either
way, when a type is missing, or when an example is not read back.

    cargo build --release && node conformance/mcp/run.mjs

It writes `results/mcp.md`.

## O10: a protocol read alike in TypeScript and Rust

`rpc-pairs/run.mjs` takes values of ACP and each of them with one node changed, thousands in all, and
reads every one by the TypeScript decoders, which accept exactly what the schema and the protocol's
tolerance rules do, and by the Rust types. A value the decoders accept must be read by Rust, into the
same value. Where a Rust type is wider than its schema (no type states `minItems`), Rust may read a
value the decoders refuse, or keep a part they drop; the run counts both.
