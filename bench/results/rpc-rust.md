# Reading ACP's messages in Rust

Written by `cargo run --release` in `bench/rpc-rust`; do not edit. 2026-12-23, Apple M5, rustc 1.100.0 (0ef1bc386 2026-11-09).

The 16 messages of `bench/decode/stream.json`, ACP v2's `session/update`, 268 bytes each on average as whole messages. "Params" is the notification's params read from their text; "message" is the whole JSON-RPC message, the method told and the params read. ACP's own types are `agent-client-protocol-schema` 1.26.1; both are of the same schema, and both read a field it says to in spite of its value. The best of 7 rounds of 3000 passes over the stream, after a warm-up.

| Read by | params | message |
| --- | ---: | ---: |
| flowapi's module | 535 ns | 689 ns |
| ACP's own Rust types | 863 ns | 1277 ns |
| serde_json, into a `Value` | 696 ns | 867 ns |

A request made, read by the other side, answered and the answer read (`session/new`): 661 ns, both peers' work together.
