<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <img src="assets/logo-light.svg" width="72" height="72" alt="flowapi">
  </picture>
</p>

<h1 align="center">flowapi</h1>

<p align="center">
  <strong>Types from API descriptions that follow the specification</strong>
</p>

<p align="center">
  Swagger 2.0, OpenAPI 3.0, 3.1 and 3.2 and JSON Schema in, TypeScript or Rust out; a JSON-RPC
  protocol in, a typed TypeScript client or server out. Every value a schema accepts, its type
  accepts: checked on the official JSON Schema Test Suite.
</p>

<p align="center">
  <a href="https://github.com/localixai/flowapi/actions/workflows/ci.yml"><img src="https://github.com/localixai/flowapi/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://www.npmjs.com/package/@localix-ai/flowapi"><img src="https://img.shields.io/npm/v/@localix-ai/flowapi?color=black&label=npm" alt="npm version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License"></a>
  <a href="https://buymeacoffee.com/localix"><img src="https://img.shields.io/badge/Buy%20us%20a%20coffee-black?logo=buymeacoffee&logoColor=white" alt="Buy us a coffee"></a>
</p>

<p align="center"><a href="#how-it-holds-to-the-specification">Conformance</a> ·
<a href="#speed">Speed</a> · <a href="#use">Use</a> ·
<a href="#a-json-rpc-protocol-for-either-side">JSON-RPC</a> · <a href="#how-it-works">How it works</a> ·
<a href="https://flowapi.localix.ai">flowapi.localix.ai</a></p>

<p align="center">
  <img src="assets/output-dark.png" alt="An OpenAPI description beside the TypeScript flowapi prints for it: Pet with its described id, the kind as a union of literals, tags as a non-empty tuple, owner as a string or null, x- extensions as a template literal index signature; GetPet's path parameter and 200 response; and Paths" width="860">
</p>

<p align="center">
  <img src="assets/compare-dark.png" alt="flowapi beside openapi-typescript and hey-api: valid values accepted on the official JSON Schema Test Suite (100% against 90.6% and 94.6%), invalid values rejected (69.0% against 51.4% and 42.2%), broken output (0 against 56 and 7 groups), and the time to generate Slack's, Stripe's, GitHub's and Cloudflare's descriptions, peak memory on Cloudflare's and how many outputs type-check" width="860">
</p>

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

From [conformance/results/suite.md](conformance/results/suite.md). The same measurement, each
schema wrapped as an OpenAPI 3.1 component and each tool run with its defaults
([conformance/results/compare.md](conformance/results/compare.md)):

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
flowapi's type ([conformance/results/props.md](conformance/results/props.md)). And every valid
example description the OAI keeps beside its schemas generates and type-checks
([conformance/results/oai.md](conformance/results/oai.md)). A requirements ledger lists every
MUST, SHOULD and MAY of Swagger 2.0, OpenAPI 3.0.4, 3.1.2, 3.2.1, JSON Schema 2020-12 and the RFCs
the SDK's client follows (OAuth 2.0 and its bearer tokens, Basic, `multipart/form-data`, HTTP
semantics) that flowapi answers to, each held by a test or named as something a type cannot
state ([conformance/REPORT.md](conformance/REPORT.md)); those no test holds yet are listed in
[conformance/MISSING.md](conformance/MISSING.md).

One TypeScript limit shows in rare cases: an object literal with a key named like a member
every object inherits (`constructor`, `toString`) is checked against `Object`'s member when the
key is not declared, so `{ constructor: [0] }` can be refused by a type that allows it.

