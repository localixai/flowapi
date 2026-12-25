<!-- generated from site/content/docs/getting-started.md and site/content/docs/sdk.md and site/content/docs/client.md and site/content/docs/json-rpc.md by plugins/flowapi/scripts/docs.mjs: edit the source, not this file -->

# Getting started

Run flowapi on an OpenAPI or JSON Schema description and get one TypeScript file of types, from npm or from the Rust command.

## From npm

The package `@localix-ai/flowapi` is the generator compiled to WebAssembly. It runs in Node 20 or later, Bun, Deno and browsers, and has no runtime dependency.

```sh
npx @localix-ai/flowapi openapi.json -o types.ts
```

From code:

```ts
import { generate } from '@localix-ai/flowapi'
import { generateFile } from '@localix-ai/flowapi/node'

// The description's text, or [{ uri, text }, ...] with the documents its $refs reach.
const { files, diagnostics } = await generate(text, { output: 'types.ts' })

// From disk, with every file a relative $ref names (Node, Bun, Deno).
const result = await generateFile('openapi.json')
```

`files` is empty when a diagnostic is an error. Each diagnostic has its `severity`, `code`, `message`, the document's `uri`, the byte `offset`, and the `line` and `column`. The package reads JSON and YAML, as the Rust command does.

## The Rust command

The crates are not on crates.io. Install the command from a release tag:

```sh
cargo install --locked --git https://github.com/localixai/flowapi --tag v0.6.0 flowapi-cli
flowapi openapi.json -o types.ts
```

It prints the same bytes as the npm package. Both read YAML: `.yaml`, `.yml`, or any file that does not open with `{` or `[`. YAML is read as JSON's data model under YAML 1.2's core schema, so `200:` is the key `"200"`. A key that is not a string becomes its JSON text, and anchors are expanded. Anything JSON cannot hold is an error (code `yaml.syntax`) that names the YAML line and column: `.inf` and `.nan`, a mapping as a key, a repeated key, `<<` merge keys, a second document, or aliases that would copy more than a million nodes. The command and the npm package share one YAML reader, `crates/flowapi-yaml`.

