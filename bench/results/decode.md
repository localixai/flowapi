# Decoding ACP's `session/update`

Written by `node bench/decode/run.mjs`; do not edit. 2026-12-01, Node.js v25.6.1, Apple M5, 10 cores, 25.8 GB.

16 messages of `bench/decode/stream.json`, 215 bytes each on average, each read by `JSON.parse` alone, then with the decoder flowapi prints for ACP v2's `session/update`, then with the zod validator ACP's TypeScript SDK 2.9.1 checks it with (`zUpdateSessionNotification`, zod 4.6.7), both from the same schema. "Alone" is the check on values already parsed. The best of 7 rounds of 4,000 passes over the stream, after a warm-up. Both accept every message of the stream.

| Read | per message | MB/s |
| --- | ---: | ---: |
| `JSON.parse` | 461 ns | 467 |
| `JSON.parse` and flowapi's decoder | 577 ns (+25%) | 373 |
| `JSON.parse` and ACP SDK's zod | 16037 ns (+3382%) | 13 |
| flowapi's decoder alone | 86 ns | |
| ACP SDK's zod alone | 15344 ns | |

flowapi's decoder alone is 178.0x faster than the SDK's zod alone.