A type may be wider than its schema. The decoders `flowapi rpc` prints for a JSON-RPC protocol
([below](#a-json-rpc-protocol-for-either-side)) may not: each must accept exactly what its schema
accepts, and the same suite holds them to that both ways. Every group that applies to 2020-12
becomes a decoder, every case's data is decoded under Node, and a valid case refused or an
invalid one accepted is a failure, with no list of exceptions
([conformance/results/suite-decode.md](conformance/results/suite-decode.md)):

| Draft 2020-12, decoders | Result |
| --- | --- |
| Cases decoded as the suite marks them, valid and invalid | **1314 of 1314** |
| Groups run | 407 of 409 (the other two name a meta-schema the decoders do not read) |

O5's random schemas go through the decoders too: on 600 schemas with 12 values each, flowschema
and the decoders agree on all 7200 values
([conformance/results/props-decode.md](conformance/results/props-decode.md)).

On ACP's `session/update`, 215 bytes a message on average, the decoder takes 86 ns, so
`JSON.parse` and the decoder together take 25% longer than `JSON.parse` alone. The zod validator
ACP's own TypeScript SDK 2.9.1 checks the same notification with, from the same schema, takes
15,344 ns: the decoder is 178 times faster
([bench/results/decode.md](bench/results/decode.md)).

## Speed

Each tool ran as a fresh process on real descriptions, five rounds each, on an Intel N150. The
times are medians
([bench/results/speed.md](bench/results/speed.md)):

| Description | Size | flowapi | openapi-typescript 7.13 | @hey-api/openapi-ts 0.99 |
| --- | ---: | ---: | ---: | ---: |
| Slack | 999 KB | 14 ms | 892 ms | 992 ms |
| Stripe | 8.3 MB | 114 ms | 2.44 s | 10.57 s |
| GitHub | 14.3 MB | 185 ms | 3.73 s | 4.49 s |
| Cloudflare | 29.8 MB | 435 ms | 7.96 s | 12.15 s |

On Cloudflare's description flowapi peaks at 140 MB of memory; the other two take 937 MB and
1027 MB. flowapi's output type-checks for all six descriptions in the benchmark. The limits it is
held to are in [bench/budgets.json](bench/budgets.json).

## Use

From npm, the same generator compiled to WebAssembly, reading JSON and YAML alike
([npm/README.md](npm/README.md) has its API):

```sh
npx @localix-ai/flowapi openapi.json -o types.ts
```

It has the commands for an SDK's config too (`summary`, `config draft|schema|check`, below), with
the Rust command's output byte for byte, `generate` (below) the same files, lock included, and
`rpc` (below) a JSON-RPC protocol's module.

The Rust command, built from a release tag:

```sh
cargo install --locked --git https://github.com/localixai/flowapi --tag v0.4.0 flowapi-cli
flowapi openapi.json -o types.ts
```

The crates are not on crates.io. A program takes them from the repository at a tag:

```toml
[dependencies]
flowapi = { git = "https://github.com/localixai/flowapi", tag = "v0.4.0" }
flowapi-ts = { git = "https://github.com/localixai/flowapi", tag = "v0.4.0" }
```

In a checkout, `cargo run --release -p flowapi-cli -- openapi.json -o types.ts` does the same.

```ts
// One type for each component schema and each operation, and Paths:
export type Pet = {
  /** Unique within the store. */
  id: number;
  kind: "cat" | "dog";
  tags?: [string, ...string[]];
  [key: `x-${string}`]: string;
};
export type GetPet = {
  parameters: {
    path: {
      id: number;
    };
  };
  responses: {
    "200": {
      headers: {
        "X-Rate-Limit": number;
      };
      content: {
        "application/json": Pet;
      };
    };
  };
};
export type Paths = {
  "/pets/{id}": {
    get: GetPet;
  };
};
```

If the schema lets an object hold other properties, its type has an index signature for them.
Swagger 2.0 descriptions are read too, into the same types as 3.x: `definitions` are the named
types, a `body` or `formData` parameter is the request body under each media type the
operation consumes, and a response's `schema` is its content under each type it produces.
A relative `$ref` resolves against the document's own URI: the path you give the command, or
the URI the library is given with each document; flowapi assumes no other base.
Files that a `$ref` names by relative path are read too, and so are YAML descriptions (`.yaml`,
`.yml`, or any file that does not open with `{` or `[`). YAML is read as JSON's data model under
YAML 1.2's core schema: a key that is not a string becomes its JSON text (`200:` is `"200"`) and
anchors are expanded. What JSON cannot hold is an error with the YAML line and column: `.inf`
and `.nan`, a mapping as a key, a repeated key, `<<` merge keys, a second document, or aliases
that would copy more than a million nodes (code `yaml.syntax`). The YAML reader is one crate
(`crates/flowapi-yaml`) the command and the npm package share, and it passes the YAML test suite
(`crates/flowapi-yaml/tests/yaml_suite.rs`).

### An SDK, with no HTTP library

`--sdk` adds two functions per operation after the types: `<op>Request(input)` writes the request
and sends nothing, `<op>Response(status, headers, body)` reads the answer you got back. Use any
HTTP client, or none in a test.

```sh
cargo run --release -p flowapi-cli -- openapi.json --sdk -o api.ts
```

```ts
const r = getPetRequest({ path: { id: 7 }, query: { tags: ["a b", "c"] } })
// { method: "GET", path: "/pets/7", query: "tags=a%20b&tags=c", headers: {} }
const res = await fetch(base + r.path + (r.query && "?" + r.query), r)
const body = new Uint8Array(await res.arrayBuffer())
const out = getPetResponse(res.status, Object.fromEntries(res.headers), body)
if (out.response === "200") out.body // Pet, parsed from JSON

const up = uploadPhotoRequest({
  path: { id: 7 },
  body: { contentType: "multipart/form-data", value: { photo: await flowapiBlob(file), tags: ["a", "b"] } },
})
// up.headers["content-type"]: "multipart/form-data; boundary=flowapi-<32 hex digits>"
// up.body: a Uint8Array, a part `photo` with the file's name and type, then `tags` twice
```

Parameters are written as their `style`, `explode` and `allowReserved` say (`simple`, `label`,
`matrix`, `form`, `spaceDelimited`, `pipeDelimited`, `deepObject` and 3.2's `cookie`), percent-encoded
per RFC 3986 everywhere but headers and `style: cookie`, which pass as given. Swagger 2.0's
`collectionFormat` is read as those in a path, a query and a header (`csv` `a,b`, `ssv` `a b`,
`tsv` `a<tab>b`, `pipes` `a|b`, the delimiter percent-encoded in a URI; `multi` a pair per item, in
a query), and an Items Object's own joins the arrays inside an array, level by level (`multi` and
`pipes` over `csv`: `grid=1,2%7C3&grid=4`); a parameter with `content` as its media type's text; cookies
into one `cookie` header. The body is `{ contentType, value }` of one of the operation's media
types: JSON, a form, text as given, or bytes (a `Uint8Array`, for a type neither JSON, text nor a
form, sent as they are). A form (`application/x-www-form-urlencoded`) is percent-encoded by the
WHATWG rules 3.2 asks for, as a browser sends one: a space as `+`, all but letters, digits and
`*-._` encoded (`a b!` is `a+b%21`); a member whose Encoding Object gives `style`, `explode` or
`allowReserved` is written by that style as a query parameter is, with RFC 3986's encoding
(`ids=1%7C2`, `point%5Bx%5D=1`). A `multipart/form-data` body is written from its members as the
Encoding Object's defaults say: a `Uint8Array` or a file a file part (`filename` its last path
segment, `blob` when it has none; `application/octet-stream` when it has no type), a string,
number or boolean a text part, an object JSON, an array's items one part each under its name, in
order (RFC 7578, 4.3); `undefined` is left out, `null` refused. A file is
`flowapiFile(bytes or text, name, type)`, or `await flowapiBlob(blobOrFile)`, the one step that
waits: `<op>Request` takes bytes and stays synchronous. Any other multipart type
(`multipart/mixed`, 3.2) takes an array, an unnamed part per item in order, or a string or bytes
sent as they are. The description's Encoding Objects go in the body: `encoding` by name,
3.2's `prefixEncoding` and `itemEncoding` by position (the SDK layer's table holds the
description's, and the client passes them when the call gives none). A part's `contentType`
replaces the default (a file's own type replaces it, and a list or a range needs one: nothing is
sniffed), its `headers` go into the part as given, `style` and `explode` write a member of a
`multipart/form-data` body (3.1, 3.2) as a form's, without percent-encoding, and a part whose type
is `multipart` is a body of its own by its nested Encoding Objects (3.2). Where an Encoding Object
gives no type, the table takes it from the schema, through `$ref` and `allOf`: a string with
`contentEncoding` (3.0: `format: binary` or `byte`) is `application/octet-stream`, and a part of
another multipart type also says `Content-Transfer-Encoding` (3.2). Swagger 2.0's `formData`
arrays are written by their `collectionFormat` (`csv`, `ssv`, `pipes`, `multi`, and `tsv` joined
by a tab), the arrays inside one by their Items Objects' (the Encoding Object's `nested`), a
`file` field making the body `multipart/form-data`. The boundary is the content
type's (`; boundary=`), else 128 random bits from `globalThis.crypto`, drawn again while a part
holds them and added to the request's `content-type`; `body` is then bytes. A response is picked
by its status (the code, then `2XX`, then `default`) and its `Content-Type`, and its body, given as
text or as bytes, read by the type sent as the Rust SDK reads it: JSON parsed (a leading byte
order mark skipped), `text/*` a `string`, any other a `Uint8Array`, a media range any of those
its range allows. Bytes given for JSON or text are read as UTF-8; a string given for a binary type
is encoded as UTF-8, so give bytes (a string decoded from them has lost what was not UTF-8).
What the description does not name, and a JSON or text body that is not UTF-8 or not JSON, comes
back as `response: null` with the body as given. `flowapiReadsBytes(contentType)` (exported)
says which bodies are read as bytes, for a client that reads the others with `text()`.
`<op>Request` throws a `FlowapiRequestError` (exported, with `location`, `parameter` and
`reason`) rather than write a request that would mean something else: a CR, LF or NUL in a header
or a `style: cookie` value (`control-character`), a path parameter that leaves its segment empty
or makes it `.` or `..` (`empty-segment`, `dot-segment`; `%2E` is a dot too), NaN or an infinity
anywhere in a parameter or a JSON or form body (`non-finite`: JSON has no such number, and
`JSON.stringify` would write `null`). In a multipart body (`parameter` the part's name) it also
refuses a CR, LF or NUL in a part's name, file name, type or header, `null` (`null`), a `"` or `\`
in a name or a file name (`quote`: RFC 7578 and WHATWG escape them differently), a file name that
is empty, `.` or `..` (`file-name`), a part header's name that is not a token or is
`Content-Disposition` (`header-name`), a list or a range as a part's type (`media-range`), a
Blob not read yet (`unread-blob`), an item of 3.2's array that is not an object (`unnamed-part`),
and a boundary RFC 2046 does not allow or a part holds (`boundary`). A header's name that is not a token is left out of the
operation, with a warning. The output imports nothing: the runtime is a few functions
printed once. With `--sdk` the base URL and any authentication are still yours to add: the
command does not print `servers`, `securitySchemes` or `security`. The SDK layer
(`crates/flowapi-sdk`, the one `generate` writes a client with) reads them, Swagger 2.0's `host`, `basePath` and
`schemes` included (an operation's own its own servers; a scheme not `http`, `https`, `ws` or
`wss` warned of and not used), and prints a table to put after this output: the servers with their
variables, the security schemes, and each operation's method, path, own servers, security and
how each response body is read. Every row of the specification's
Style Examples table, the pitfalls other generators fixed, and the SDKs of GitHub's, Stripe's and
Cloudflare's descriptions are run or type-checked
([conformance/results/sdk.md](conformance/results/sdk.md)); writing a request against
openapi-fetch's serializers: [bench/results/sdk.md](bench/results/sdk.md).

For Rust, `--target rust --sdk` prints the same after the serde types: per operation an input
struct, `<op>_request(&input)`, which returns an `sdk::Request` (method, path, query, headers, and
the body's content type and bytes) or an `sdk::RequestError` for what the TypeScript SDK refuses,
with the same `reason` codes (`Reason::code()`), and `<op>_response(status, headers, body)`, which returns an
enum of the operation's responses or an `sdk::Error` holding the answer. A form body's members
are written by the description's Encoding Objects (and Swagger 2.0's `collectionFormat`), printed
into each `<op>_request`: there is no table to pass. A multipart body is given as its content type
and bytes. No I/O, no async; the runtime is a module printed once (`pub mod sdk`) and needs serde
and serde_json, as the types do.

```sh
cargo run --release -p flowapi-cli -- openapi.json --target rust --sdk -o src/api.rs
```

```rust
let r = api::get_pet_request(&api::GetPetInput { parameters: params })?;
// sdk::Request { method: "GET", path: "/pets/7", query: "tags=a%20b&tags=c", headers: [], body: None }
let res = client.get(format!("{base}{}?{}", r.path, r.query)).send()?;
let headers: Vec<(String, String)> = /* the answer's headers as text */;
match api::get_pet_response(res.status().as_u16(), &headers, &res.bytes()?)? {
    api::GetPetResponse::Status200(pet) => { /* Pet, read by serde_json */ }
    api::GetPetResponse::Default(status, body) => { /* any other status, and its bytes */ }
}
```

Each parameter is written by the same rules, through a serde `Serializer` that writes straight
into the request; members of a struct go in the order its schema names them, a map's
(`additionalProperties`) in key order. The body is an enum of the media types: JSON and form
bodies take their type, a multipart body or a media range its content type and bytes, any other
bytes; parameters of a content type (`; charset=utf-8`) are yours to add to `body`. A response
is an enum variant per status and media type: JSON read into its type (an empty or broken body is
an error, never a default; a leading byte order mark is skipped), `text/*` a `String`, other
bodies bytes; a range or `default` keeps the status. A JSON integer is the printed `Integer`:
exact from `i64::MIN` to `u64::MAX`, past that the whole `f64` serde_json reads it as. The same table, the cases and Rust's own (numbers as JavaScript writes them, integers
past 2^53 exact, enums as their strings) are compiled into one crate and run
([conformance/results/sdk-rust.md](conformance/results/sdk-rust.md)); generating the SDK of
GitHub's, Stripe's and Cloudflare's descriptions:
[conformance/results/sdk-rust-corpus.md](conformance/results/sdk-rust-corpus.md); writing a
request against progenitor's way: [bench/results/sdk-rust.md](bench/results/sdk-rust.md).

