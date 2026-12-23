# Benchmark

What it costs to turn a large real API description into TypeScript types, measured the same way
for the `flowapi` command and for the two generators most projects use,
[openapi-typescript](https://github.com/openapi-ts/openapi-typescript) and
[@hey-api/openapi-ts](https://github.com/hey-api/openapi-ts). This is what flowapi is held to:
[`budgets.json`](budgets.json) states the rules, `cargo run --release --bin check` fails when a run
breaks one, and every run's results are committed under [`results/`](results/), written by the
programs here, never by hand.

The latest numbers: [`results/speed.md`](results/speed.md).

A crate of its own, outside the workspace: neither the other generators nor the corpus reach a
build of flowapi.

## What is measured

| Program | What it runs | Results |
| --- | --- | --- |
| `speed` | Each description of the corpus through each generator, every run a fresh process: its wall time, its peak memory, the size of what it wrote, and whether that output type-checks | `speed.json`, `speed.md` |
| `check` | The committed `results/` held to [`budgets.json`](budgets.json) | (its exit code) |
| `phases` | The time of each stage of flowapi (parse, index, graph, lower, names, emit) on one description, in process | (printed) |
| `competitors/sdk.mjs` | Writing 100,000 requests a round with the SDK flowapi generates (`--sdk`) against openapi-fetch's serializers (pinned in `competitors/package.json`), on the same three operation shapes, each pair first checked to write the same request; one Node process, sequential, the median of 5 rounds | `sdk.md` |

## The corpus

[`corpus/corpus.tsv`](corpus/corpus.tsv) lists each description with the commit it is taken at and
the sha256 and size of the JSON measured; [`corpus/fetch.sh`](corpus/fetch.sh) fetches them into
`data/`, which git ignores, and fails on any file whose hash differs.

| Name | Description | Source |
| --- | --- | --- |
| `slack` | Slack's Web API, OpenAPI 3.0 | APIs-guru's openapi-directory, YAML |
| `twilio` | Twilio's API (2010), OpenAPI 3.0 | APIs-guru's openapi-directory, YAML |
| `digitalocean` | DigitalOcean's API v2, OpenAPI 3.0 | APIs-guru's openapi-directory, YAML |
| `stripe` | Stripe's API, OpenAPI 3.0 | stripe/openapi, `openapi/spec3.json` |
| `github` | GitHub's REST API, OpenAPI 3.0 | github/rest-api-description, `api.github.com.json` |
| `cloudflare` | Cloudflare's API, OpenAPI 3.0 | cloudflare/api-schemas, `openapi.json` |

APIs-guru keeps its descriptions as YAML only, and flowapi reads JSON, so `fetch.sh` converts
those three with [`competitors/yaml2json.mjs`](competitors/yaml2json.mjs) (the `yaml` package at
its pinned version); both the YAML and the JSON are pinned by hash, and every generator reads the
same JSON. A file is copied from a local clone of its repository when one is checked out at the
pinned commit (`CLONES`, by default the workspace's reference clones), else downloaded from
raw.githubusercontent.com at that commit.

DigitalOcean's description, as APIs-guru keeps it, still names files of DigitalOcean's own
repository in its `discriminator.mapping` values (`models/*.yml`), which were not brought along. A
generator that follows those names as references fails on it; the results record each failure with
what the generator said, and the description is kept as it is, a real one.

## How

- **Where it runs.** From a folder no file-sync service watches (on macOS, not inside a Documents
  folder that iCloud syncs): such a service adds its own work to every file a tool writes, and that
  weighs most on the tool that finishes first. Nothing else should run meanwhile.

- **The generators.** `flowapi` is the release build of the command
  (`../target/release/flowapi <in.json> -q -o <out.ts>`, fat LTO, one codegen unit). The other two
  are pinned to exact versions in [`competitors/package.json`](competitors/package.json) and run
  by [`competitors/run.mjs`](competitors/run.mjs) through their documented Node APIs, each asked
  for types alone: openapi-typescript's `openapiTS` and `astToString` with its defaults, and
  hey-api's `createClient` with the `@hey-api/typescript` plugin and nothing else (no client, no
  SDK, no formatter), its `types.gen.ts` kept.
- **Time.** Each run is a fresh process, timed from before it is started to when it is reaped,
  so a Node tool's start-up is counted, as its user pays it. `speed` runs each generator 5 times
  on each description and keeps the median; `--quick` runs it once. Runs are sequential, one
  process at a time, and the machine should be otherwise idle.
- **Memory** is the peak resident set of the process, as the kernel accounts for it (`ru_maxrss`
  of `wait4`). Read this way on Linux and macOS; the results are taken on Linux.
- **Type-checks.** Each output is checked by the TypeScript compiler of the conformance harness
  (`../conformance/ts`, TypeScript 7) as
  `tsc --ignoreConfig --strict --exactOptionalPropertyTypes --noEmit --target es2022 --skipLibCheck <out.ts>`.
  When that compiler is not installed, the outputs are not checked, the results say so, and
  `check` fails the rule that needs it.
- **Failures.** A generator that exits with an error, writes nothing or runs past the time limit
  (5 minutes by default, `--timeout`) is recorded as failed with what it said, and the run moves
  on. A description no other generator finished counts for flowapi.
- **The machine** (processor, cores, memory, system) and every tool's version are written into the
  results with the figures.

Timings depend on the machine; the ratios between the generators move far less than the times do.

## Run

```sh
./run.sh                                       # everything: results/ written, then held to budgets.json
./run.sh --quick                               # the same, one round per generator and description
corpus/fetch.sh                                # the corpus alone, into data/
cargo run --release --bin speed -- --only stripe --quick    # one description, printed, nothing written
cargo run --release --bin check                # results/ held to budgets.json again
cargo run --release --bin phases -- data/github.json        # where flowapi's time goes
```

The decoders of a JSON-RPC protocol are timed by `decode/run.mjs`, which `run.sh` runs after
`speed`: decoding ACP's `session/update` beside `JSON.parse` and beside the zod validator ACP's
own TypeScript SDK checks it with (`@agentclientprotocol/sdk` and `zod`, pinned in
`competitors/`, the SDK at the release whose schema flowapi's tests hold). It writes
`results/decode.md` and `results/decode.json`. Alone, from the repository root, after
`cargo test -p flowapi-decode --test protocol`, which writes the decoders it loads.

The same stream in Rust is timed by `rpc-rust/` (`cargo run --release` there): a whole JSON-RPC
message read by the peer `flowapi rpc --target rust` prints, by ACP's own Rust types and into a
`serde_json::Value`, then a request and its answer. It writes `results/rpc-rust.md` and
`results/rpc-rust.json`.

`./run.sh` builds flowapi's release first (`cargo build --release` at the workspace root). The
competitors are installed with `npm ci` in `competitors/` when `node_modules` is missing; Node.js
22.18 or later.

## Budgets

| Rule | Holds |
| --- | --- |
| `flowapi-type-checks` | flowapi's output type-checks, strictly, on every description |
| `faster` | flowapi is at least 10x faster than the fastest other generator on every description |
| `memory` | flowapi's peak memory is no more than the leanest other generator's on every description |
| `decode-vs-zod` | flowapi's decoder for ACP's `session/update` is at least 50x faster than the ACP SDK's zod validator |
| `rpc-rust` | the Rust module of ACP reads a whole message at least 1.4x faster than ACP's own Rust types, and no slower than serde_json into a `Value` |

A number changes only together with its reason, in the change that moves it.

## Pictures

`charts` draws `../assets/compare-dark.svg` and `.png` (the README's chart) from `results/speed.json` and `../conformance/results/compare.json`; `shots` draws `../assets/output-dark.svg` and `.png` from `shots/pets.json` and the TypeScript the library prints for it. Both run at the end of `run.sh`; dark only, as every demo of the lab. Each panel has its own scale.
