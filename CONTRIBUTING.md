# Contributing

```sh
scripts/check        # formatting, lints, tests, the WebAssembly builds, the oracles; --only NAME one check
bench/run.sh         # the benchmarks, then the run held to bench/budgets.json
```

## What a change has to keep

- **Sound by the specification.** A type accepts every value its schema accepts: 100% of the
  valid cases of the official JSON Schema Test Suite type-check against the types printed for
  them, under `strict` and `exactOptionalPropertyTypes` (`conformance/`, O3). Where a type cannot
  narrow as far as its schema, it is wider and says so; it is never narrower.
- **Decoders exact.** A decoder that `flowapi rpc` prints accepts every value its schema accepts
  and refuses every other: no failure on the suite's cases either way (O3d) and agreement with
  flowschema on every random value (O5d). A keyword the decoders do not check yet is an error when
  the module is written, never a decoder that lets it through. `scripts/check` runs both
  (`--only o3d`, `--only o5d`) and the decoders' own tests (`--only decode`).
- **Nothing dropped in silence.** Every keyword of every dialect is read: given a type, recorded
  as one the type does not check, or named an annotation.
- **Precise where the language allows.** The share of the suite's invalid cases the types reject
  never falls.
- **The same bytes for the same input**, on every machine and every run.
- **Fast and small on the largest descriptions.** The budgets are in
  [bench/budgets.json](bench/budgets.json); figures come only from `bench/results/`.
- **No panic, no `unsafe`, no I/O in the core.** The lints in `Cargo.toml` and
  `crates/flowapi/tests/repo.rs` hold them.

The rules, with their ids, are in [AGENTS.md](AGENTS.md).

## Releases

A change a user can see adds a line under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md). A tag
`v<version>`, the version in `Cargo.toml` and `npm/package.json`, makes the release: the checks run
on it, then the GitHub release is made and the npm package published
([release.yml](.github/workflows/release.yml)).