### A config for a whole SDK

For an agent that writes an SDK's config, `flowapi-sdk.yml` (its resources, a name for each
operation, pagination, environments, authentication), four commands read the description so the
agent does not have to:

```sh
flowapi summary openapi.json --tag pets          # the operations in compact JSON, with the pagination each looks like it has
flowapi config draft openapi.json -o flowapi-sdk.yml   # a first config: every operation in a resource
flowapi config check flowapi-sdk.yml --json     # every issue at once: code, JSON Pointer, YAML line, hint
flowapi config schema > flowapi-sdk.schema.json # the format as JSON Schema
```

`summary` stays under `--max-bytes` (60 KB): over it, it gives the tags with their counts, to be
read one at a time with `--tag` or `--path`. `config check` holds the config to its format (a
member it does not name is an error) and to the description: every operation is in a resource
or in `skip` with a reason, every reference names an operation (a typo names the closest), names
are compared as words (`list_all` and `listAll` are one name), a method's pagination fits its
operation's parameters and response schema, `auth` and `security` name schemes that exist
(below). A draft passes the check, but for the warnings of a scheme the client cannot send itself, and the same description written in another order gives the same
draft. A drafted method's name leaves out the words its resource already says
(`actions/get-actions-cache-retention-limit-for-enterprise` in `actions` is
`get_cache_retention_limit_for_enterprise`), keeps a word that qualifies it (`users`'
`list_followers_for_authenticated_user`), and where two names meet, both take a longer one. A description named `summary` or `config` is read by its path: `flowapi ./summary`.

