<!-- generated from README.md by plugins/flowapi/scripts/docs.mjs: edit the source, not this file -->

## How it holds to the specification

For every schema in the official
[JSON-Schema-Test-Suite](https://github.com/json-schema-org/JSON-Schema-Test-Suite), flowapi prints
a type, and each test value is written as a literal of that type and handed to the TypeScript
compiler (`strict`, `exactOptionalPropertyTypes`). If the compiler refuses a valid value, the type
is wrong. If it refuses an invalid one, the type caught it.

| Draft 2020-12 | Result |
| --- | --- |
| Valid values accepted (soundness) | **100.0%** (779 of 779) |
| Invalid values rejected (precision) | 69.0% (373 of 540) |
| Groups that failed to generate, or printed invalid TypeScript | 0 of 409 |

From [conformance/results/suite.md](https://github.com/localixai/flowapi/blob/main/conformance/results/suite.md). The same measurement, each
schema wrapped as an OpenAPI 3.1 component and each tool run with its defaults
([conformance/results/compare.md](https://github.com/localixai/flowapi/blob/main/conformance/results/compare.md)):

| Generator | Valid accepted | Invalid rejected | Failed to generate | Invalid TypeScript |
| --- | ---: | ---: | ---: | ---: |
| flowapi 0.1.0 | **100.0%** | **69.0%** | 0 | 0 |
| openapi-typescript 7.13.0 | 90.6% | 51.4% | 7 | 49 |
| @hey-api/openapi-ts 0.99.0 | 94.6% | 42.2% | 7 | 0 |

TypeScript has no type for some keywords (`pattern`, `minimum`, `uniqueItems`). There the type
accepts more than the schema does, and a comment above it names the keywords it does not check.
Every keyword of every dialect is handled one of three ways: it becomes part of the type, it is
listed in that comment, or it is read as an annotation. The JSON reader is our own and passes
[JSONTestSuite](https://github.com/nst/JSONTestSuite).

The suite has a few hundred schemas, so two more checks look past it. Thousands of random
schemas and values are generated from fixed seeds; our own validator, flowschema (which passes
the whole suite), says which values are valid, and every valid one must type-check against
flowapi's type ([conformance/results/props.md](https://github.com/localixai/flowapi/blob/main/conformance/results/props.md)). And every valid
example description the OAI keeps beside its schemas generates and type-checks
([conformance/results/oai.md](https://github.com/localixai/flowapi/blob/main/conformance/results/oai.md)). A requirements ledger lists every
MUST, SHOULD and MAY of Swagger 2.0, OpenAPI 3.0.4, 3.1.2, 3.2.1, JSON Schema 2020-12 and the RFCs
the SDK's client follows (OAuth 2.0 and its bearer tokens, Basic, `multipart/form-data`, HTTP
semantics) that flowapi answers to, each held by a test or named as something a type cannot
state ([conformance/REPORT.md](https://github.com/localixai/flowapi/blob/main/conformance/REPORT.md)); those no test holds yet are listed in
[conformance/MISSING.md](https://github.com/localixai/flowapi/blob/main/conformance/MISSING.md).

One TypeScript limit shows in rare cases: an object literal with a key named like a member
every object inherits (`constructor`, `toString`) is checked against `Object`'s member when the
key is not declared, so `{ constructor: [0] }` can be refused by a type that allows it.

A type may be wider than its schema. The decoders `flowapi rpc` prints for a JSON-RPC protocol
([below](https://github.com/localixai/flowapi/blob/main/README.md#a-json-rpc-protocol-for-either-side)) may not: each must accept exactly what its schema
accepts, and the same suite holds them to that both ways. Every group that applies to 2020-12
becomes a decoder, every case's data is decoded under Node, and a valid case refused or an
invalid one accepted is a failure, with no list of exceptions
([conformance/results/suite-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/suite-decode.md)):

| Draft 2020-12, decoders | Result |
| --- | --- |
| Cases decoded as the suite marks them, valid and invalid | **1314 of 1314** |
| Groups run | 407 of 409 (the other two name a meta-schema the decoders do not read) |

O5's random schemas go through the decoders too: on 600 schemas with 12 values each, flowschema
and the decoders agree on all 7200 values
([conformance/results/props-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/props-decode.md)).

On ACP's `session/update`, 215 bytes a message on average, the decoder takes 86 ns, so
`JSON.parse` and the decoder together take 25% longer than `JSON.parse` alone. The zod validator
ACP's own TypeScript SDK 2.9.1 checks the same notification with, from the same schema, takes
15,344 ns: the decoder is 178 times faster
([bench/results/decode.md](https://github.com/localixai/flowapi/blob/main/bench/results/decode.md)).
