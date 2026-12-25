<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <img src="assets/logo-light.svg" width="72" height="72" alt="flowapi">
  </picture>
</p>

<h1 align="center">flowapi</h1>

<p align="center">
  <strong>Types from API descriptions that follow the specification</strong>
</p>

<p align="center">
  A code generator for OpenAPI (Swagger 2.0 to 3.2) and JSON Schema: TypeScript or Rust types,
  request and response functions, or a whole TypeScript SDK. It also turns a JSON-RPC protocol
  into a typed client or server. Every value a schema accepts, its type accepts: checked on the
  official JSON Schema Test Suite.
</p>

<p align="center">
  <a href="https://github.com/localixai/flowapi/actions/workflows/ci.yml"><img src="https://github.com/localixai/flowapi/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://www.npmjs.com/package/@localix-ai/flowapi"><img src="https://img.shields.io/npm/v/@localix-ai/flowapi?color=black&label=npm" alt="npm version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License"></a>
  <a href="https://buymeacoffee.com/localix"><img src="https://img.shields.io/badge/Buy%20us%20a%20coffee-black?logo=buymeacoffee&logoColor=white" alt="Buy us a coffee"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#measured">Measured</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://localix.ai/flowapi/docs">Docs site</a>
</p>

<p align="center">
  <img src="assets/output-dark.png" alt="An OpenAPI description beside the TypeScript flowapi prints for it: Pet with its described id, the kind as a union of literals, tags as a non-empty tuple, owner as a string or null, x- extensions as a template literal index signature; GetPet's path parameter and 200 response; and Paths" width="860">
</p>