From a config that passes the check, the SDK layer prints the client itself in TypeScript
(`flowapi_sdk::client_files`): `src/api.ts` (the `--sdk` output and the
operations table), a class for each resource (`client.pets.photos.list(params, options)`), the
client class with its options, and the runtime in `src/core/`, which needs no dependency and
type-checks with `lib: ["es2022"]` alone. A call goes to the call's `baseURL`, else the
client's, else the operation's own servers (an operation's over its Path Item's), else the
config's environment, else the description's first server: each `{name}` of a server's URL is the
caller's `serverVariables` value, checked against the variable's `enum`, or else its `default`,
and a relative server URL (`.`, `./v2`, `/v1`, one of another document written relative to the
first) is resolved against `descriptionURL`, where the description is served (OpenAPI 3.1 and
3.2, "Relative References in API URLs"); a URL with a user name or password in it is never sent.

The runtime retries by RFC 9110 9.2.2: a failed connection, or a 408, 409, 429 or 5xx, is retried
when the request is idempotent (GET, HEAD, OPTIONS, TRACE, PUT, DELETE), when the server answers
`x-should-retry: true` (`false` stops any retry), or when it carries an idempotency key: with
`defaults.idempotency_key: Idempotency-Key` in `flowapi-sdk.yml`, every call of another method
(POST, PATCH) sends a random key in that header, the same on each of its attempts, so that the
server can apply it once. A POST without one is never sent twice on the client's own. A 403 is
not retried; a status that is no status code is read as a 5xx. `retries` is 1 unless the config
says more, as a retry that failed is not retried again; a larger `maxRetries` is the caller's
choice. The wait is what `retry-after-ms` or `Retry-After` ask (a wait past `maxRetryDelay` is
refused), else a backoff. Redirects are followed by the runtime, not by `fetch`: every 3xx with a
`Location` but 304, 305 and 306; a 303 as a GET with no content, a POST redirected by 301 or 302
as a GET as browsers do, any other method and status with its method and content kept; a
`Location` with no fragment keeps the request's; a loop is refused at once and a chain after 20; a
redirect to another origin is refused unless `allowCrossOriginRedirects`, and then goes without
the credentials. A GET or HEAD with content, and an OPTIONS with content but no `Content-Type`,
are refused before anything is sent.

