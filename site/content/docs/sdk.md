# The SDK

With `--sdk`, flowapi prints two functions per operation after the types: one writes the request and sends nothing, the other reads the answer you got back. This page covers how parameters and bodies are written, how a response is read, what a request is refused for, and the Rust version.

With npm, write `npx @localix-ai/flowapi` for `flowapi` in the commands below; the [Rust command](getting-started.md#the-rust-command) is `flowapi` itself.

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

The output imports nothing: the runtime is a few functions printed once. With `--sdk` the base URL and authentication are yours to add; `flowapi generate` writes [a whole client](client.md) that reads `servers`, `securitySchemes` and `security`.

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
| `application/x-www-form-urlencoded` | An object, written as a form ([below](#forms)) |
| `multipart/form-data` | An object, a part per member ([below](#multipart)) |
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

In TypeScript the JSON is read by `JSON.parse`, which rounds an integer past 2^53 to the nearest `number`. The [Rust SDK](#rust) keeps integers of up to 64 bits exact.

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

`--target rust` is the [Rust command's](getting-started.md#the-rust-command): the npm package prints TypeScript alone.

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
