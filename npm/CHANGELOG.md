# @localix-ai/flowapi

## Unreleased

### Minor Changes

- The SDK's client throws `APIConnectionTimeoutError` when the call's `signal` is a deadline that passed
  (`AbortSignal.timeout`), and a stream cut by one throws it too. It was `APIUserAbortError`, and the
  stream ended as if it were whole. Any other abort is as it was.
- Names keep the letters of every alphabet: a schema named `Питомец` or `Café` gives a type of that
  name, not `_______` or `Caf`. Code that uses such a type has to follow the new name.
- `rpc`'s peer tells `onIssue` of a handler that failed (`kind: 'request'`) and of a notification the
  protocol does not name (`kind: 'unknown'`): two more members of `PeerIssue`.
- A mistyped flag is answered with the reason and the command's usage line, not the whole help.

### Patch Changes

What is fixed in generated code reaches an SDK or a protocol's module when it is generated again.

- The SDK's client reads a stream to its end however long it lasts: `timeout` covers it up to its
  headers. It reads an `offset` or `page` list to its end when the server gives fewer items a page
  than asked, and follows an integer `cursor`. With `allowCrossOriginRedirects` it no longer sends
  the credentials to the origin a list's page was redirected to.
- `config check` and `generate` refuse a pagination scheme that pages by a member of the request's
  body (`config.pagination.body`), which the client cannot send.
- `config draft` leaves `limit` out of an `offset` scheme whose answer says only `has_more`: with it,
  a list whose pages the server caps ended early.
- `rpc`'s peer answers a request whose result JSON cannot write with an internal error, and one
  without the `params` its method requires with "invalid params". A subscriber, a decoder, a
  progress convention or an `onIssue` of the host's that throws no longer ends the process or loses
  other frames, and a request that one subscriber threw at and another took is cancelled.
  `timeoutMs: Infinity` waits without end; NaN, a negative number and a time over 2^31-1 ms are a
  `RangeError`.
- `rpc`'s decoders check a base64 `pattern` and `uniqueItems` over plain values in one pass: a valid
  string of millions of characters was refused, and a long array held the thread.
- Text of a description no longer becomes code: an `http` scheme or a 3.2 method that is not an HTTP
  token is left out with a warning, and a JSON-RPC side's name cannot end a comment.
- A description split over files is read by a path that climbs with `..`, is one document however
  its path is spelled, and may name a file with an escape (`my%20pet.yaml`) or by an absolute path.
- `flowapi generate` does not write through a symbolic link at a temporary name, and, stopped by a
  file it did not write, says to name another folder with `--out` instead of deleting the file.

## 0.6.0

### Minor Changes

- The peer `rpc` writes takes a request whose `id` is `null` and answers it with `null`, as JSON-RPC
  2.0 allows: a handler's `ctx.id` is `string | number | null`. Code that stores it as an `RpcId` has
  to allow `null`. `params: null` reaches a handler as no params.
- A protocol that names a method `rpc.…`, or an error code JSON-RPC keeps to itself, is told so
  (`rpc.reserved`, a warning).

### Patch Changes

- The peer answers "Invalid Request" to a message with neither `method`, `result` nor `error`, and to
  one whose `params` are a string, a number or a boolean. An answer with both a `result` and an
  `error`, or of another version, rejects its request with a `decode` failure.

## 0.5.0

### Minor Changes