It also times each attempt out with its body read, removes its listener from the caller's
`AbortSignal`, sends the credentials of the first security alternative it can meet, masks them in
its logs, reads lists by each pagination scheme with a guard against a server that loops, and
reads server-sent events and JSON lines whatever the chunks. A call is awaited for its data;
`asResponse()` and `withResponse()` give the raw response.

#### Authentication

The client sends what an operation's security says, as OpenAPI writes it: the alternatives in
order, the first it holds every credential of; the schemes of one alternative together; `{}` a
credential that is optional, `security: []` none; an operation's own over the description's,
and a name in a referenced document read from the entry document (Appendix F). Each scheme is an
option of the client, else read from the environment variables `auth` names:

| Scheme | Sent as |
| --- | --- |
| `apiKey` | The key in its header, query parameter or cookie |
| `http` `bearer` | `Authorization: Bearer <token>`, the token held to RFC 6750's syntax |
| `http` `basic` | `Authorization: Basic <base64>` of the UTF-8 `user:password` (RFC 7617: no `:` in the user-id, no control character) |
| another `http` scheme | `Authorization: <scheme> <credential>`; one that answers a challenge (`digest`, `negotiate`, `hoba`, ...) is refused, and a call gives `Authorization` itself |
| `oauth2`, `openIdConnect` | `Authorization: Bearer <token>`, a token or a function that gives one |
| `oauth2` with a client credentials flow | The same, the token requested by the client (RFC 6749 4.4): a POST of the form to `tokenUrl` (relative to the server's URL where it is relative, its query kept), the client's id and secret by HTTP basic and never in the body, the scopes the operation needs; held until shortly before it expires, one request for the calls that wait on it, requested again once on a 401; an error answer is a `TokenError` |
| `mutualTLS` | Nothing a request carries: the option `true`, and a `fetch` that presents the certificate |

A call none of whose alternatives can be met throws `CredentialError` before sending, naming the
options and variables that would meet each. Credentials go only over `https:` or to `localhost`,
`127.0.0.1` and `[::1]`; elsewhere `InsecureCredentialError`, unless `allowInsecureCredentials:
true`, thrown on the call's base URL before any credential is read or token requested. A deprecated scheme still works, its option marked `@deprecated`.

The config declares what the description lacks, as the Security Scheme Object names it, and a
`security` over the operations' (the top level for those with none of their own, a method's over
everything):

