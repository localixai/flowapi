#!/bin/sh
# Every benchmark, in one run: the competitors installed and the corpus fetched if they are
# missing (each file checked against corpus/corpus.tsv), flowapi's release build, then `speed`
# writing results/speed.json and results/speed.md, and the results held to budgets.json by
# `check` (the decoders' run beside `speed`), then the README's chart and picture (`charts`, `shots`, into ../assets/). Arguments go to `speed` (`--quick` for one round, `--rounds N`). A figure published
# anywhere is copied from results/; nothing else is. Nothing else should run meanwhile.
set -eu
cd "$(dirname "$0")"
[ -d competitors/node_modules ] || (cd competitors && npm ci --no-audit --no-fund)
corpus/fetch.sh
(cd .. && cargo build --quiet --release)
cargo build --quiet --release --bins
target/release/speed "$@"
# The decoders of a JSON-RPC protocol against the zod validator of ACP's own SDK: the test writes
# the decoders the run loads (decode/run.mjs, results/decode.json).
(cd .. && cargo test --quiet -p flowapi-decode --test protocol && node bench/decode/run.mjs)
# A protocol's messages in Rust against ACP's own types (rpc-rust, results/rpc-rust.json).
(cd rpc-rust && cargo run --quiet --release)
target/release/check
# The README's pictures, drawn from what was just measured and from the oracles' last results
# (../conformance/results/compare.json): the comparison chart, and what flowapi prints.
target/release/charts
target/release/shots
