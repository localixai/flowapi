---
name: flowapi
description: How to use flowapi, which makes types from API descriptions - Swagger 2.0, OpenAPI 3.0 to 3.2 and JSON Schema into TypeScript or Rust (serde) types, optionally with request and response functions per operation (--sdk) - and writes a JSON-RPC protocol in the ACP convention as a typed TypeScript module for a client or a server (flowapi rpc - method tables, a peer with no I/O, decoders), from the command line or the npm API (@localix-ai/flowapi - generate, rpc, summary, configDraft, configCheck, configSchema). Use when asked for types or a client from an OpenAPI or JSON Schema description, for types, a client, a server or decoders of a JSON-RPC protocol such as ACP, to call flowapi or its npm package, or to read its diagnostics.
---

# flowapi

flowapi reads an API description into a graph of types and prints it as TypeScript or as Rust
(serde). Every value a schema accepts, its type accepts: where a language has no type for a
keyword (`pattern`, `minimum`, `uniqueItems`), the type is wider and a comment above it says
`Not checked by this type: pattern.` It reads Swagger 2.0, OpenAPI 3.0, 3.1 and 3.2 and JSON
Schema (2020-12 unless `$schema` names another draft), in JSON or YAML, with every file a
relative `$ref` names. `flowapi rpc` reads a JSON-RPC protocol written in the ACP convention (a
JSON Schema 2020-12 document with `x-methods` by side, `x-meta`, `x-errors`) and writes it as a
TypeScript module: the types, each side's method tables, a peer for either role and decoders
that accept exactly what each schema accepts.

## Which way

| The person needs | Use |
| --- | --- |
| Types only | `flowapi openapi.json -o types.ts` (`--target rust -o src/api.rs` for serde types) |
| Types and a function per operation that writes its request and one that reads its response, with no HTTP library | `--sdk` on the same command; Rust: `--target rust --sdk` |
| Types of a JSON Schema that holds only definitions, such as MCP's `schema.json` | The same command: a type per definition, by its key (`--target rust -o src/mcp.rs`) |
| A whole SDK repository: client classes per resource, retries, pagination, a mock server, tests, package, CI | The `sdk` skill (`/flowapi:sdk <description> [folder]` in Claude Code): `flowapi-sdk.yml`, then `flowapi generate` |
| Types from code (a build step, a browser, a bundler) | The npm API: `generate(text, { output })`, `generateFile(path)` from `@localix-ai/flowapi/node` |
| Types, a client or a server of a JSON-RPC protocol (ACP, or one written in its convention) | `flowapi rpc schema.json [--extend ext.json]... -o src/acp`; `--as client` (or the side's name) for one side alone, with decoders only for what it receives. In Rust, with the Rust command: `--target rust`, and `--only <method>`, repeated, for a program that speaks a few methods of a large protocol. From code: `rpc(documents, layers, { as })` with `readProtocol(path, extensions)` from `@localix-ai/flowapi/node` |

## Running it

- From npm, no install: `npx -y @localix-ai/flowapi openapi.json -o types.ts`. Inside this
  plugin, `${CLAUDE_PLUGIN_ROOT}/bin/flowapi` is that command at the version the plugin pins.
- The npm command prints TypeScript only. `--target rust` is the Rust command's:
  `cargo install --locked --git https://github.com/localixai/flowapi --tag v<version> flowapi-cli`.
- `flowapi --version` prints the version. Both commands print the same bytes for the same input.
- `rpc` is in flowapi 0.4.0 and later, so `bin/flowapi` runs it. A `flowapi` pointed at by
  `FLOWAPI_PLUGIN_FLOWAPI` has it when `flowapi --help` lists `rpc`.

## A JSON-RPC protocol

- Each `--extend` is read over the protocol, in order: it adds methods, `_meta` keys and error
  codes, and may not redefine one or add a side. Pass the extensions the person's side speaks.
- Use `--as <side>` when the code is one side only (a client of an agent is `--as client`): the
  module is smaller and its `createPeer` makes that side's peer alone. Without it, both sides.
- The module is generated: never edit it, write it again. The person's code imports
  `index.ts`, calls `createPeer({ as, to, handlers, notifications })` with a handler for every
  request its side handles (one left out does not compile; `createPartialPeer` answers the rest
  "method not found"), and wires the transport: `receive(frame)` or `receiveValue(message)` in,
  `subscribe(send)` or `drain()` out, `end()` when the transport closes.
- The peer decodes what arrives by default. Leave that on; `decoders: false` only where the
  person asks for it.
- For an open union (one with a catch-all branch for later variants) narrow with
  `isKnown<Name>(value)` before a `switch` on its tag.
- The "JSON-RPC protocols" page in [references/use.md](references/use.md)
  has the order of delivery, cancellation, `end` and `close`, and what the decoders apply.

## Diagnostics

Each is `error[<code>]: <message>` or `warning[<code>]: ...`, then `at <file>:<line>:<column>`,
on standard error. An error writes no output and exits 1; warnings write the output and exit 0
(`--quiet` hides them). From the npm API, `files` is empty when a diagnostic is an error, and each
diagnostic has `severity`, `code`, `message`, `uri`, `offset`, `line` and `column`
(`formatDiagnostic` prints it as the command does). Fix the description or the `$ref` the error
names; never edit the printed file, which says `Do not edit: generate again.`

## References

Read only the one the task needs:

- [references/cli.md](references/cli.md): every flag and subcommand of both commands, their help
  as printed.
- [references/use.md](references/use.md): what is printed, YAML, `$ref` resolution, the
  TypeScript and Rust `--sdk` functions (parameters, bodies, multipart, responses, the errors they
  refuse with), `summary` and `config`, `generate`'s repository and lock, and `rpc`'s module.
- [references/npm.md](references/npm.md): the npm package's API (`generate`, `load`,
  `summary`, `configDraft`, `configCheck`, `configSchema`, `repoFiles`, `repoPlan`, `rpc`,
  `readProtocol`), its three WebAssembly modules and bundlers.
- [references/conformance.md](references/conformance.md): how the types and the decoders are
  held to the specification, and the one TypeScript limit to know.