```yaml
auth:
  Token: { type: http, scheme: bearer, env_var: GITHUB_TOKEN }           # a scheme the description lacks
  ApiKey: { env_var: ACME_KEY }                                          # one it declares: options only
  Admin: { type: http, scheme: basic, username_env_var: ACME_USER, password_env_var: ACME_PASSWORD }
  Service: { type: oauth2, token_url: https://login.acme.com/token, client_id_env_var: ACME_ID, client_secret_env_var: ACME_SECRET, scopes: [read] }
security: [{ Token: [] }, {}]                                            # a token, optional
```

`config check` errs on a scheme of the description given a `type` again (`config.auth.declared`),
a name no scheme has (`config.auth.unknown`, `config.security.unknown`), a missing or foreign
member (`config.auth.field`), a `type` or `in` no scheme has (`config.auth.type`,
`config.auth.in`) and an option of another kind or without its pair (`config.auth.option`). It
warns when no operation needs a credential (`config.auth.none`; `security: []` says so on
purpose), of a scheme an operation needs that `auth` does not list (`config.auth.unlisted`) or
that names no variable (`config.auth.env`), and of the description's own: a scheme that answers a
challenge (`config.auth.refused`), a client certificate (`config.auth.mutual_tls`), a deprecated
scheme (`config.auth.deprecated`). The draft lists every scheme with a variable named after the
API and the scheme, and, for a description without security, a commented example and no
`security`, so `config check` warns `config.auth.none` until it is declared or `security: []` is
written. The generated repository's mock answers 401 with what is missing, its token
endpoint holds the client to RFC 6749, its tests send made-up credentials of each kind, and its
README has a row for every scheme.

`flowapi generate` writes the SDK's whole repository around that client:

```sh
flowapi generate flowapi-sdk.yml --out .         # the repository, and .flowapi/lock.json
flowapi generate flowapi-sdk.yml --out . --check # in CI: exits 1 when the output would differ
```

