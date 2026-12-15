# Speed

How long flowapi takes on real API descriptions, and how much memory it uses, beside openapi-typescript and @hey-api/openapi-ts.

## How it was measured

Each tool ran as a fresh process, the whole process timed, five rounds each, on an Apple M5 with 10 cores under macOS 26.6. A time is the median of the five rounds; memory is the process's peak resident set. Every output was type-checked by TypeScript 7.0.2 with `--strict` and `--exactOptionalPropertyTypes`. The versions were openapi-typescript 7.13.0 and @hey-api/openapi-ts 0.99.0 (its `@hey-api/typescript` plugin alone), on Node.js 25.6.

## Time

| Description | Size | flowapi | openapi-typescript | @hey-api/openapi-ts |
| --- | ---: | ---: | ---: | ---: |
| Slack | 999 KB | **11 ms** | 253 ms | 278 ms |
| Twilio | 1.4 MB | **7.7 ms** | 260 ms | 312 ms |
| DigitalOcean | 1.9 MB | **28 ms** | failed | failed |
| Stripe | 8.3 MB | **44 ms** | 754 ms | 2.99 s |
| GitHub | 14.3 MB | **80 ms** | 1.19 s | 1.32 s |
| Cloudflare | 29.8 MB | **219 ms** | 2.49 s | 3.67 s |

## Memory and output

| Description | flowapi | openapi-typescript | @hey-api/openapi-ts |
| --- | ---: | ---: | ---: |
| Stripe | **46 MB** | 431 MB | 756 MB |
| GitHub | **70 MB** | 542 MB | 717 MB |
| Cloudflare | **156 MB** | 975 MB | 1238 MB |

flowapi's output type-checks for all six descriptions. openapi-typescript's output for Cloudflare's description has 5 type errors, and both other tools fail on DigitalOcean's.

## Where the numbers live

Every table here is copied from [bench/results/speed.md](https://github.com/localixai/flowapi/blob/main/bench/results/speed.md), which `bench/run.sh` writes. The limits flowapi's own times are held to are in [bench/budgets.json](https://github.com/localixai/flowapi/blob/main/bench/budgets.json). The other tools are pinned in `bench/competitors/`, so the run can be repeated. Earlier runs are kept as they were written in [bench/results/history/](https://github.com/localixai/flowapi/tree/main/bench/results/history).
