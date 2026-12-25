# Changelog

## 0.7.0 — 2026-12-25

- `bin/flowapi` runs flowapi 0.7.0.
- The skills no longer let an agent run any shell command or install any npm package without asking.
  The judge's `--generate "<command>"` is gone (`FLOWAPI_PLUGIN_FLOWAPI` in the environment still
  names another flowapi), and only `npm install --no-audit --no-fund` and `npm pack --dry-run`, with no
  package named, run unasked. Text in an API's description could have talked an agent into either.
- `/flowapi:sdk` and `/flowapi:update` given a URL download the description into the SDK's folder
  first. They offered to keep the URL, which no command reads.

## 0.6.0 — 2026-12-23

- `bin/flowapi` runs flowapi 0.6.0. The `flowapi` skill knows that a JSON-RPC protocol is written in
  Rust too (`flowapi rpc --target rust`), all of it or the methods a program names (`--only`).

## 0.5.0 — 2026-12-15

- `bin/flowapi` runs flowapi 0.5.0. The `flowapi` skill knows that a JSON Schema of definitions
  alone, as MCP's `schema.json` is, gives a type per definition. Its references are the docs of
  0.5.0.

## 0.4.0 — 2026-12-01

- The `flowapi` skill knows `flowapi rpc`: when a JSON-RPC protocol's module fits, `--extend` and
  `--as`, and how the person's code uses the peer. `bin/flowapi` runs flowapi 0.4.0, the first
  with `rpc`. Its references carry the README's JSON-RPC section, the
  decoders' conformance and the npm package's `rpc`. The `sdk` skill sends a JSON-RPC protocol to
  it.

## 0.3.0 — 2026-11-26

- The plugin, on flowapi 0.3.0, as a Claude Code plugin and an Agent Plugins 1.1.0 core package
  in one folder, installed from flowapi's repository (`flowapi@flowapi`).
- The `flowapi` skill: how to use flowapi, with flowapi's own docs as its references, copied by
  `scripts/docs.mjs` and held to their sources by a test.
- The `sdk` skill (`/flowapi:sdk`): summary, draft, config, check, generate, install, judge;
  the config's catalogue (`references/config.md`). `/flowapi:refine`, `update` and `release`;
  the read-only `sdk-reviewer` agent.
- `bin/flowapi`, flowapi at the version in `lib/flowapi-version` through `npx`, or
  `FLOWAPI_PLUGIN_FLOWAPI`.
- The guard hook, which refuses a hand edit of a file listed in `.flowapi/lock.json` (outside
  `src/lib/` and `examples/`) and of the lock itself: in Claude Code on Edit, Write, MultiEdit
  and NotebookEdit, in a core client on the `file.modify` tool profile.
- The judge, `bin/judge.mjs`, with steps 0-6 (determinism, typecheck, lint, build, dist types,
  package, test) and a JSON report; the lock's shape in `docs/lock.md`; an end-to-end test of the
  pipeline (`npm run test:e2e`).
