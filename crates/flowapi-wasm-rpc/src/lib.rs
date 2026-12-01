//! The npm package's third WebAssembly module, `flowapi-rpc.wasm`: `flowapi-wasm` built with its
//! `rpc` feature, so it has every export of the first module and `flowapi_rpc`, a JSON-RPC
//! protocol in the ACP convention written as a TypeScript module (its types, method tables,
//! decoders and peer). The package loads it only when `rpc` is first used: a host that generates
//! types or an SDK never downloads it, and the decoders' printer it carries never weighs on them.
//! The exports and all their code are `flowapi-wasm`'s; this crate only links them into a module
//! of its own.

pub use flowapi_wasm::{generate, references, rpc};