- A JSON Schema whose root holds only definitions (`$defs`, or draft-07's `definitions`) gives a type
  per definition, by its key. MCP's `schema.json` is one. It gave a single `Root` that accepts any
  value.
- A type flowapi makes itself (an `allOf` merged, a union of a pattern's and the other properties'
  values) is named after where it is first used, as `ViewSortByItem`, no longer `Merged`, `Merged2`…
  Code that names the old types has to rename them. An object's `additionalProperties` type used in
  one place is written in that place.

### Patch Changes

- The peers `rpc` writes share one `MessageChannel` where the platform has no `setImmediate`. Each
  made its own, and stayed in memory after `close`.
- The command answers `--target rust` by naming the Rust command that has it, instead of "unknown
  flag".

## 0.4.0

### Minor Changes

- `flowapi rpc <protocol.json> [--extend <extension.json>]… -o <dir> [--as <side>]` and `rpc(documents, layers, { as })` (or `loadRpc()`, with `readProtocol` from `./node`) write a JSON-RPC protocol in the ACP convention as a TypeScript module, the Rust command's files byte for byte: the types, each side's method tables, the `_meta` keys and error codes, `Known<Name>` and `isKnown<Name>` for each open union, decoders that accept exactly what each schema accepts, and a peer with no I/O, typed by the tables, that applies them by default and hands code what arrives in the wire's order. With `as` the module is for one side alone, with decoders only for what it receives. `rpc` runs in a third module, `flowapi-rpc.wasm`, which nothing else loads.

## 0.3.0

### Minor Changes

- f3f940c: The SDK writes request bodies by the description's Encoding Objects: by name, by position
  (3.2's `prefixEncoding` and `itemEncoding`) and nested, with `style`, `explode` and
  `allowReserved` for form members, and Swagger 2.0's `formData` `collectionFormat`. A form body
  written from its content is percent-encoded by WHATWG's rules (a space as `+`), as OpenAPI 3.2
  asks.
- 2301860: SDK authentication: the generated client sends every kind of security scheme as OpenAPI and RFC 6749, 6750 and 7617 say (API keys, HTTP bearer and basic, other HTTP schemes, OAuth 2.0 and OpenID Connect tokens, and OAuth 2.0's client credentials grant run by the client itself), follows `security` exactly (alternatives in order, `{}`, `[]`, an operation's own over the description's, Appendix F), sends credentials only over TLS or to a loopback host unless `allowInsecureCredentials` is set, and throws `CredentialError`, `InsecureCredentialError` or `TokenError` before sending what it cannot. `flowapi-sdk.yml` declares the schemes and `security` a description lacks (`auth.<name>.type`, `security`, a method's `security`); `config check` has the `config.auth.*` and `config.security.unknown` codes, `config draft` names a variable for every scheme, and the generated repository's mock, tests and README cover each.
- 32637b7: The generated client follows RFC 9110 on retries and redirects and the OpenAPI text on servers. A
  POST, a PATCH or another method that is not idempotent is retried only when the server answers
  `x-should-retry: true`, or when `defaults.idempotency_key` in `flowapi-sdk.yml` names a header:
  then each call sends a random key in it, the same on its retries. A 403 is never retried, and the
  default `retries` is 1. Every 3xx with a `Location` is followed except 304, 305 and 306; a
  redirect loop is refused at once, and a `Location` with no fragment keeps the request's. Server
  variables take the caller's `serverVariables` (checked against each `enum`), a relative server URL
  is resolved against `descriptionURL`, and a URL with a user name or password is never sent.

### Patch Changes

- fb3337f: The SDK writes Swagger 2.0's `collectionFormat` in a path, a query and a header: `csv`, `ssv`,
  `tsv` and `pipes` in each (`tsv` was written as `csv`), `multi` in a query, and an Items Object's
  own `collectionFormat` for the arrays inside an array.

## 0.2.0

### Minor Changes

- 79e2e37: The command runs the Rust command's commands for an agent that writes an SDK's config,
  `flowapi-sdk.yml`: `flowapi summary <description> [--tag T] [--path P] [--max-bytes N]`,
  `flowapi config draft <description> [-o file]`, `flowapi config schema` and
  `flowapi config check <config> [--spec D] [--json]`, with the same arguments, output and exit
  codes, byte for byte. The API gives them as `summary`, `configDraft`, `configSchema` and
  `configCheck` (every issue as data, as the text `config check` prints and as its `--json`), and
  `loadSdk()` gives them synchronous with `configSpec`, the `spec` a config names, for the host to
  read before the check. They are a second module, `flowapi-sdk.wasm` (about 415 KB gzipped),
  loaded only when one of them is first used: `generate` and `references` load `flowapi.wasm` alone,
  as before.
- ff4c575: `flowapi generate <flowapi-sdk.yml> --out <dir> [--check]` runs through the package as the Rust
  command runs it: the same files byte for byte, the same `.flowapi/lock.json`, the same messages
  and exit codes, by the same rules (all or nothing; a generated file edited by hand is a conflict;
  `src/lib/` and `examples/` kept; an unchanged file no longer generated deleted, a changed one kept
  with a warning; a path out of `--out` or through a symbolic link refused; `--check` writes
  nothing). The rules run in `flowapi-sdk.wasm`; the package reads the disk and makes the changes.
  `loadSdk()` gives the two halves without a disk: `repoFiles` (the repository and its lock) and
  `repoPlan` (what writing it changes, given what is on disk).
- e6b6bd0: YAML descriptions are read, as the Rust command reads them and by the same code: `.yaml` and
  `.yml` files, and under any other name a text that does not open with `{` or `[`, the YAML files a
  `$ref` names too. A diagnostic names the YAML line and column, and a YAML text that JSON cannot
  hold is an error with the code `yaml.syntax`, printed by the command as the Rust command prints
  it. In the API a document's `uri` says whether its text is YAML; `references(text, uri)` takes it
  too (without one the text is JSON, as before). The module is about 43 KB larger gzipped.
- 3e7896a: The TypeScript SDK reads binary responses as bytes, as the Rust SDK does. `<op>Response(status,
  headers, body)` takes `body: string | Uint8Array` and reads it by the type sent: JSON parsed,
  `text/*` a `string`, any other a `Uint8Array` (an `application/octet-stream` or `image/png` body
  was a string before, and bytes that were not UTF-8 were lost on the way). The response union says
  `Uint8Array` for such a type. Bytes given for JSON or text are read as UTF-8, and bytes that are
  not UTF-8 there read as `response: null` with the body as given; a string given for a binary type
  is encoded as UTF-8. `flowapiReadsBytes(contentType)` (exported) says which bodies are read as
  bytes, so a client can read those with `arrayBuffer()` and the others with `text()`.
- 4442ddd: The TypeScript SDK writes `multipart/form-data` request bodies (it took a string you had encoded).
  `<op>Request` takes the body's value as its schema says, a string member also as a file
  (`Uint8Array`, `flowapiFile(bytes or text, name, type)`, or `await flowapiBlob(blobOrFile)`), and
  returns the parts as bytes with `content-type: multipart/form-data; boundary=...`: files as file
  parts (the name's last path segment, `blob` when none), strings, numbers and booleans as text, objects
  as JSON, an array's items one part each under its name in order. The body's `encoding` (the
  Encoding Object's `contentType` and `headers`, given by you: the description's is not read yet)
  sets a part's type and headers. The boundary is the content type's, or 128 random bits from
  `globalThis.crypto`. A request body neither JSON, text nor a form may be given as a `Uint8Array`,
  and `$Request.body` is `string | Uint8Array`. `<op>Request` refuses names, file names, types and
  headers that would change the parts (a CR, LF or NUL, a quote, `..`), `null`, a Blob not read yet
  and a boundary a part holds, with new `FlowapiRequestError` reasons. A schema named `Promise`,
  `ArrayBuffer`, `FlowapiRequestError`, `FlowapiFile` or `FlowapiEncoding` is declared under another
  name with the SDK, with a warning.

## 0.1.0 — 2026-11-24

- First version: flowapi's generator compiled to WebAssembly, with `generate`, `load`,
  `formatDiagnostic`, `@localix-ai/flowapi/node` (`generateFile`, `readDescription`) and the
  `flowapi` command. JSON only.
- The `sdk` option and the command's `--sdk`: each operation's request and response functions
  after the types, with no HTTP library, byte for byte what the Rust command prints. Swagger 2.0
  descriptions are read too.
