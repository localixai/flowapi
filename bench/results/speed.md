# flowapi against the other generators

2026-12-15, flowapi 0.5.0 (48eba59, with changes not committed), rustc 1.100.0 (0ef1bc386 2026-11-09), on Apple M5, 10 cores, 25.8 GB, macOS 26.6.2, Darwin 25.6.0.
Against openapi-typescript 7.13.0 and @hey-api/openapi-ts 0.99.0 (its `@hey-api/typescript` plugin alone) with TypeScript 5.9.3, on Node.js v25.6.1.
Each tool is run as a fresh process, the whole process timed; the time is the median of 5 rounds. Memory is the process's peak resident set. Outputs are type-checked by TypeScript 7.0.2 as `tsc --ignoreConfig --strict --exactOptionalPropertyTypes --noEmit --target es2022 --skipLibCheck`.

## Time

| Description | Size | `flowapi` | `openapi-typescript` | `hey-api` | flowapi faster than the fastest other by |
| --- | ---: | ---: | ---: | ---: | ---: |
| slack | 999 KB | 11 ms | 253 ms | 278 ms | 23.1x |
| twilio | 1.4 MB | 7.7 ms | 260 ms | 312 ms | 33.9x |
| digitalocean | 1.9 MB | 28 ms | failed | failed | - |
| stripe | 8.3 MB | 44 ms | 754 ms | 2.99 s | 17.1x |
| github | 14.3 MB | 80 ms | 1.19 s | 1.32 s | 15.0x |
| cloudflare | 29.8 MB | 219 ms | 2.49 s | 3.67 s | 11.4x |

## Each description

| Description | Tool | Time | Peak memory | Output | Type-checks |
| --- | --- | ---: | ---: | ---: | --- |
| slack | `flowapi` | 11 ms | 10 MB | 261 KB | yes |
| slack | `openapi-typescript` | 253 ms | 191 MB | 464 KB | yes |
| slack | `hey-api` | 278 ms | 242 MB | 308 KB | yes |
| twilio | `flowapi` | 7.7 ms | 11 MB | 456 KB | yes |
| twilio | `openapi-typescript` | 260 ms | 201 MB | 823 KB | yes |
| twilio | `hey-api` | 312 ms | 302 MB | 621 KB | yes |
| digitalocean | `flowapi` | 28 ms | 16 MB | 759 KB | yes |
| digitalocean | `openapi-typescript` | failed | | | |
| digitalocean | `hey-api` | failed | | | |
| stripe | `flowapi` | 44 ms | 46 MB | 2.9 MB | yes |
| stripe | `openapi-typescript` | 754 ms | 431 MB | 4.6 MB | yes |
| stripe | `hey-api` | 2.99 s | 756 MB | 3.5 MB | yes |
| github | `flowapi` | 80 ms | 70 MB | 3.2 MB | yes |
| github | `openapi-typescript` | 1.19 s | 542 MB | 7.4 MB | yes |
| github | `hey-api` | 1.32 s | 717 MB | 4.5 MB | yes |
| cloudflare | `flowapi` | 219 ms | 156 MB | 8.1 MB | yes |
| cloudflare | `openapi-typescript` | 2.49 s | 975 MB | 16.2 MB | no (5 errors) |
| cloudflare | `hey-api` | 3.67 s | 1238 MB | 10.3 MB | yes |

## What failed

- digitalocean, `openapi-typescript`: exited with 1: ✘  Can't resolve $ref: ENOENT: no such file or directory 'bench/data/models/domain_record_types.yml' at #/paths/~1v2~1domains~1{domain_name}~1records/post/requestBody/content/application~1json/schema/discriminator/mapping/A
✘  Can't resolve $ref: ENOENT: no such file or directory 'bench/data/models/domain_record_types.yml' at #/paths/~1v2~1domains~1{domain_name}~1records/post/requestBody/content/application~1json/schema/discriminator/mapping/AAAA
✘  Can't resolve $ref: ENOENT: no such file or directory 'bench/data/models/domain_record_types.yml' at #/paths/~1v2~1domains~1{domain_name}~1records/post/requestBody/content/application~1json/schema/discriminator/mapping/CAA
✘  Can't resolve $ref: ENOENT: no such file or directory 'bench/data/models/domain_record_types.yml' at #/paths/~1v2~1domains~1{domain_name}~1records/post/requestBody/content/application~1json/schema/discriminator/mapping/CNAME
- digitalocean, `hey-api`: exited with 1: if (error instanceof Error) throw new JobError("", {
JobError
originalError: {
error: Error: Symbol finalName has not been resolved yet for ~ Symbol#54 ""
- cloudflare, `openapi-typescript`, type errors: ../../../private/tmp/flowapi-bench/bench/data/out/openapi-typescript/cloudflare.ts(70987,9): error TS2502: 'brapi_CrawlJsonValue' is referenced directly or indirectly in its own type annotation.
