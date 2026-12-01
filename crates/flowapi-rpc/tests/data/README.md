# The JSON-RPC layer's test data

| File | What it is | SHA-256 |
| --- | --- | --- |
| `acp/v2.unstable.json` | ACP v2, the unstable draft: the Agent Client Protocol's schema as its SDK 2.9.1 publishes it (`schema/v2/schema.unstable.json`), copied from localixd's `crates/contracts/schema/acp-sdk/schema.unstable.json` | `dccabd97e7867822dfb086a5090771d4bdc44e795a9143306623bb0db20b6199` |
| `acp/v1.json` | ACP v1, stable, from the same release (`schema/v1/schema.json`), copied from `crates/contracts/schema/acp-sdk/v1.schema.json` there | `79fbeccc5cb5668259ee35ff7440ffd79eaf813742366ac06f707b98bbf789db` |
| `acp/LICENSE` | Their licence, Apache-2.0 | |
| `ext/localix.json` | Written here: an extension to ACP v2 in the same convention, the form localixd's `ai.localix` takes (methods by side with a `description`, `x-meta` with `in`, `x-errors`), cut down to one case of each | |

The ACP files are copied, not fetched, and replaced only whole, with their hashes here and the
counts in `tests/acp.rs` checked again.