A generated type that refuses a value the API really sends breaks the build for no reason, and one
that prints invalid TypeScript breaks it outright. flowapi holds its types to the specification
instead: on the official test suite they accept every valid value, reject more of the invalid
ones than the two generators measured beside it, and never print broken output
([Measured](#measured)).

## Quick start

1. Make types from a description, JSON or YAML (files a relative `$ref` names are read too):

   ```sh
   npx @localix-ai/flowapi openapi.json -o types.ts
   ```

2. Add a function that writes each operation's request and one that reads its response:

   ```sh
   npx @localix-ai/flowapi openapi.json --sdk -o api.ts
   ```

3. Send the request with any HTTP client; the output imports nothing:

   ```ts
   const r = getPetRequest({ path: { id: 7 }, query: { tags: ['a b', 'c'] } })
   // { method: 'GET', path: '/pets/7', query: 'tags=a%20b&tags=c', headers: {} }
   const res = await fetch(base + r.path + (r.query && '?' + r.query), r)
   const out = getPetResponse(res.status, Object.fromEntries(res.headers), await res.text())
   if (out.response === '200') out.body // Pet, parsed from JSON
   ```

<details>
<summary><strong>The Rust command, and the crates</strong></summary>

The crates are not on crates.io. Install the command from a release tag:

```sh
cargo install --locked --git https://github.com/localixai/flowapi --tag v0.7.0 flowapi-cli
flowapi openapi.json -o types.ts
```

It prints the same bytes as the npm package. A Rust program takes the crates at the same tag:

```toml
[dependencies]
flowapi = { git = "https://github.com/localixai/flowapi", tag = "v0.7.0" }
flowapi-ts = { git = "https://github.com/localixai/flowapi", tag = "v0.7.0" }
```

</details>

<details>
<summary><strong>In Claude Code, or any Agent Plugins client</strong></summary>

```sh
claude plugin marketplace add localixai/flowapi
claude plugin install flowapi@flowapi
```

The plugin gives an agent flowapi's docs as a skill and `/flowapi:sdk`, which makes an SDK
repository and checks it with a judge. Node 20 or newer must be on `PATH`. More in
[plugins/flowapi/README.md](plugins/flowapi/README.md).

</details>

## What it does

| Feature | What you get |
| --- | --- |
| **Types** | One type per component schema and per operation, and `Paths`, in TypeScript or Rust (`--target rust`, serde). Swagger 2.0 is read into the same types as 3.x. |
| **Request and response functions** | `--sdk`: `<op>Request` writes a request by each parameter's style and the body's media type, multipart included; `<op>Response` reads the answer. No HTTP library, no I/O. |
| **A whole SDK** | `flowapi generate` writes a TypeScript client package from a short `flowapi-sdk.yml`: resources, auth, retries, pagination, a mock server, tests, a README and CI. |
| **Help for the config** | `summary`, `config draft` and `config check` read the description, so a person or an agent writing the config does not have to. |
| **JSON-RPC protocols** | `flowapi rpc` turns a protocol in ACP's convention into types, method tables, a peer with no I/O and decoders that accept exactly what each schema accepts; with `--target rust`, into a Rust module with the same peer. |
| **Diagnostics** | Every error names the document, the line and column, and a code; an error writes nothing. |

## Example: an SDK repository for your API

From a description to a package that builds, lints and passes its tests against a mock server:

```sh
# A folder of its own: the repository has a README.md, a package.json and more
mkdir my-sdk && cp openapi.json my-sdk/ && cd my-sdk
spec=openapi.json

# 1. What the description holds: operations, pagination, auth, in compact JSON
npx @localix-ai/flowapi summary $spec

# 2. A first config: every operation in a resource, every security scheme listed
npx @localix-ai/flowapi config draft $spec -o flowapi-sdk.yml

# 3. Rename resources and methods in flowapi-sdk.yml, then check it against the description
npx @localix-ai/flowapi config check flowapi-sdk.yml

# 4. The repository: client, mock server, a test per resource, README, CI
npx @localix-ai/flowapi generate flowapi-sdk.yml --out .

# 5. Its own checks: build, lint, the tests against the mock
npm install && scripts/check
```

- In CI, `generate --check` exits 1 when the repository would differ from what is committed.
- A generated file changed by hand stops the next `generate`; `src/lib/` and `examples/` are yours.
- [A whole SDK](https://localix.ai/flowapi/docs/client) covers the config, the client and auth.

## How it works

```mermaid
flowchart LR
  desc["OpenAPI · Swagger 2.0<br/>JSON Schema"] --> core["Core<br/>a graph of types"]
  proto["JSON-RPC protocol"] -->|"its types"| core
  core --> ts["TypeScript<br/>types · --sdk"]
  core --> rust["Rust<br/>serde types · --sdk"]
  core --> sdk["SDK layer<br/>config · client · repository"]
  proto -->|"methods by side"| mod["TypeScript module<br/>peer · decoders"]
```

The core reads the documents into a graph of types that belongs to no language, then each target
prints it. Nothing below the command reads a file or opens a socket, so the same code runs as the
Rust command and, compiled to WebAssembly, as the npm package, with the same output byte for byte.
The layers are in [LAYOUT.md](LAYOUT.md), the rules (G1 to G13) in [AGENTS.md](AGENTS.md).

## Measured

<p align="center">
  <img src="assets/compare-dark.png" alt="flowapi beside openapi-typescript and hey-api: valid values accepted on the official JSON Schema Test Suite (100% against 90.6% and 94.6%), invalid values rejected (69.0% against 51.4% and 42.2%), broken output (0 against 56 and 7 groups), and the time to generate Slack's, Stripe's, GitHub's and Cloudflare's descriptions, peak memory on Cloudflare's and how many outputs type-check" width="860">
</p>

Each schema of the official JSON Schema Test Suite (draft 2020-12) becomes a type, and each test
value is handed to the TypeScript compiler as a literal of it. A valid value refused means the
type is wrong.

| Generator | Valid accepted | Invalid rejected | Failed to generate | Invalid TypeScript |
| --- | ---: | ---: | ---: | ---: |
| flowapi 0.5.0 | **100.0%** | **69.0%** | 0 | 0 |
| openapi-typescript 7.13.0 | 90.6% | 51.4% | 7 | 49 |
| @hey-api/openapi-ts 0.99.0 | 94.6% | 42.2% | 7 | 0 |

<sub>Source: [`conformance/results/suite.md`](conformance/results/suite.md) and
[`compare.md`](conformance/results/compare.md), made by the suite oracle in
[`conformance/`](conformance/README.md).</sub>

Time to generate, each tool a fresh process, the median of five rounds on an Apple M5:

| Description | Size | flowapi | openapi-typescript 7.13 | @hey-api/openapi-ts 0.99 |
| --- | ---: | ---: | ---: | ---: |
| Slack | 999 KB | **11 ms** | 253 ms | 278 ms |
| Stripe | 8.3 MB | **44 ms** | 754 ms | 2.99 s |
| GitHub | 14.3 MB | **80 ms** | 1.19 s | 1.32 s |
| Cloudflare | 29.8 MB | **219 ms** | 2.49 s | 3.67 s |

<sub>Source: [`bench/results/speed.md`](bench/results/speed.md), made by `bench/run.sh`; the
budgets it is held to are in [`bench/budgets.json`](bench/budgets.json); earlier runs, as they were
written, in [`bench/results/history/`](bench/results/history/).</sub>

The JSON-RPC decoders decode all 1314 of the suite's cases as it marks them, valid and invalid
([`suite-decode.md`](conformance/results/suite-decode.md)), and on ACP's `session/update` a
decoder takes 86 ns against 15,158 ns for the zod validator of ACP's own SDK, 176 times faster
([`decode.md`](bench/results/decode.md)). In Rust, the generated peer reads a whole message in 689 ns
against 1,277 ns for ACP's own Rust types ([`rpc-rust.md`](bench/results/rpc-rust.md)). Both peers
are held to every statement of JSON-RPC 2.0 they answer for. How each check works, and the random schemas and OAI
examples past the suite: [Conformance](https://localix.ai/flowapi/docs/conformance).

## Use

The npm package (`npx @localix-ai/flowapi`) and the Rust command (`flowapi`) take the same
arguments, but for `--target rust`: the package writes TypeScript, and Rust types come from the
Rust command (`cargo install --locked --git https://github.com/localixai/flowapi --tag v0.7.0
flowapi-cli`).

| Command | What it does |
| --- | --- |
| `flowapi <description> -o types.ts` | TypeScript types |
| `flowapi <description> --target rust -o types.rs` | Rust types for serde |
| `flowapi <description> --sdk -o api.ts` | The types and a request and a response function per operation |
| `flowapi summary <description>` | The operations in compact JSON, with the pagination each seems to have |
| `flowapi config draft <description>` | A first SDK config, `flowapi-sdk.yml` |
| `flowapi config check flowapi-sdk.yml` | Every issue of the config at once: code, JSON Pointer, YAML line, hint |
| `flowapi generate flowapi-sdk.yml --out .` | The SDK's whole repository; `--check` in CI |
| `flowapi rpc <protocol> --as client -o src/acp` | A JSON-RPC protocol's TypeScript module, for one side or both |
| `flowapi rpc <protocol> --target rust -o src/acp` | The same protocol as a Rust module, with a peer that does no I/O |

`flowapi --help` lists every flag. From code, `generate`, `rpc` and the config commands are
functions of the npm package: [npm/README.md](npm/README.md).

## Documentation

| Doc | What it covers |
| --- | --- |
| [Getting started](https://localix.ai/flowapi/docs/getting-started) | The install, what is printed, which descriptions it reads, YAML and `$ref` |
| [The SDK](https://localix.ai/flowapi/docs/sdk) | `--sdk` in TypeScript and Rust: parameters, bodies, multipart, responses, what it refuses to write |
| [A whole SDK](https://localix.ai/flowapi/docs/client) | `flowapi-sdk.yml`, the client's servers, retries and redirects, authentication, `generate` |
| [JSON-RPC protocols](https://localix.ai/flowapi/docs/json-rpc) | `flowapi rpc`: what it reads, the module, the peer, the decoders |
| [Conformance](https://localix.ai/flowapi/docs/conformance) | How the types are held to the specification, and the one TypeScript limit |
| [Speed](https://localix.ai/flowapi/docs/speed) | Every description, time and peak memory in the benchmark |
| [npm package](npm/README.md) | The API, the three WebAssembly modules, bundlers |
| [Agent plugin](plugins/flowapi/README.md) | The skills, `/flowapi:sdk` and its judge, the guard hook |
| [Changelog](CHANGELOG.md) | What changed in each release |

## FAQ

<details>
<summary><strong>Why does a type accept values its schema refuses?</strong></summary>

TypeScript has no type for some keywords, such as `pattern`, `minimum` or `uniqueItems`. There the
type is wider than the schema, and a comment above it names the keywords it does not check. A type
is never narrower: that is the soundness the suite measures. Where you need the exact check at run
time, the decoders `flowapi rpc` writes accept exactly what the schema accepts.

</details>

<details>
<summary><strong>Does <code>--sdk</code> know the base URL and authentication?</strong></summary>

No: `--sdk` writes and reads requests, and the base URL and credentials are yours to add.
`flowapi generate` writes a client that reads `servers`, `securitySchemes` and `security` and sends
the credentials itself: see [A whole SDK](https://localix.ai/flowapi/docs/client).

</details>

<details>
<summary><strong>Which descriptions does it read?</strong></summary>

Swagger 2.0, OpenAPI 3.0, 3.1 and 3.2, and JSON Schema 2020-12 (drafts 4 to 2019-09 by their
`$schema`), as JSON or YAML, with `$ref` across files. A JSON-RPC protocol is a JSON Schema
2020-12 document in ACP's convention. Details in
[Getting started](https://localix.ai/flowapi/docs/getting-started#which-descriptions).

</details>

## Support

flowapi is free and made by a small lab without investors. If it saves you time, you can
[buy us a coffee](https://buymeacoffee.com/localix).

Questions and bugs: [open an issue](https://github.com/localixai/flowapi/issues). A security
problem: privately, as [SECURITY.md](SECURITY.md) says, never in a public issue.

## Contributing

Start with [AGENTS.md](AGENTS.md): the rules (G1 to G13), each with its id, and the checks.
[LAYOUT.md](LAYOUT.md) has the layers, [CONTRIBUTING.md](CONTRIBUTING.md) what a change has to keep.

## License

[MIT](LICENSE).

<p align="center">
  <sub>Made by <a href="https://localix.ai">Localix Lab</a> · Exploring what's next, and making it.</sub>
</p>