`--target rust` prints serde types instead of TypeScript, and `--sdk` adds the request and response functions described in [the SDK](https://github.com/localixai/flowapi/blob/main/site/content/docs/sdk.md). A program that uses only some of the types takes the file in as `#[allow(dead_code)] mod api;`, or the compiler warns of each item it does not use.

A union is an enum. Its reader goes by the value's JSON kind or by the string each member states at one property, and otherwise tries the members in turn, first the one the description's `discriminator` names.

## As a library

A Rust program takes the crates from the repository at a tag:

```toml
[dependencies]
flowapi = { git = "https://github.com/localixai/flowapi", tag = "v0.6.0" }
flowapi-ts = { git = "https://github.com/localixai/flowapi", tag = "v0.6.0" }
```

`flowapi` is the core: it reads the documents into a graph of types and does no I/O. `flowapi-ts` and `flowapi-rust` print that graph.

## What comes out

One type for each component schema and each operation, and `Paths`:

```ts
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

If a schema lets an object hold other properties, its type has an index signature for them. Where TypeScript has no type for a keyword (`pattern`, `minimum`, `uniqueItems`), the type accepts more than the schema does, and a comment above it names the keywords it does not check.

## Which descriptions

- OpenAPI 3.0, 3.1 and 3.2, and JSON Schema 2020-12 (drafts 4 to 2019-09 by their `$schema`).
- Swagger 2.0, read into the same types as 3.x: `definitions` are the named types, a `body` or `formData` parameter is the request body under each media type the operation consumes, and a response's `schema` is its content under each type it produces.
- `$ref` by JSON Pointer, `$id` and `$anchor`, and files named by a relative path. A relative `$ref` resolves against the document's own URI: the path you give the command, or the URI the library gets with each document.

# The SDK

With `--sdk`, flowapi prints two functions per operation after the types: one writes the request and sends nothing, the other reads the answer you got back. This page covers how parameters and bodies are written, how a response is read, what a request is refused for, and the Rust version.

With npm, write `npx @localix-ai/flowapi` for `flowapi` in the commands below; the [Rust command](https://github.com/localixai/flowapi/blob/main/site/content/docs/getting-started.md#the-rust-command) is `flowapi` itself.

## TypeScript

```sh
flowapi openapi.json --sdk -o api.ts
```

`<op>Request(input)` returns the method, the path, the query, the headers and the body. `<op>Response(status, headers, body)` picks the response the description names for that status and `Content-Type`. Any HTTP client can send the request, or none at all in a test.

```ts
const r = getPetRequest({ path: { id: 7 }, query: { tags: ["a b", "c"] } })
// { method: "GET", path: "/pets/7", query: "tags=a%20b&tags=c", headers: {} }
const res = await fetch(base + r.path + (r.query && "?" + r.query), r)
const out = getPetResponse(res.status, Object.fromEntries(res.headers), await res.text())
if (out.response === "200") out.body // Pet, parsed from JSON

const up = uploadPhotoRequest({
  path: { id: 7 },
  body: {
    contentType: "multipart/form-data",
    value: { photo: await flowapiBlob(file), tags: ["a", "b"] },
  },
})
// up.headers["content-type"]: "multipart/form-data; boundary=flowapi-<32 hex digits>"
// up.body: a Uint8Array, a part `photo` with the file's name and type, then `tags` twice
```

The output imports nothing: the runtime is a few functions printed once. With `--sdk` the base URL and authentication are yours to add; `flowapi generate` writes [a whole client](https://github.com/localixai/flowapi/blob/main/site/content/docs/client.md) that reads `servers`, `securitySchemes` and `security`.

## Parameters

Parameters follow their `style`, `explode` and `allowReserved`: `simple`, `label`, `matrix`, `form`, `spaceDelimited`, `pipeDelimited`, `deepObject` and 3.2's `cookie`. Values are percent-encoded per RFC 3986 everywhere except headers and `style: cookie`, which pass as given. Cookies go into one `cookie` header. A parameter with `content` is written as its media type's text.

### Swagger 2.0

`collectionFormat` is read as one of those styles in a path, a query and a header. In a URI the delimiter is percent-encoded.

| `collectionFormat` | Written as |
| --- | --- |
| `csv` | `a,b` |
| `ssv` | `a b` |
| `tsv` | `a<tab>b` |
| `pipes` | `a\|b` |
| `multi` | A pair per item, in a query |

An Items Object's own `collectionFormat` joins the arrays inside an array, level by level: `multi` and `pipes` over `csv` write `grid=1,2%7C3&grid=4`.

## Bodies

The body is `{ contentType, value }` for one of the operation's media types:

| Media type | `value` |
| --- | --- |
| JSON | The value, written as JSON |
| `application/x-www-form-urlencoded` | An object, written as a form ([below](https://github.com/localixai/flowapi/blob/main/site/content/docs/sdk.md#forms)) |
| `multipart/form-data` | An object, a part per member ([below](https://github.com/localixai/flowapi/blob/main/site/content/docs/sdk.md#multipart)) |
| Another `multipart` type | An array, an unnamed part per item in order, or a string or bytes sent as they are |
| Text | A string, sent as given |
| Anything else | A `Uint8Array`, sent as it is |

### Forms

A form is percent-encoded by the WHATWG rules 3.2 asks for, as a browser sends one: a space as `+`, all but letters, digits and `*-._` encoded (`a b!` is `a+b%21`). A member whose Encoding Object gives `style`, `explode` or `allowReserved` is written by that style as a query parameter is, with RFC 3986's encoding (`ids=1%7C2`, `point%5Bx%5D=1`). Swagger 2.0's `formData` arrays are written by their `collectionFormat` (`csv`, `ssv`, `pipes`, `multi`, and `tsv` joined by a tab), and the arrays inside one by their Items Objects'.

### Multipart

A `multipart/form-data` body is written from its members by the Encoding Object's defaults, in order (RFC 7578, 4.3):

| Member | Part |
| --- | --- |
| A `Uint8Array` or a file | A file part: `filename` its last path segment, `blob` when it has none; `application/octet-stream` when it has no type |
| A string, number or boolean | A text part |
| An object | JSON |
| An array | One part per item, under the member's name |
| `undefined` | Left out |
| `null` | Refused |

A file is `flowapiFile(bytes or text, name, type)`, or `await flowapiBlob(blobOrFile)`, the one step that waits: `<op>Request` takes bytes and stays synchronous. A Swagger 2.0 `file` field makes the body `multipart/form-data`.

The boundary is the content type's (`; boundary=`), else 128 random bits from `globalThis.crypto`, drawn again while a part holds them, and added to the request's `content-type`. `body` is then bytes.

### Encoding Objects

The description's Encoding Objects go in the body: `encoding` by name, 3.2's `prefixEncoding` and `itemEncoding` by position. The SDK layer's table holds the description's, and the client passes them when the call gives none.

- A part's `contentType` replaces the default. A file's own type replaces it, and a list or a range needs one: nothing is sniffed.
- Its `headers` go into the part as given.
- `style` and `explode` write a member of a `multipart/form-data` body (3.1, 3.2) as a form's, without percent-encoding.
- A part whose type is `multipart` is a body of its own, by its nested Encoding Objects (3.2).
- Where an Encoding Object gives no type, the table takes it from the schema, through `$ref` and `allOf`: a string with `contentEncoding` (3.0: `format: binary` or `byte`) is `application/octet-stream`, and a part of another multipart type also says `Content-Transfer-Encoding` (3.2).

## Responses

A response is matched by its status (the exact code, then `2XX`, then `default`) and its `Content-Type`. Its body, given as text or as bytes, is read by the type sent, as the Rust SDK reads it:

- JSON is parsed, a leading byte order mark skipped;
- `text/*` is a `string`;
- any other type is a `Uint8Array`;
- a media range is any of those its range allows.

In TypeScript the JSON is read by `JSON.parse`, which rounds an integer past 2^53 to the nearest `number`. The [Rust SDK](https://github.com/localixai/flowapi/blob/main/site/content/docs/sdk.md#rust) keeps integers of up to 64 bits exact.

Bytes given for JSON or text are read as UTF-8. A string given for a binary type is encoded as UTF-8, so give bytes: a string decoded from them has lost what was not UTF-8. What the description does not name, and a JSON or text body that is not UTF-8 or not JSON, comes back as `response: null` with the body as given. `flowapiReadsBytes(contentType)` says which bodies are read as bytes, for a client that reads the others with `text()`.

## What it refuses to write

`<op>Request` throws a `FlowapiRequestError`, with `location`, `parameter` and `reason`, instead of writing a request that would mean something else.

| `reason` | What was refused |
| --- | --- |
| `control-character` | A CR, LF or NUL in a header or a `style: cookie` value; in a multipart body, in a part's name, file name, type or header |
| `empty-segment`, `dot-segment` | A path parameter that leaves its segment empty, or makes it `.` or `..` (`%2E` counts as a dot) |
| `non-finite` | NaN or an infinity anywhere in a parameter or a JSON or form body: JSON has no such number, and `JSON.stringify` would write `null` |

In a multipart body, `parameter` is the part's name, and these are refused too:

| `reason` | What was refused |
| --- | --- |
| `null` | A `null` member |
| `quote` | A `"` or `\` in a name or a file name: RFC 7578 and WHATWG escape them differently |
| `file-name` | A file name that is empty, `.` or `..` |
| `header-name` | A part header's name that is not a token, or is `Content-Disposition` |
| `media-range` | A list or a range as a part's type |
| `unread-blob` | A Blob not read yet |
| `unnamed-part` | An item of 3.2's array that is not an object |
| `boundary` | A boundary RFC 2046 does not allow, or one a part holds |

A header name that is not a token is left out of the operation, with a warning.

## Servers and security

`--sdk` prints no `servers`, `securitySchemes` or `security`. The SDK layer (`crates/flowapi-sdk`, the one `generate` writes a client with) reads them, Swagger 2.0's `host`, `basePath` and `schemes` included, and prints a table to put after the `--sdk` output: the servers with their variables, the security schemes, and each operation's method, path, own servers, security and how each response body is read. An operation's own `schemes` give its own servers; a scheme other than `http`, `https`, `ws` or `wss` is warned of and not used.

## Rust

```sh
flowapi openapi.json --target rust --sdk -o src/api.rs
```

`--target rust` is the [Rust command's](https://github.com/localixai/flowapi/blob/main/site/content/docs/getting-started.md#the-rust-command): the npm package prints TypeScript alone.

For each operation there is an input struct, `<op>_request(&input)`, which returns an `sdk::Request` (method, path, query, headers, and the body's content type and bytes) or an `sdk::RequestError` with the same `reason` codes (`Reason::code()`), and `<op>_response(status, headers, body)`, which returns an enum of the operation's responses or an `sdk::Error` that keeps the answer.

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

There is no I/O and no async. The runtime is a module printed once (`pub mod sdk`), and it needs only serde and serde_json, as the types do.

- Each parameter is written by the same rules, through a serde `Serializer` that writes straight into the request. A struct's members go in the order its schema names them, a map's (`additionalProperties`) in key order.
- The body is an enum of the media types: JSON and form bodies take their type, a multipart body or a media range its content type and bytes, any other type bytes. Parameters of a content type (`; charset=utf-8`) are yours to add.
- A form body's members are written by the description's Encoding Objects (and Swagger 2.0's `collectionFormat`), printed into each `<op>_request`: there is no table to pass.
- A response is an enum variant per status and media type: JSON read into its type (an empty or broken body is an error, never a default; a leading byte order mark is skipped), `text/*` a `String`, other bodies bytes. A range or `default` keeps the status.
- A JSON integer is the printed `Integer`: exact from `i64::MIN` to `u64::MAX`, past that the whole `f64` serde_json reads it as.

## How it is checked

Every row of the specification's Style Examples table and the pitfalls other generators had to fix are generated, compiled and called under Node: 51 style examples and 64 cases, each in its OpenAPI versions (489 runs), none of them different from what is expected ([conformance/results/sdk.md](https://github.com/localixai/flowapi/blob/main/conformance/results/sdk.md)). The SDKs of GitHub's, Stripe's and Cloudflare's descriptions are generated and type-checked.

The Rust SDK runs the same table, the cases and Rust's own (numbers as JavaScript writes them, integers past 2^53 exact, enums as their strings), compiled into one crate ([conformance/results/sdk-rust.md](https://github.com/localixai/flowapi/blob/main/conformance/results/sdk-rust.md)), and generates the SDKs of the same three descriptions ([conformance/results/sdk-rust-corpus.md](https://github.com/localixai/flowapi/blob/main/conformance/results/sdk-rust-corpus.md)).

Writing a request, measured against openapi-fetch's serializers: [bench/results/sdk.md](https://github.com/localixai/flowapi/blob/main/bench/results/sdk.md); the Rust SDK against progenitor's way: [bench/results/sdk-rust.md](https://github.com/localixai/flowapi/blob/main/bench/results/sdk-rust.md).

# A whole SDK

From a description and a short config, `flowapi-sdk.yml`, flowapi writes a TypeScript SDK's whole repository: the client, its runtime, a mock server, tests, a README and CI. This page covers the config, what the client does on every call, authentication, and how `generate` writes and rewrites the repository.

With npm, write `npx @localix-ai/flowapi` for `flowapi` in the commands below; the [Rust command](https://github.com/localixai/flowapi/blob/main/site/content/docs/getting-started.md#the-rust-command) is `flowapi` itself.

## The config

`flowapi-sdk.yml` names what a description cannot: the resources, a name for each operation, pagination, environments and authentication. Four commands read the description, so the person or agent writing the config does not have to:

```sh
flowapi summary openapi.json --tag pets               # the operations in compact JSON
flowapi config draft openapi.json -o flowapi-sdk.yml  # a first config
flowapi config check flowapi-sdk.yml --json           # every issue at once
flowapi config schema > flowapi-sdk.schema.json       # the format as JSON Schema
```

A description named `summary` or `config` is read by its path: `flowapi ./summary`.

### summary

The operations in compact JSON, each with the pagination it looks like it has. It stays under `--max-bytes` (60 KB): over it, it gives the tags with their counts, to be read one at a time with `--tag` or `--path`.

### config draft

A first config that passes the check, but for the warnings of a scheme the client cannot send itself. The same description written in another order gives the same draft.

- Every operation is in a resource.
- A method's name leaves out the words its resource already says: `actions/get-actions-cache-retention-limit-for-enterprise` in `actions` is `get_cache_retention_limit_for_enterprise`. It keeps a word that qualifies it (`users`' `list_followers_for_authenticated_user`), and where two names meet, both take a longer one.
- Every security scheme is listed with an environment variable named after the API and the scheme. A description without security gets a commented example and no `security`, so `config check` warns `config.auth.none` until it is declared or `security: []` is written.

### config check

The config is held to its format (a member it does not name is an error) and to the description:

- every operation is in a resource, or in `skip` with a reason;
- every reference names an operation, and a typo names the closest;
- names are compared as words, so `list_all` and `listAll` are one name;
- a method's pagination fits its operation's parameters and response schema;
- `auth` and `security` name schemes that exist ([below](https://github.com/localixai/flowapi/blob/main/site/content/docs/client.md#what-config-check-says-about-auth)).

Each issue has a code, a JSON Pointer, the YAML line and a hint.

## The client

`generate` prints the client in TypeScript: `src/api.ts` (the [`--sdk`](https://github.com/localixai/flowapi/blob/main/site/content/docs/sdk.md) output and the operations table), a class for each resource (`client.pets.photos.list(params, options)`), the client class with its options, and the runtime in `src/core/`. The runtime has no dependency and type-checks with `lib: ["es2022"]` alone. A call is awaited for its data; `asResponse()` and `withResponse()` give the raw response.

### Where a call goes

The first of these that is set:

1. the call's `baseURL`;
2. the client's `baseURL`;
3. the operation's own servers (an operation's over its Path Item's);
4. the config's environment;
5. the description's first server.

Each `{name}` in a server's URL is the caller's `serverVariables` value, checked against the variable's `enum`, or else its `default`. A relative server URL (`.`, `./v2`, `/v1`, or one of another document, written relative to the first) is resolved against `descriptionURL`, where the description is served (OpenAPI 3.1 and 3.2, "Relative References in API URLs"). A URL with a user name or password in it is never sent.

### Retries

By RFC 9110 9.2.2, a failed connection or a 408, 409, 429 or 5xx is retried when:

- the request is idempotent (GET, HEAD, OPTIONS, TRACE, PUT, DELETE);
- the server answers `x-should-retry: true` (`false` stops any retry);
- or it carries an idempotency key. With `defaults.idempotency_key: Idempotency-Key` in the config, every call of another method (POST, PATCH) sends a random key in that header, the same on each of its attempts, so the server can apply it once.

A POST without a key is never sent twice on the client's own. A 403 is not retried; a status that is no status code is read as a 5xx. `retries` is 1 unless the config says more, since a retry that failed is not retried again; a larger `maxRetries` is the caller's choice. The wait is what `retry-after-ms` or `Retry-After` ask (a wait past `maxRetryDelay` is refused), else a backoff.

### Redirects

The runtime follows redirects itself, not through `fetch`:

| Answer | What the client does |
| --- | --- |
| A 3xx with a `Location`, but 304, 305 and 306 | Follows it |
| 303 | A GET with no content |
| 301 or 302 to a POST | A GET, as browsers do |
| Any other method and status | Its method and content kept |
| A `Location` with no fragment | Keeps the request's |
| A loop, or a chain past 20 | Refused |
| Another origin | Refused unless `allowCrossOriginRedirects`, and then sent without the credentials |

A GET or HEAD with content, and an OPTIONS with content but no `Content-Type`, are refused before anything is sent.

### The rest of a call

- Each attempt is timed out with its body read; a stream's timer stops at its headers.
- Its listener is removed from the caller's `AbortSignal`. A deadline there (`AbortSignal.timeout`) is a timeout error, on a stream too; any other abort is `APIUserAbortError` on a call and ends a stream quietly.
- Credentials are masked in its logs.
- Lists are read by each pagination scheme, with a guard against a server that loops.
- Server-sent events and JSON lines are read whatever the chunks.

## Authentication

The client sends what an operation's security says, as OpenAPI writes it: the alternatives in order, the first it holds every credential of; the schemes of one alternative together; `{}` a credential that is optional; `security: []` none. An operation's own security wins over the description's, and a name in a referenced document is read from the entry document (Appendix F). Each scheme is an option of the client, else read from the environment variables `auth` names.

| Scheme | Sent as |
| --- | --- |
| `apiKey` | The key in its header, query parameter or cookie |
| `http` `bearer` | `Authorization: Bearer <token>`, the token held to RFC 6750's syntax |
| `http` `basic` | `Authorization: Basic <base64>` of the UTF-8 `user:password` (RFC 7617: no `:` in the user-id, no control character) |
| Another `http` scheme | `Authorization: <scheme> <credential>`. One that answers a challenge (`digest`, `negotiate`, `hoba`…) is refused, and a call gives `Authorization` itself |
| `oauth2`, `openIdConnect` | `Authorization: Bearer <token>`, a token or a function that gives one |
| `oauth2`, client credentials flow | The same, the token requested by the client ([below](https://github.com/localixai/flowapi/blob/main/site/content/docs/client.md#the-client-credentials-flow)) |
| `mutualTLS` | Nothing a request carries: the option `true`, and a `fetch` that presents the certificate |

A call none of whose alternatives can be met throws `CredentialError` before sending, naming the options and variables that would meet each. Credentials go only over `https:` or to `localhost`, `127.0.0.1` and `[::1]`; elsewhere the call throws `InsecureCredentialError`, unless `allowInsecureCredentials: true`, before any credential is read or token requested. A deprecated scheme still works, its option marked `@deprecated`.

### The client credentials flow

By RFC 6749 4.4: a POST of the form to `tokenUrl` (relative to the server's URL where it is relative, its query kept), the client's id and secret by HTTP basic and never in the body, the scopes the operation needs. The token is held until shortly before it expires, one request serves every call that waits on it, and it is requested again once on a 401. An error answer is a `TokenError`.

### In the config

`auth` declares what the description lacks, as the Security Scheme Object names it, and `security` lays over the operations' own: the top level for those with none, a method's over everything.

```yaml
auth:
  Token: { type: http, scheme: bearer, env_var: GITHUB_TOKEN }   # a scheme the description lacks
  ApiKey: { env_var: ACME_KEY }                                  # one it declares: options only
  Admin:
    type: http
    scheme: basic
    username_env_var: ACME_USER
    password_env_var: ACME_PASSWORD
  Service:
    type: oauth2
    token_url: https://login.acme.com/token
    client_id_env_var: ACME_ID
    client_secret_env_var: ACME_SECRET
    scopes: [read]
security: [{ Token: [] }, {}]                                    # a token, optional
```

### What config check says about auth

| Code | Level | When |
| --- | --- | --- |
| `config.auth.declared` | error | A scheme of the description is given a `type` again |
| `config.auth.unknown`, `config.security.unknown` | error | A name no scheme has |
| `config.auth.field` | error | A missing or foreign member |
| `config.auth.type`, `config.auth.in` | error | A `type` or `in` no scheme has |
| `config.auth.option` | error | An option of another kind, or without its pair |
| `config.auth.none` | warning | No operation needs a credential (`security: []` says so on purpose) |
| `config.auth.unlisted` | warning | An operation needs a scheme `auth` does not list |
| `config.auth.env` | warning | A scheme names no variable |
| `config.auth.refused` | warning | The description has a scheme that answers a challenge |
| `config.auth.mutual_tls` | warning | The description asks for a client certificate |
| `config.auth.deprecated` | warning | The description marks a scheme deprecated |

The generated repository's mock answers 401 with what is missing, its token endpoint holds the client to RFC 6749, its tests send made-up credentials of each kind, and its README has a row for every scheme.

## The repository

```sh
flowapi generate flowapi-sdk.yml --out .          # the repository, and .flowapi/lock.json
flowapi generate flowapi-sdk.yml --out . --check  # in CI: exits 1 when the output would differ
```

It is one package with no dependency at run time and `typescript` as its one development dependency.

| Part | What it is |
| --- | --- |
| The build | `tsc` twice, ES modules and CommonJS, each with its types; `exports` sends `import` and `require` each to its own |
| `scripts/` | POSIX scripts: `build`, `lint`, `test`, `check`, `mock` |
| The mock server | On `node:http`, printed from the description, strict where a client goes wrong (a path, a method, a required parameter, a body's media type), answering each operation with an example of its schema |
| Tests | A `node --test` file per resource, calling every method against the mock |
| `README.md` | Its counts and examples written from the config, never typed, each example compiled against the client by flowapi's tests |
| `api.md` | Every method's signature in the package's types |
| The rest | The repository's `AGENTS.md`, the license (MIT or Apache-2.0), CI on Node 20, 22 and 24, release-please's config |

The README's heading is `readme.title`, else the description's `info.title` with `TypeScript SDK` (`Twilio Studio API` is `Twilio Studio TypeScript SDK`). Its first paragraph is `readme.intro`, else `package.description`, which is also `package.json`'s description and defaults to a sentence of `info`; `package.keywords` go to `package.json`. Each method's doc comment is its operation's summary and description as plain text, with a link to its `externalDocs` and `@deprecated` where the description says so.

### Writing it again

`.flowapi/lock.json` holds the hash of every file written, of the description and of the config.

- A generated file changed by hand since is a conflict: nothing is written and `generate` exits 1.
- `src/lib/` and `examples/` are yours; `CHANGELOG.md` is written once.
- A file the lock does not list is never touched.
- A file no longer generated is deleted, unless it was changed.
- Every write is staged first, so a refusal leaves the folder as it was.

# JSON-RPC protocols

`flowapi rpc` writes a JSON-RPC protocol in the ACP convention as a TypeScript or a Rust module for a client or a server: the types, each side's methods and a peer with no I/O. The TypeScript module's decoders accept exactly what each schema accepts; the Rust types leave a `pattern` or a `minimum` unchecked.

## What it reads

The protocol is a JSON Schema 2020-12 document. Its `$defs` are the types, and a few `x-` keys say the rest:

- `x-methods`: for each side, the requests it handles (params and result) and the notifications it takes;
- `x-meta`: the `_meta` keys and the types that carry them;
- `x-errors`: the error codes and the type of each one's `data`;
- `x-deserialize-*`: how leniently a property is read.

ACP v1 has no `x-methods`; its methods are read from its message unions. An extension is a document of the same form read over the protocol with `--extend`. It can add methods, `_meta` keys and error codes, but it cannot redefine one or add a side. An `x-` key flowapi does not know is a warning.

The command is in flowapi 0.4.0 and later, in the Rust command and in the npm package alike. The Rust module (`--target rust`) comes from the Rust command, in 0.6.0 and later.

## What it writes

```sh
flowapi rpc schema.json --extend ext.json -o src/acp              # both sides
flowapi rpc schema.json --extend ext.json --as client -o src/acp  # the client alone
```

- `types.ts`: the types, printed as for any JSON Schema.
- `protocol.ts`: each side's requests (`<Side>Requests`, every method to `{ params, result }`) and notifications (`<Side>Notifications`), the `_meta` keys and their carriers, the error codes with their `data`, and `createPeer` typed by all of them. A method the protocol marks unstable or deprecated is `@experimental` or `@deprecated`.
- `decoders.ts`: `decode<Name>` for every type.
- `runtime/`: the peer.
- `index.ts`: all of it, exported.

An open union is one whose last branch takes the variants a later version adds, by excluding the other branches' tags with `not`, as ACP's `SessionUpdate` does. For each one, `protocol.ts` has `Known<Name>`, the variants the protocol names, and the guard `isKnown<Name>`. After the guard, a `switch` on the tag narrows.

`--as <side>` writes the module for one side: decoders only for what that side receives (the params of what it handles, the results of what it sends, every error code's `data`, the `_meta` values on those), and its own peer alone. Its `protocol.ts` also gives `ReceivedCarriers`, the carriers of the `_meta` keys that side receives.

Diagnostics print as they do for a description, and an error writes nothing.

## The peer

```ts
import { createPeer } from './acp/index.js'

const client = createPeer({
  as: 'client',
  to: 'agent',
  handlers: {   // every request the client handles: leave one out and this does not compile
    'session/request_permission': async () => ({ outcome: { outcome: 'cancelled' } }),
    'elicitation/create': async () => ({ action: 'cancel' }),
    'mcp/message': async () => ({ result: null }),
  },
  notifications: { 'session/update': ({ update }) => render(update) },
})
client.subscribe((frame) => socket.send(frame))   // frames out
socket.onmessage = (e) => client.receive(e.data)  // frames in
socket.onclose = () => client.end()

const answer = await client.request('session/prompt', { sessionId, prompt: [{ type: 'text', text: 'hi' }] })
```

The peer reads no socket and starts no process. Frames go in through `receive` (JSON text, a message or a batch) or `receiveValue` (a message already parsed, such as a webview's `postMessage`) and come out through `subscribe` or `drain`. `createPartialPeer` takes any of the handlers and answers the other requests "method not found". The peer uses the platform's timers unless given others (`timers`).

A handler that throws an `RpcError` answers with it. Anything else it throws is answered with -32603 and the error's message, which the other side reads, so keep paths and secrets out of it; the error itself goes to `onIssue` with the request's `id` and `method`. So is a result that JSON cannot write, such as a function or one with a BigInt. A notification the protocol does not name goes to `onIssue` as `unknown`: the other side may be newer than the module. One it names, with no handler, is passed over in silence.

What a subscriber throws rejects the request or is thrown by the `notify` whose frame it was; when the frame is an answer, or a notification that waited for a subscriber, it goes to `onIssue`. A request that another subscriber took is also cancelled, as at a timeout. What `onIssue` throws is dropped.

### Order

What arrives reaches your code in the order it came over the wire. When a response settles a request, the next message waits for a turn of the event loop (`turn`; the platform's `setImmediate`, `MessageChannel` or `setTimeout` when not given), so the code awaiting that request runs first, however many `await`s deep. A `session/update` cannot reach its handler before the `session/new` answer that came ahead of it. Code that waits on I/O or a timer in between is not waited for, and handlers that await run side by side.

### Cancellation and stopping

A request takes a `signal`, a `timeoutMs` and an `onProgress`. `timeoutMs: Infinity` waits without end, over the peer's default too, and a time the platform's timers cannot hold (over 2^31-1 ms) is a `RangeError`. Cancellation is the protocol's own, read from the document. In ACP, aborting the signal sends `$/cancel_request`, a `$/cancel_request` from the other side aborts the handler's `signal`, and a handler that gives up is answered with -32800. A protocol that names no cancellation code takes one from the host (`cancelled`); where the protocol names one, `createPeer` refuses another at compile time. A protocol without progress notifications (ACP has none) takes the host's convention (`progress`).

Call `end()` when the transport closes: what already arrived is still delivered in order, then the requests in flight are rejected and the handlers still working aborted. `close()` stops the peer at once. Either way, it sends nothing more.

## The decoders

`createPeer` decodes everything that arrives before a handler or a caller sees it: a request's params, a notification's params, and the result of each request the peer sent. Params that do not fit, or that the method requires and the request leaves out, are answered with -32602 and the JSON Pointer where they failed. A result that does not fit rejects its request with a `PeerError`, and a notification that does not fit goes to `onIssue`. Pass `decoders: false` to hand code the values as they arrived, or other decoders in their place.

A decoder accepts exactly what its JSON Schema 2020-12 accepts, every asserting keyword included (`unevaluatedProperties`, `unevaluatedItems` and `$dynamicRef` among them). It refuses everything else with a JSON Pointer and a reason. `format` is an annotation, as 2020-12 reads it. A `pattern` is checked when the module is written. One that is not an ECMAScript regular expression under the `u` flag is an error, and so is one that Node.js 20, the oldest engine the decoders target, would not compile: a modifier group such as `(?i:…)`, which ECMAScript 2025 added, or a script that Unicode 16 or 17 added. That way a module never throws where it loads.

The protocol's tolerance rules apply on top. `x-deserialize-default-on-error` turns a property that does not fit into its `default`, leaves it out when it is optional, or gives it its type's empty value. `x-deserialize-skip-invalid-items` drops the array items that do not fit, and `x-deserialize-default-on-null` reads `null` as the `default` or the empty value. A rule that fires works on a copy, and the value received stays as it was. The decoders import nothing.

### How they are checked

Each group of the official JSON Schema Test Suite that applies to 2020-12 is compiled into a decoder, and each of its cases is decoded under Node. A valid case refused or an invalid case accepted counts as a failure, and there is no list of exceptions. 1314 of 1314 cases come out as the suite marks them, in 407 of the 409 groups; the other two name a meta-schema the decoders do not read ([conformance/results/suite-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/suite-decode.md)).

The random schemas of [conformance](https://github.com/localixai/flowapi/blob/main/site/content/docs/conformance.md) go through the decoders too: on 600 schemas with 12 values each, flowschema and the decoders agree on all 7200 values ([conformance/results/props-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/props-decode.md)).

On ACP's `session/update`, 215 bytes a message on average, the decoder takes 86 ns, so `JSON.parse` and the decoder together take 24% longer than `JSON.parse` alone. The zod validator ACP's own TypeScript SDK 2.9.1 checks the same notification with, from the same schema, takes 15,158 ns: the decoder is 176 times faster ([bench/results/decode.md](https://github.com/localixai/flowapi/blob/main/bench/results/decode.md)).

## In Rust

```sh
flowapi rpc schema.json --extend ext.json --target rust -o src/acp
```

The folder is a module, declared with `mod acp;`. It needs `serde` (with `derive`) and `serde_json` (with `raw_value`), and nothing else: no async runtime, no clock and no threads.

- `mod.rs`: the module, and `protocol.rs`: for each side a type that stands for it (`Agent`) and a module of what it handles (`agent`), with a type per method that has its name, params and result, and an enum of the requests and one of the notifications that reach it. `meta` has the `_meta` keys and `errors` the error codes, each with the type of its value.
- `types.rs`: the types. Each is `Serialize` and `Deserialize`, and a struct has a `new` of its required properties. What reads a type is printed with it rather than derived: there is one copy of it in a program, however the value comes, and a union or a field that may be refused adds none.
- `rpc.rs` and `rpc/`: the peer.

A program that speaks a few methods of a large protocol names them, each with an `--only`:

```sh
flowapi rpc schema.json --target rust --only initialize --only session/prompt --only session/update -o src/acp
```

The module then has those methods and the types they reach, under the names they have in the whole. To its peer any other method is one this side does not have: a request of it is answered so, and a notification is an `Issue`. A program built with only the methods it uses is smaller than one with the whole module.

A build script can write the folder too, with the crates `flowapi`, `flowapi-rpc` and `flowapi-rpc-rust` (`generate`, or `generate_only` with the methods), and the module is taken in from there:

```rust
mod acp {
    include!(concat!(env!("OUT_DIR"), "/acp/mod.rs"));
}
```

```rust
use acp::client::{Notification, Request};
use acp::{Agent, Client, Event, Failure, Peer, agent, types};

// The client's side of a connection to an agent. `Done` is what your code makes of an answer.
enum Done { Prompted(Result<types::PromptResponse, Failure>) }
let mut peer: Peer<Client, Agent, Done> = Peer::new();

let hello = types::PromptRequest::new(session, prompt);
let sent = peer.request::<agent::SessionPrompt>(&hello, Done::Prompted)?;
transport.send(&sent.text);

for event in peer.receive(&transport.next_line()?) {
    match event {
        Event::Request(Request::SessionRequestPermission(ask, reply)) => {
            let answer = reply.result(&decide(ask));
            peer.respond(answer).map(|text| transport.send(&text));
        }
        Event::Request(other) => refuse(other),
        Event::Notification(Notification::SessionUpdate(n)) => render(n.update),
        Event::Notification(_) => {}
        Event::Answer(Done::Prompted(answer)) => finish(answer),
        Event::Cancelled(id) => stop(id),
        Event::Send(text) => transport.send(&text),
        Event::Issue(issue) => log(issue),
    }
}
```

`request` takes only a method the other side handles, and its params and its answer have that method's types. What becomes of the answer is the closure's: a value of your own, as here, or a message sent down a channel. A `Reply` answers its request once. It can go to another thread, and what it makes goes to `respond`, which gives the text to send: at once, or for a request that came in a batch, when the whole batch is answered. A text that is not JSON, a method this side has not and params of another type are answered by the peer itself (`Event::Send`).

`give_up` ends a request that took too long, by your clock, and gives the text that cancels it where the protocol has one. `close` ends the connection and gives an answer to every request in flight.

The protocol's tolerance rules are in the types: a property that does not fit is read as its rule says wherever the type is read, and the rest of the message with it. Unlike the decoders, the Rust types do not check what no Rust type states, such as a `pattern` or a `minimum`; the doc comment of such a type names what it leaves unchecked. What `serde_json` cannot hold is an error of the whole message, a tolerance rule or not: a number past `f64` such as `1e400`, or a string cut inside a surrogate pair.

On ACP's `session/update`, 268 bytes a whole message on average, the peer takes 689 ns to read one into its type. ACP's own Rust types, behind an envelope read first, take 1,277 ns, and `serde_json` alone, into a `Value` with no types, 867 ns ([bench/results/rpc-rust.md](https://github.com/localixai/flowapi/blob/main/bench/results/rpc-rust.md)).

## The standard

Both peers are held to [JSON-RPC 2.0](https://www.jsonrpc.org/specification). Its page is pinned in the repository and read into 52 statements, 50 of which a peer answers for. A test covers each of them, and both peers run every example the specification gives. The other two are permissions neither peer takes: to send requests in a batch, and to have system extensions.

## From npm

```sh
npx @localix-ai/flowapi rpc schema.json --as client -o src/acp
```

```ts
import { rpc } from '@localix-ai/flowapi'
import { readProtocol } from '@localix-ai/flowapi/node'

const { documents, layers } = await readProtocol('schema.json', ['ext.json'])
const { files, diagnostics } = await rpc(documents, layers, { as: 'client' })
```

The package writes the Rust command's files byte for byte. `rpc` runs in a third WebAssembly module, `flowapi-rpc.wasm`, which nothing else loads.