It is one package with no dependency at run time and `typescript` as its one development
dependency: built by `tsc` twice, ES modules and CommonJS, each with its types (`exports` sends
`import` and `require` each to its own); POSIX `scripts/` (`build`, `lint`, `test`, `check`,
`mock`); a mock server on `node:http` printed from the description, strict where a client goes
wrong (a path, a method, a required parameter, a body's media type) and answering each operation
with an example of its schema; a `node --test` file per resource calling every method against
it; `README.md` (its counts and examples written from the config, never typed, and each example
compiled against the client by flowapi's tests), `api.md` (every method's signature in the
package's types), the repository's `AGENTS.md`, the license (MIT or Apache-2.0), CI on Node 20, 22
and 24, and release-please's config. The README's heading is `readme.title`, else the
description's `info.title` with `TypeScript SDK` (`Twilio Studio API` is `Twilio Studio TypeScript
SDK`); its first paragraph is `readme.intro`, else `package.description`, which is also
`package.json`'s description and defaults to a sentence of `info`; `package.keywords` go to
`package.json`. Each method's doc comment is its operation's summary and description as plain
text, with a link to its `externalDocs` and `@deprecated` where the description says so. `.flowapi/lock.json` holds the hash of every file written, of the
description and of the config. A generated file changed by hand since is a conflict: nothing is
written and it exits 1; `src/lib/` and `examples/` are the user's, `CHANGELOG.md` is written once,
and a file the lock does not list is never touched. A file no longer generated is deleted unless
changed. Every write is staged first, so a refusal leaves the folder as it was.

### A JSON-RPC protocol, for either side

`flowapi rpc` reads a JSON-RPC protocol written in the ACP convention and writes a TypeScript
module for a client or a server of it. The protocol is a JSON Schema 2020-12 document: its
`$defs` are the types, `x-methods` names for each side the requests it handles (params and
result) and the notifications it takes, `x-meta` the `_meta` keys and the types that carry them,
`x-errors` the error codes and the type of each one's `data`, and `x-deserialize-*` marks how
leniently a property is read. A document without `x-methods` (ACP v1) has its methods read from
its message unions. Each `--extend` is read over the documents before it: an extension adds
methods, `_meta` keys and error codes, and may not redefine one or add a side. An `x-` mark
flowapi does not know is a warning. The command is in flowapi 0.4.0 and later.

```sh
flowapi rpc schema.json --extend ext.json -o src/acp              # both sides
flowapi rpc schema.json --extend ext.json --as client -o src/acp  # the client alone
```

The module has five parts. `types.ts` is the types, as the TypeScript target prints a JSON
Schema's. `protocol.ts` has each side's requests (`<Side>Requests`: each method to
`{ params, result }`, `params?` where the protocol lets them be left out) and notifications
(`<Side>Notifications`), the `_meta` keys (`MetaKeys`) with the types that carry them
(`MetaCarriers`), the error codes with their `data` (`ProtocolErrorData`, `ProtocolError`), and
`@experimental` or `@deprecated` where the protocol marks a method so. An open union, one whose
last branch takes the tags a later version adds by excluding the others' with `not` (ACP's
`SessionUpdate`), gets `Known<Name>`, its named variants, which a `switch` narrows by tag, and the
guard `isKnown<Name>`. `decoders.ts` has a decoder per type. `runtime/` is the peer, and
`index.ts` exports it all.

```ts
import { createPeer, isKnownSessionUpdate } from './acp/index.js'

const client = createPeer({
  as: 'client',
  to: 'agent',
  handlers: {   // every request the client handles: leave one out and this does not compile
    'session/request_permission': async () => ({ outcome: { outcome: 'cancelled' } }),
    'elicitation/create': async () => ({ action: 'cancel' }),
    'mcp/message': async () => ({ result: null }),
  },
  notifications: {
    'session/update': ({ update }) => {
      if (isKnownSessionUpdate(update) && update.sessionUpdate === 'tool_call_update') show(update.toolCallId)
    },
  },
})
client.subscribe((frame) => socket.send(frame))   // frames out
socket.onmessage = (e) => client.receive(e.data)  // frames in
socket.onclose = () => client.end()

const answer = await client.request('session/prompt', { sessionId, prompt: [{ type: 'text', text: 'hi' }] })
// answer: PromptResponse
```

`createPeer` takes a handler for every request its side handles; `createPartialPeer` takes any of
them and answers the rest "method not found". The peer does no I/O. `receive(frame)` takes a
frame of JSON text (a message or a batch), `receiveValue(message)` one already parsed (a
webview's `postMessage`), and `drain()` or `subscribe(send)` give the frames to send. It uses the
platform's timers unless given others (`timers`). What arrives reaches code in the wire's order,
across frames. After a response settles a request, the next message waits for a turn of the
event loop (`turn`; the platform's `setImmediate`, `MessageChannel` or `setTimeout` when not
given), so the code awaiting the request runs first, however many `await`s deep, and a
`session/update` cannot reach its handler before the `session/new` answer that came ahead of it.
Code that waits on I/O or a timer in between is not waited for, and handlers that await are not
serialized.

`request(method, params, { signal, timeoutMs, onProgress })` returns the method's result type.
Cancellation is the protocol's own, read from the document: in ACP, aborting the `signal` sends
`$/cancel_request` with the `requestId`, a `$/cancel_request` from the other side aborts the
handler's `ctx.signal`, and a handler that gives up is answered with -32800, the code ACP's error
object lists. Where a protocol names no code, the host gives one (`cancelled`); where it names
one, `createPeer` refuses another at compile time. A protocol without progress notifications
(ACP has none) takes the host's convention (`progress`). `end(reason)` is for a transport that
ended: nothing more is sent, what was already received is still delivered in order, then the
requests in flight are rejected as closed and the handlers still working aborted. `close(reason)`
stops the peer at once and drops what waits.

`createPeer` applies the decoders to everything that arrives before any handler or caller sees
it: a request's params, a notification's, and the result of each request the peer sent. Params
that do not decode are answered with -32602 and the JSON Pointer where the value did not fit, a
result that does not decode rejects its request with a `PeerError`, and a notification that does
not decode goes to `onIssue`. `decoders: false` hands code the values as they arrived; other
decoders can be passed instead. A decoder, `decode<Name>`, accepts exactly what the type's JSON
Schema 2020-12 accepts, every asserting keyword included (`unevaluatedProperties`,
`unevaluatedItems` and `$dynamicRef` among them), and refuses the rest with a JSON Pointer and a
reason; `format` is an annotation, as 2020-12 reads it. A `pattern` is checked when the module is
written: one that is not an ECMAScript regular expression under the `u` flag is an error, and so
is one the decoders' oldest engine, Node.js 20, would not compile (a modifier group such as
`(?i:…)`, which ECMAScript 2025 added, or a script Unicode 16 or 17 added), so a module never
throws where it loads. The
protocol's tolerance rules apply on top. Under `x-deserialize-default-on-error` a property that
does not fit becomes its `default`, is left out when it is optional, or becomes its type's empty
value; `x-deserialize-skip-invalid-items` drops the items of an array that do not fit;
`x-deserialize-default-on-null` reads `null` as the `default` or the empty value. The value
received is never changed: a rule that fires works on a copy. The decoders import nothing, and
how they are proven exact is [above](#how-it-holds-to-the-specification).

`--as <side>` writes the module for that side alone: decoders only for what it receives (the
params of what it handles, the results of what it sends, every error code's `data`, the `_meta`
values on those), and constructors of its own peer. Its `protocol.ts` also gives
`ReceivedCarriers`, the carriers of `_meta` keys that side receives.

The npm package has the same command, `npx @localix-ai/flowapi rpc schema.json -o src/acp`, and
the API `rpc(documents, layers, { as })`, with `readProtocol(path, extensions)` from
`@localix-ai/flowapi/node` to read the files. It writes the Rust command's files byte for byte,
from a third WebAssembly module that only `rpc` loads ([npm/README.md](npm/README.md)).
Diagnostics print as they do for a description, and an error writes nothing.

## Use it from an agent

This repository is also a plugin marketplace. Its plugin, `flowapi`, gives a coding agent
flowapi's documentation and the SDK pipeline above:

```sh
claude plugin marketplace add localixai/flowapi
claude plugin install flowapi@flowapi
```

In Claude Code 2.1.275 or later, one step does both: `/plugin install flowapi --marketplace localixai/flowapi`.

- The `flowapi` skill says which output fits which need (types, `--sdk` functions, a whole SDK
  repository, a JSON-RPC protocol's module) and carries this README's usage, the npm package's
  API and the commands' help.
- The `sdk` skill, `/flowapi:sdk <description> [folder]`, makes an SDK repository: summary, a
  drafted `flowapi-sdk.yml` the agent edits, `config check`, `generate`, then a judge
  (determinism, typecheck, lint, build, the built types, the package, the tests against the mock
  server), and around again until the judge passes. `/flowapi:refine`, `/flowapi:update` and
  `/flowapi:release` take it further; a hook refuses hand edits of generated files.

The same folder is an Agent Plugins 1.1.0 core package, so a core client loads the skills and
the hook too. Node 20 or newer must be on `PATH`. More in
[plugins/flowapi/README.md](plugins/flowapi/README.md).

## How it works

The core (`crates/flowapi`) reads the documents into a graph of types that belongs to no
language. It keeps the byte offset of every JSON node for error messages, resolves `$ref` through
`$id` and `$anchor`, and builds schemas from a work queue, so a long chain of references cannot
overflow the stack. Names are chosen in one pass at the end. The core reads no files and has no
dependencies, and it builds for WebAssembly. Each target language is its own crate; TypeScript is
`crates/flowapi-ts`. A JSON-RPC protocol is read by `crates/flowapi-rpc` into a model of its
methods by side, whose types go through the same core; `crates/flowapi-rpc-ts` prints the module
and its peer, and `crates/flowapi-decode` compiles the decoders from the schemas' own text. None
of them does I/O. The rules are in [AGENTS.md](AGENTS.md).

## Support

flowapi is free and made by a small lab without investors. If it saves you time, you can [buy us a coffee](https://buymeacoffee.com/localix).

## Contributing

Start with [AGENTS.md](AGENTS.md): the rules (G1 to G13) and the checks, each with its id. [CONTRIBUTING.md](CONTRIBUTING.md) says how to send a change.

## License

MIT, [LICENSE](LICENSE). Made by [Localix Lab](https://localix.ai).
