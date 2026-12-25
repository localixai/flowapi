# Changelog

## 0.7.0 — 2026-12-25

### Changed

- The TypeScript SDK throws `APIConnectionTimeoutError` for a call whose `signal` is a deadline that
  passed (`AbortSignal.timeout`, alone or in `AbortSignal.any`), and does not try it again. It was
  `APIUserAbortError`: code that catches that one for its own deadline has to catch the timeout. A
  stream cut by such a deadline throws it too, where it ended as if it were whole. An abort for any
  other reason is as it was: `APIUserAbortError` for a call, a quiet end for a stream. `Stream.of`
  takes the signal where it took a function.
- Rust: a union whose members only a `discriminator` tells apart is read by it. The string at
  `propertyName` picks the member, by `mapping`, else by the schema's name, else 3.2's
  `defaultMapping`; a value that member does not take is still read as another, as the schema allows.
  `{"petType": "dog"}` was read as the first member whose fields fit, so a `match` on the enum could
  take a dog for a cat: the same answers may now come as another variant. A union whose members state
  their strings themselves was told apart already.
- Names in every alphabet: a schema named `Питомец`, `宠物` or `Café` gives a type of that name, in
  TypeScript and in Rust, and Rust's fields and variants keep their letters too (`имя`, not `field`).
  Letters outside ASCII were dropped or made `_`: `_______`, `Caf`, `field2`. For such a description
  the types, the operations' functions and Rust's fields are named anew, code that uses them has to
  follow, and a name numbered beside them may take another number. A name of ASCII letters is as it
  was. What an identifier cannot hold still parts words; an accent written apart from its letter is
  dropped, and a wide Latin letter is the plain one.
- The TypeScript JSON-RPC peer tells `onIssue` of two things it kept to itself: a request whose handler
  failed (`kind: 'request'`, with its `id`, `method` and the `error` thrown; the other side is answered
  with an internal error, as before) and a notification the protocol does not name (`kind: 'unknown'`,
  with its `method`), as the Rust peer does. `PeerIssue` has these two members more, so a `switch` that
  must name each kind has to name them. `protocol` holds each side's `notifications`.
- A mistyped flag or a missing argument is answered with the reason and the usage line of the command at
  hand, in the command and in the npm package; the whole help, 49 lines, came after the reason. The exit
  code is 2, as before.
- The plugin's skills no longer let an agent run any shell command or install any npm package without
  asking: the judge has no `--generate "<command>"`, and only `npm install --no-audit --no-fund` and
  `npm pack --dry-run`, with no package named, run unasked. `FLOWAPI_PLUGIN_FLOWAPI` in the
  environment still names another flowapi.

### Fixed

- TypeScript decoders check a string held to the canonical padded base64 `pattern` with a loop
  in one pass, not the regular expression. On a string of millions of characters (a file of
  3.5 MB or more) the expression ran out of stack in V8 and answered false in JavaScriptCore, so
  a valid value was refused. The loop gives the pattern's answer on every string (test D15).
- The TypeScript SDK holds a description to HTTP's own grammar where its text became code. An `http`
  scheme that is not a token (RFC 9110) could end a string in the generated `tests/auth.test.mjs`,
  and a 3.2 method in `additionalOperations` the doc comment of a client's method: each is left out,
  with a warning (`security.scheme.token`, `operation.token`), and what is printed is escaped. The
  config's `auth.<name>.scheme` is a token too (`config.auth.scheme`). A line break in a path stays
  in the comment `config draft` names the route in.
- `flowapi rpc`: a side's name that holds `*/` no longer ends the comments of `protocol.ts` it is
  named in.
- Rust: a line break in a path, a method or a JSON-RPC side's name stays in the `///` comment that
  names it; what followed it was printed as an item.
- Rust: a code block in a description is never a doctest of the crate that holds the types. Only an
  unmarked fence was marked `text`; now each one is (its language is dropped, as rustdoc runs
  `text,rust`), whatever its length, its character and the quote or list item it stands in, and
  no line is code by its indent. A fence after a comment or a `<pre>` of several lines is plain text;
  one after a task's box (`- [ ]`) goes to a line of its own, and the box is text.
- `flowapi generate` (the command and the npm package) no longer writes through a symbolic link found
  at a temporary name (`.<name>.flowapi-new`): what is there is removed and the file made new.
- The TypeScript SDK reads a stream to its end however long it lasts: `timeout` covers it up to its
  headers. A stream was cut at `timeout` (60 s by default) with "the stream broke off".
- The TypeScript SDK reads an `offset` or `page` list to its end when the server gives fewer items a
  page than `limit` asks for: the member the config names decides (`total` for `offset`, `total_pages`
  or `has_more` for `page`), and a short page ends the list only where the config names none or the
  answer lacks it. Items were lost in silence. An `offset` scheme has no `has_more`: where the answer
  says only that, leave `limit` out of the scheme's `request` and the list is read to an empty page.
  `config draft` does so; it wrote the `limit`, and a list the server caps lost items in silence.
- The TypeScript SDK follows a `cursor` list whose next token is an integer, which `config check`
  accepts: the list ended after its first page. `0` ends the list, as an empty string does.
- With `allowCrossOriginRedirects`, the TypeScript SDK no longer sends the credentials to the origin a
  list's page was redirected to: a `next` link there was followed as if it were the API's own. A list
  follows links on the origin it was asked at and refuses any other.
- The TypeScript SDK's `APIUserAbortError` has the signal's `reason` as its `cause`.
- `config check` and `generate` refuse a pagination scheme whose cursor, offset or page number is a
  member of the request's body (`config.pagination.body`). It passed, and the client, which pages by
  parameters, read the first page twice and stopped.
- The TypeScript JSON-RPC peer answers a request whose result or error data JSON cannot write (a
  BigInt, a cycle) with an internal error (-32603), and the rest of its batch goes out. The other side
  waited in vain, and Node ended the process on the unhandled rejection. So it did when a subscriber,
  a decoder of the host's or its progress convention threw. A decoder's throw is answered -32603 at a
  request and rejects the call at a result; the others go to `onIssue`, a frame that could not be
  handed over as `kind: 'frame'`, and what `onIssue` itself throws is dropped. Every subscriber gets a
  frame, whichever of them throws. A request that cannot be written or handed over rejects and no
  longer stays in `pending`; one that another subscriber took is cancelled too, as at a timeout.
- The TypeScript JSON-RPC peer answers a request whose result JSON leaves out (a function, a symbol, a
  `toJSON` that gives nothing) with an internal error too. Its answer had neither `result` nor `error`.
- A subscriber of the TypeScript JSON-RPC peer that throws at a frame that waited for it loses none of
  the frames behind it, and `subscribe` returns its undo. The throw rejects the request whose frame it
  was; for a reply, a cancel or a notification it goes to `onIssue`.
- The TypeScript JSON-RPC peer answers a request without the `params` its method requires with "invalid
  params" (-32602), as the Rust peer does, and such a notification goes to `onIssue`. The handler was
  called with `undefined`, and its first read was answered as an internal error.
- `timeoutMs: Infinity` of the TypeScript JSON-RPC peer waits without end, over the peer's default too:
  the request was given up at once. NaN, a negative number and a time over 2^31-1 ms, which no timer of
  the platform holds, are a `RangeError`, for the default when the peer is made.
- TypeScript decoders check `uniqueItems` over strings, numbers, booleans and `null` in one pass. Every
  pair was compared, so a message of a megabyte, 100,000 strings, held the thread for seconds. Objects
  and arrays are still compared in pairs.
- A description split over files is read from any folder: `flowapi ../specs/api.yaml`, a config's `spec:
  ../specs/api.yaml` and a `$ref: ../common/x.yaml` from the current folder ended with "`$ref` names
  nothing", though the files were there.
- The description is one document however its path is spelled: with `./api.yaml` or `specs/../api.yaml`, a
  file that refers back to `api.yaml` gave its schemas a second time, as other types. With a doubled
  slash (`specs//api.yaml`, as `$DIR/api.yaml` is when `DIR` ends in one) every `$ref` to another file
  ended with "`$ref` names nothing".
- A description split over thousands of files is read in time that grows with their number, not its
  square.
- npm: the command and `./node` read the file a `$ref` names with an escape (`my%20pet.yaml` is `my
  pet.yaml`) or by an absolute path, as the Rust command does. The reference was said to name nothing.
- A large JSON description with many findings prints them at once: each one's line was counted from the
  start of the file.
- `flowapi generate` that stops at a file it did not write, such as the README of the project it was
  run in, says to name another folder with `--out`. Its advice was to delete the file.
- The plugin: `/flowapi:sdk` and `/flowapi:update` given a URL download the description first. They
  offered to keep the URL, which no command reads.
- Rust: the file no longer gives its user's build two warnings: serde's traits are imported only
  where a type uses them, and an item whose name the description does not write in camel case
  (`foo_bar`) says `#[allow(non_camel_case_types, …)]`, which names clippy's `allow_attributes` and
  `allow_attributes_without_reason` too. An `#[expect(non_camel_case_types)]` on the module can go: it
  is no longer met.
- Rust: a schema named `Default`, `From`, `Into`, `Eq`, `Ord` or `PartialOrd` (in a JSON-RPC module
  `Sized` or `FnMut` too) is declared as `Default2`, with a warning. Beside an integer or a union read
  by a property the file did not compile; code that names such a type in a file that did has to rename it.

## 0.6.0 — 2026-12-23

### Added

- `flowapi rpc --target rust`: a JSON-RPC protocol as a Rust module, for either side of it. Each
  method is a type with its name, params and result; what a side is sent is an enum, each request
  with the one reply it waits for, so a `match` that leaves a method out does not compile, and
  neither does a request of a method the other side has not. The peer is JSON-RPC 2.0 with no I/O,
  no async runtime and no clock: texts in and out, batches, ids kept as they came, the protocol's
  cancel. `_meta` keys and error codes have the types of their values. A property the protocol
  says to read in spite of its value (`x-deserialize-*`) is read so by its type, and a struct has
  a `new` of its required properties. The module needs `serde` and `serde_json` (with `raw_value`).
  What reads a type is printed with it, once, instead of derived for every way a value comes: ACP's
  `session/update` takes 689 ns a whole message where ACP's own Rust types take 1,277 ns, and a
  program carries less than half of the code.
- `flowapi rpc --target rust --only <method>`, as often as there are methods: the module of those
  alone, with the types they reach under the names they have in the whole. In Rust,
  `flowapi_rpc_rust::generate_only`. A build script's folder is taken in by `include!`.
- JSON-RPC 2.0 is in the requirements ledger, from the specification's own page
  (`conformance/specs/jsonrpc/2.0.html`): each of its statements that a peer answers for is covered
  by a test, and both peers, TypeScript and Rust, run the specification's twelve examples.
- Oracle O10: values of ACP, each altered one node at a time, read by the TypeScript decoders and by
  the Rust types; every value the decoders accept is read by Rust.
- A protocol that names a method `rpc.…`, or an error code JSON-RPC keeps to itself, is told so
  (`rpc.reserved`, a warning).

### Changed

- The TypeScript peer takes a request whose `id` is `null` and answers it with `null`, as JSON-RPC
  2.0 allows: a handler's `ctx.id` is `string | number | null`. Code that stores it as an `RpcId`
  has to allow `null`. `params: null` reaches a handler as no params.
- Rust target: an object that names no property is a `BTreeMap<String, …>`, no longer a struct
  whose one field is that map. Code that reads `.extra` of such a type has to drop it.
- Rust target: a union whose members the value's JSON kind, or the string at one property they all
  require, tells apart is read by that: the object is read up to the property and handed to the one
  member it names, so an error says what is wrong with that member, and reading ACP's
  `session/update` takes a third to a half less time. A union told apart no such way is read as before,
  each member tried in turn. A member no type states but the schema writes as
  `not: {anyOf: [{properties: {kind: {const}}, …}]}`, "any other `kind`", takes the strings the
  other members do not name.
- Rust target: a variant is named by the type it holds, the string that tells it apart or its
  short title, no longer `Object`, `Object2`…; objects common to every member of a union
  (`S & (A | B)`) are structs with both sides' fields, no longer `serde_json::Value`. Code that
  names the old variants has to rename them.

### Fixed

- The TypeScript peer, held to the letter of JSON-RPC 2.0: a message with neither `method`,
  `result` nor `error` is answered "Invalid Request" (it was only reported to `onIssue`); so is one
  whose `params` are a string, a number or a boolean; an answer with both a `result` and an
  `error`, or of another version, rejects its request with a `decode` failure (the first was taken
  for an error, the second left the request waiting).
- Rust target: `Integer`, printed with the types, passes clippy's `lossy_float_literal`,
  `cast_possible_truncation`, `cast_precision_loss`, `float_arithmetic`, `allow_attributes` and
  `allow_attributes_without_reason`.

## 0.5.0 — 2026-12-15

### Added

- A JSON Schema whose root holds only definitions (`$defs`, or draft-07's `definitions`, with
  nothing beside them but `$schema`, `$id`, `$vocabulary`, `$comment`, `title` and
  `description`) names a type per definition, by its key, as an OpenAPI description names its
  components. MCP's `schema.json` is one. Such a file used to give a single `Root` that accepts
  any value. A definition is read in the scope of the root's `$id`.
- Oracle O9: every revision of MCP, from 2024-11-05 to the draft, generated from its
  `schema.json` and held to MCP's own `schema.ts` both ways by tsc, and its Rust built and run on
  every example MCP ships (`conformance/results/mcp.md`).

### Changed

- Rust target: a named union is an enum of that name (`pub enum ContentBlock`), no longer an
  alias of an enum named `ContentBlockType`. The structs inside it are `<Name>Object`, no longer
  `<Name>TypeObject`. Code that names the old items has to rename them.
- A type flowapi makes itself (an `allOf` merged, a union of a pattern's and the other
  properties' values) that has to be declared is named after where it is first used, as
  `ViewSortByItem`, no longer `Merged`, `Merged2`… GitHub's description now has no such name,
  and fewer names that collide.
- An object's `additionalProperties` type used in one place is written in that place. It was
  counted as two uses (the other properties' type, and all of them) and declared apart.
- Rust doc comments indent a list item's following lines under the item and write a bare
  `http(s)://` address as `<…>`, so clippy and rustdoc have nothing to say about them.
- The command no longer parses a description twice to find the files its `$ref`s name when its
  text shows there are none, so a large bundled description generates faster.

### Fixed

- `flowapi … | head` panicked when the reader closed the pipe ("failed printing to stdout:
  Broken pipe", exit 101). The output now just ends, with exit 0, for every command.
- The npm command answers `--target rust` by naming the Rust command that has it, instead of
  "unknown flag".

- The generated peer made a `MessageChannel` for each peer where the platform has no
  `setImmediate` (browsers, webviews, workers). A port with a listener lives as long as the page,
  so every peer ever made stayed in memory after `close`. The channel is now one for the module,
  made at the first turn and shared by every peer.

## 0.4.0 — 2026-12-01

- `flowapi rpc <protocol.json> [--extend <extension.json>]… -o <dir> [--as <side>]`: a JSON-RPC
  protocol in the ACP convention (`x-methods` by side, `x-meta`, `x-errors`, `x-deserialize-*`; an
  ACP v1 document's methods read from its message unions), each extension read over it in order,
  written as a TypeScript module for a client or a server of it. `types.ts` holds the types.
  `protocol.ts` holds each side's requests (method to `{ params, result }`, `params?` where the
  protocol lets them be left out) and notifications, the `_meta` keys with the types that carry
  them, the error codes with the type of their `data`, `@experimental` and `@deprecated` where the
  protocol marks a method, and `createPeer` / `createPartialPeer`, typed by those tables: a call's
  result is inferred, and a peer without a handler for a request its side handles does not
  compile. `decoders.ts`, the peer in `runtime/` and `index.ts` complete it. An extension may add
  methods, `_meta` keys and error codes, never redefine one or add a side.
- The peer has no I/O: frames in through `receive` (JSON text, a message or a batch) or
  `receiveValue` (a message already parsed), out through `drain` or `subscribe`. It hands code
  what arrives in the wire's order, across frames and batches; after a response settles a
  request, the next message waits a turn of the event loop (`turn`, else the platform's
  `setImmediate`, `MessageChannel` or `setTimeout`), so the code awaiting the request runs before
  the next handler. Handlers that await are not serialized. A request takes an `AbortSignal`, a
  `timeoutMs` and `onProgress`; a handler gets a `signal` of its own. Cancellation is the
  protocol's, read from the document (ACP's `$/cancel_request`, `requestId` and -32800); a host
  gives a code only where the protocol names none. `end(reason?)` is for a transport that ended:
  what was received is still delivered in order, then the requests in flight are rejected as
  closed and the handlers aborted. `close(reason?)` stops the peer at once. Either way the peer
  sends nothing more.
- `decoders.ts`: `decode<Name>` for every type, with no dependency, accepting exactly what its
  JSON Schema 2020-12 accepts, every asserting keyword (`unevaluatedProperties`,
  `unevaluatedItems` and `$dynamicRef` among them), and refusing the rest with a JSON Pointer and a
  reason; `format` is an annotation. The protocol's `x-deserialize-default-on-error`,
  `-skip-invalid-items` and `-default-on-null` apply on top, on a copy, never on the value
  received. A `pattern` that is not an ECMAScript regular expression under the `u` flag is an
  error when the module is written, and so is one Node.js 20 would not compile (an ECMAScript
  2025 modifier group, a script Unicode 16 or 17 added), so a module loads on every engine from
  Node.js 20 on. `createPeer` applies the decoders to every request's params,
  notification and result unless given others or `decoders: false`: params that do not decode are
  answered with -32602 and the path, a result that does not decode rejects its request. The
  module holds each shape's check once, prints no check a value from `JSON.parse` cannot fail,
  and keeps only the functions and helpers its exported decoders reach, so it compiles under
  `noUnusedLocals`.
- `--as <side>` (npm: `{ as }`) writes the module for one side: decoders only for what it
  receives (the params of what it handles, the results of what it sends, every error code's
  `data`, the `_meta` values on those) and that side's peer alone. `protocol.ts` also gives
  `ReceivedCarriers`, the carriers of `_meta` keys that side receives.
- An open union, one whose catch-all branch excludes the other branches' tags with `not` (ACP's
  `SessionUpdate` among them), gets `Known<Name>`, the union of its named variants, which narrows
  by tag, and the guard `isKnown<Name>(value)`. The open union stays the type of what arrives.
- Two oracles hold the decoders to the specification both ways. O3d decodes the JSON Schema Test
  Suite's cases: 1314 of 1314 as the suite marks them, in 407 of its 409 groups
  (`conformance/results/suite-decode.md`). O5d decodes O5's random schemas' values: flowschema and
  the decoders agree on 7200 of 7200 (`conformance/results/props-decode.md`).
- npm: the command `flowapi rpc`, and `rpc(documents, layers, { as })` (or `loadRpc(source)`)
  with `readProtocol(path, extensions)` from `@localix-ai/flowapi/node`, write the Rust command's
  files byte for byte. They run in a third module, `flowapi-rpc.wasm`, which nothing else loads.

## 0.3.0 — 2026-11-26

- `flowapi generate` prints the description's warnings as `flowapi <description>` does, not only
  its errors. A Swagger 2.0 form field's `collectionFormat` is read once, by the core, and the
  SDK's table takes the form's encoding from it: a format 2.0 does not have is reported once, as
  `` `collectionFormat` commas is not one a parameter in `formData` takes ``, where it named a
  `query` parameter; the table is written as before.
- Swagger 2.0's `collectionFormat` is written in every location 2.0 allows it: `ssv`, `tsv` and
  `pipes` in a path and a header too (the delimiter percent-encoded in a URI, as written in a
  header), and `tsv` in a query (`a%09b`), which was written as `csv` with a warning. An Items
  Object's own `collectionFormat` joins the arrays inside an array, level by level
  (`spec::Serialization::nested`, `spec::Style::TabDelimited`), in both SDKs, and in a `formData`
  body of the TypeScript SDK (a form, or a `multipart/form-data` part): the table's Encoding
  Object has `nested`, the styles of the inner arrays. `multi` outside a query, or a format 2.0
  does not have, is still `csv` with a warning.
- The SDK's client retries and redirects as RFC 9110 says. A request whose method is
  not idempotent (POST, PATCH, QUERY; 9.2.2) is not retried on its own unless the server answers
  `x-should-retry: true` or it carries an idempotency key; `defaults.idempotency_key` in
  `flowapi-sdk.yml` names the header (`Idempotency-Key`), and each such call then sends a random
  key in it, the same on all its attempts. The default `retries` is now 1 (it was 2), as a failed
  retry is not retried again; more is the config's or the caller's choice. A 403 is never retried
  (15.5.4). A status that is no status code is read as a 5xx, one no class is known for by its
  class (15). Every 3xx with a `Location` is followed but 304, 305 and 306 (15.4): 303 as a GET,
  301 and 302 turn a POST into a GET, the rest keep the method and the content; a redirect loop is
  refused at once, 20 redirects at most, and a `Location` without a fragment keeps the
  request's (10.2.2). A GET or HEAD with content, and an OPTIONS with content but no
  `Content-Type`, are refused before they are sent.
- Servers, as the client uses them: `serverVariables` gives values to the servers' variables over
  their defaults, each checked against its `enum` (typed in the client's options by the
  description's servers and the operations' own); `descriptionURL` says where the description is
  served, and a relative server URL is resolved against it (OpenAPI 3.1 and 3.2, "Relative
  References in API URLs"); a Server Object of another document is printed relative to the
  first; a base URL, a `descriptionURL` or a redirect's `Location` with a user name or password
  in it is refused (RFC 9110 4.2.4). Swagger 2.0's `schemes`, the description's and an
  operation's, warn of a value that is not `http`, `https`, `ws` or `wss` under the requirement's
  id and do not use it; an operation whose own list has none left is served by the description's. The table's cases now hold OpenAPI 3.0 and 3.2's servers
  too, and two client cases (`hosts`, 3.2; `edge`, 3.1) hold the runtime to them: 56 ledger ids
  that had no test have one, every in-scope RFC 9110 id among them.
- The SDK writes bodies by the description's Encoding Objects. The SDK layer reads them into the
  operations table (`encoding` by name for a form and `multipart/form-data`, 3.2's
  `prefixEncoding` and `itemEncoding` by position, nested ones to four levels, each field only
  where its version and media type apply it, request bodies only), takes a part's missing type
  from its schema (`contentEncoding`, 3.0's `format: binary` and `byte`, through `$ref` and
  `allOf`), and reads Swagger 2.0's `formData` `collectionFormat` as a style; the client passes
  them to `<op>Request` when a call gives none. A form member with `style`, `explode` or
  `allowReserved` is written by that style; 3.1 and 3.2's `multipart/form-data` members too. Any
  other multipart type takes an array, a part per item; a part of a `multipart` type is written as
  a body of its own; outside `multipart/form-data` a part with `contentEncoding` says
  `Content-Transfer-Encoding` (3.2). A list of types is kept for the caller to pick from.
- The Rust SDK writes a form body's members by the description's Encoding Objects, printed into
  each operation's `<name>_request` (`sdk::form_body(v, &[...])`, `sdk::Part`): a member with
  `style`, `explode` or `allowReserved` as a query parameter of that style (`a,b`, `a%20b`,
  `filter%5Bcolor%5D=red`, `/a/b:c@d` with `allowReserved`), one whose `contentType` alone is
  JSON as its JSON (`id=%22x%22`), and Swagger 2.0's array `formData` fields by their
  `collectionFormat`, the arrays inside by their Items Objects'. Before, every member was written
  by the form's defaults, and a 2.0 `formData` form not at all in O8. The core reads them into
  `spec::Media::encoding` (request bodies only), from which the Rust target prints them.
- A form body written from its content is percent-encoded by WHATWG's rules, as OpenAPI 3.2 asks
  and browsers send (`a b!` was `a%20b!`, is `a+b%21`), in the TypeScript and the Rust SDKs, and a
  3.2 `querystring` parameter with form content too. A member written by `style` keeps RFC 3986's.
- `flowapi-sdk`'s `Encoding` holds `Parts` (`by_name`, `prefix`, `item`) of `Part`s with
  `style`, `explode`, `allowReserved` and nested parts, in place of its list of names and types.
- SDK authentication. The client sends each kind of security scheme: an API key in a header, a
  query parameter or a cookie; HTTP bearer (RFC 6750 2.1's syntax) and basic (RFC 7617: UTF-8, no
  `:` in the user-id, no control character); another HTTP scheme as `<scheme> <credential>`,
  while one that answers a challenge (`digest`, ...) is refused with a diagnostic; OAuth 2.0 and
  OpenID Connect tokens given as a string or a function; and OAuth 2.0's client credentials grant
  run by the client (RFC 6749 4.4: a POST of the form, the client by HTTP basic, the token URL
  relative to the server, `TokenError` for 5.2's errors, a cache with a margin, one request in
  flight, a 401 that asks for another token once: the call made again with its idempotency key
  and the retries it has left, a POST too, as a 401 says nothing was applied; the token request
  itself is never retried nor followed to another origin). `mutualTLS` is the option `true` beside a
  `fetch` that presents the certificate. `security` is read as written: alternatives in order,
  the schemes of one together, `{}` and `[]`, an operation's own over the description's, and a
  name in a referenced document read from the entry document (Appendix F). Credentials go only
  over TLS or to a loopback host unless `allowInsecureCredentials: true`
  (`InsecureCredentialError`, held to the call's base URL before a credential is read or a token
  requested, so a refused call costs no token request); a call that cannot be met throws `CredentialError` before
  sending, naming the options and variables.
- `flowapi-sdk.yml`: `auth.<name>` declares a scheme the description lacks (`type`, `scheme`,
  `in`, `name`, `token_url`, `description`) and takes `username_env_var`/`password_env_var`,
  `client_id_env_var`/`client_secret_env_var` and `scopes`; a top-level `security` and a
  method's `security` override the description's. `config check` errs with `config.auth.declared`,
  `config.auth.unknown`, `config.auth.field`, `config.auth.type`, `config.auth.in`,
  `config.auth.option` and `config.security.unknown`, and warns with `config.auth.none`,
  `config.auth.unlisted`, `config.auth.env`, `config.auth.refused`, `config.auth.mutual_tls` and
  `config.auth.deprecated`. `config draft` names a variable for every scheme and, for a
  description without security, writes a commented example and leaves `security` unset, so that
  `config check` warns `config.auth.none` until the person declares the API's credential, or
  writes `security: []` for an API that takes none. The summary shows
  the description's and each operation's own security and an OAuth 2.0 token URL.
- The generated repository: the mock answers 401 with JSON naming what is missing and serves a
  token endpoint held to RFC 6749; `tests/auth.test.mjs` sends made-up credentials of each kind
  and calls an operation that needs none without any; the README has a row for every scheme.
- The requirements ledger (`conformance/ledger`, O1) reads Swagger 2.0 and five RFCs (6749, 6750,
  7578, 7617 and 9110, pinned in `conformance/specs/`) beside OpenAPI 3.x and JSON Schema, and its
  scope is decided for the SDK: servers, security, the Encoding Object and what the client sends
  (`conformance/triage-3.md`). `report` also writes `conformance/MISSING.md`, every requirement
  in scope that no test names yet.
- The agent plugin `flowapi` (`plugins/flowapi`), installed from this repository as a
  marketplace (`claude plugin marketplace add localixai/flowapi`, then
  `claude plugin install flowapi@flowapi`). It is a Claude Code plugin and an Agent Plugins 1.1.0
  core package in one folder. The `flowapi` skill covers how to use flowapi, with its docs
  copied as references. The `sdk` skill, `/flowapi:sdk`, writes an SDK repository from a
  description with `flowapi-sdk.yml`, `generate` and a judge (determinism, typecheck, lint,
  build, the built types, the package, the tests). `/flowapi:refine`, `update` and `release`
  take it further, and a guard hook refuses hand edits of the files `.flowapi/lock.json` lists.
  Its version is flowapi's.
- `flowapi-sdk.yml` has `readme.title` (the README's heading), `package.description`
  (`package.json`'s description, and the README's first paragraph unless `readme.intro` is given)
  and `package.keywords`. Unless given, the heading is the description's `info.title` without a
  last `API`, then `TypeScript SDK`, and the description is `TypeScript SDK for the <title> API.`
  with the first short sentence of `info.summary` or `info.description`, as plain text.
- `config draft` names a method without the words its resource already says
  (`actions.get_cache_retention_limit_for_enterprise`, `repos.list_for_org`), keeps a run of them
  that a word qualifies, maps a `POST` to an item that has no `PUT` or `PATCH` to `update`, and
  where two names meet gives both their next longer name; a resource that meets a schema's name
  takes its English plural (`activity` is `activities`, `address` `addresses`; it was `activitys`).
- The generated texts, rewritten: the README has a resources table linked to `api.md`, what a
  method takes and gives, `withResponse()`, a table of error classes, the retry rule as the
  runtime keeps it (with `retries: 0`, that nothing is retried by default, the rule said for a
  caller who sets `maxRetries`), pagination with the input its method needs, logging, `client.request`, and no
  example with a placeholder for its arguments; `api.md` writes every signature in types the
  package exports (`Data`, `Input`, `ItemOf`, now exported, and `Stream<ServerSentEvent>`); each
  method's doc comment is its operation's summary and description as plain text, with
  `@see` for `externalDocs` and `@deprecated`; `AGENTS.md` says where things are and which key of
  the config changes what; `CHANGELOG.md` is seeded with a line on how it is written. The
  runtime's errors say what to do: a timeout names `timeout`, an unknown environment names the
  config's, too many pages name `maxPages`, a cross-origin redirect names
  `allowCrossOriginRedirects`.
- `crates/flowapi-sdk/tests/texts.mjs` compiles every README example and every `api.md`
  signature of the kept repositories against their clients, and fails on a placeholder (`TODO`,
  `"string"`, `/* … */`) or an empty section.

## 0.2.0 — 2026-11-26

- `flowapi generate <flowapi-sdk.yml> --out <dir> [--check]` writes a TypeScript SDK's whole
  repository: the client's `src/`, `package.json` (ES modules and CommonJS, each with its types,
  `sideEffects: false`, `engines.node >=20`, `typescript` 7.0.2 the one development dependency),
  the TypeScript configs (`tsconfig.json`, `.build`, `.cjs`, `.dist`), POSIX `scripts/` (`build`,
  `lint`, `test`, `check`, `mock`), a mock server printed from the description (`mock/`, strict on
  path, method, required parameters and the body's media type, a concrete path matched before a
  templated one and, of two templated paths, the one literal at the first segment where they
  differ; it answers with an example of each operation's schema: `example`, else `default`,
  `const`, the first `enum` value, else one made from its type and `format`),
  `tests/api-resources/*.test.mjs` calling every method against it under `node --test`,
  `README.md` (its example's parameters from their own `example` or `examples`, 2.0's
  `x-example`, the schema's value, else their name for a string, `true` for a boolean; CommonJS
  takes the client by its name, `const { Client } = require(pkg)`), `api.md`, `AGENTS.md`,
  `LICENSE` (MIT or Apache-2.0; another `package.license` is `error[repo.license]`),
  `.github/workflows/ci.yml`, release-please's config,
  `.gitignore`, `examples/.keep`, and on the first generation `CHANGELOG.md` and the release
  manifest. `.flowapi/lock.json` records the flowapi version, the description's and the config's
  SHA-256, the methods mapped and every file's SHA-256. A generated file changed since it was
  written is a conflict (nothing is written, exit 1), except under `src/lib/` and `examples/`,
  where it is kept; a file the lock does not list is never touched; one no longer generated is
  deleted unless changed. A path out of `--out` or through a symbolic link is refused. `--check`
  writes nothing and exits 1 when anything would change. In the SDK layer: `repo_files`, `Lock`,
  `sha256_hex` (our own SHA-256, checked on FIPS 180-4's vectors).
- `flowapi-sdk.yml` has `package.version` (`0.1.0` unless given; release-please raises it);
  `config draft` writes `0.1.0`.
- `npx -y @localix-ai/flowapi generate` writes what `flowapi generate` writes, byte for byte, with
  the same lock, messages and exit codes. What a generation changes on disk is decided in the SDK
  layer for both (`plan`: the output and the previous lock held to what the host found at each
  path, a file's SHA-256 rather than its bytes), and printed there (`Plan::report`, `summary`);
  the command and the package only read the disk and make the changes. The second WebAssembly
  module answers `repo` and `plan` through `flowapi_sdk`, its one SDK export.

- The TypeScript SDK writes `multipart/form-data` request bodies: `<op>Request` takes the value
  as its schema says (a string member also as a file: a `Uint8Array`, `flowapiFile(bytes or text,
  name, type)`, or `await flowapiBlob(blobOrFile)`, the one step that waits) and returns the parts
  as bytes, with `content-type: multipart/form-data; boundary=...`; the value was a string you had
  encoded. The parts follow the Encoding Object's defaults: a file a file part (`filename` its
  name's last path segment, `blob` when it has none; `application/octet-stream` when it has no
  type), a string, number or boolean text, an object JSON, an array's items one part each under
  its name in order; `undefined` is left out. The body's `encoding` (`contentType`, `headers`) sets
  a part's type and headers; the description's `encoding` is not read yet, so it is given there.
  The boundary is the content type's, else 128 random bits from `globalThis.crypto`, drawn again
  while a part holds them. 3.2's array of objects is its parts in order. New `FlowapiRequestError`
  reasons refuse what would change the parts: a CR, LF or NUL in a part's name, file name, type or
  header (`control-character`), `null`, a `"` or `\` in a name (`quote`), a file name empty, `.` or
  `..` (`file-name`), a header name not a token or `Content-Disposition` (`header-name`), a list or
  a range as a part's type (`media-range`), a Blob not read (`unread-blob`), an item of the array
  that is not an object (`unnamed-part`), a boundary RFC 2046 does not allow or a part holds
  (`boundary`).
- A request body neither JSON, text nor a form (`application/octet-stream`, `image/png`, a range)
  may be given to the TypeScript SDK as a `Uint8Array`, sent as it is; `$Request.body` is
  `string | Uint8Array`. Another multipart type is still yours to write, now as a string or bytes.
- With the TypeScript SDK a schema named `Promise`, `ArrayBuffer`, `FlowapiRequestError`,
  `FlowapiFile` or `FlowapiEncoding` is declared under another name, with a warning: the SDK names
  them.
- Commands for an agent that writes an SDK's config, `flowapi-sdk.yml` (version 1), before the
  description's path: `flowapi summary <description> [--tag T] [--path P] [--max-bytes N]`, the
  description in compact JSON (servers, security schemes, counts, tags, each operation with its
  parameters, the media types of its body and responses, and the pagination it looks like it has,
  with a reason and how sure; over the budget, 60 KB by default, the tags alone);
  `flowapi config draft <description> [-o file]`, a first config in YAML (the package named from
  `info.title`, each word of the title one word of the name whatever its capitals: `GitHub v3 REST
  API` is `github-v3-rest-api`, its client `GitHubV3RestApi`; resources by tag, else
  by the path's first segment, the verbs `list`, `create`, `retrieve`, `update`, `delete`, the
  suggested pagination, environments from the servers, `auth` from the security schemes,
  `skip: []`), which passes `config check` and does not depend on the order the description is
  written in; `flowapi config schema`, the format as JSON Schema 2020-12, printed from the
  definitions the checker reads by; and `flowapi config check <config> [--spec D] [--json]`,
  every issue at once with a code, the JSON Pointer, the YAML line and column and a hint: members
  the format does not name, types, coverage (every operation in a resource or in `skip` with a
  reason), references that name no operation (the closest named), an operation in two places,
  names equal as words among siblings, names a generated class has itself or a schema has,
  pagination fields missing from the parameters or the response schema or of the wrong type,
  `auth`, environments and the README's methods. It exits 1 on an error. The old form,
  `flowapi <description>`, is unchanged; a description named `summary` is read as `./summary`.
- The npm package runs the same four commands, `npx -y @localix-ai/flowapi summary|config …`,
  with the Rust command's arguments, output and exit codes, byte for byte, and gives them as
  functions: `summary`, `configDraft`, `configSchema` and `configCheck` (issues as data, as text
  and as `--json` prints them), and `loadSdk()` with them synchronous and `configSpec`. They are a
  second module, `flowapi-sdk.wasm`, loaded only when one of them is first used; the generator's
  module is as it was.
- The TypeScript SDK reads binary responses as bytes, as the Rust SDK does: `<op>Response(status,
  headers, body)` takes `body: string | Uint8Array` (it took a `string`) and reads it by the type
  sent: JSON parsed, `text/*` a `string`, any other a `Uint8Array` (an `application/xml` or
  `application/octet-stream` body was text before, and bytes that were not UTF-8 were lost on the
  way). The response union says `Uint8Array` for such a type, and a media range each of those its
  range allows. Bytes given for JSON or text are read as UTF-8; bytes that are not UTF-8 there
  read as `response: null` with the body as given, as the Rust SDK refuses them. A string given
  for a binary type is encoded as UTF-8. `flowapiReadsBytes(contentType)` (exported) says which
  bodies are read as bytes. A schema named `Uint8Array` is declared under another name with the
  SDK, with a warning.
- The npm package reads YAML descriptions as the command does, by the same code: the YAML reader
  moved out of the command into a crate of its own, `flowapi-yaml`, which the command and the
  WebAssembly module share (the core stays JSON-only with no dependency). Its output and its
  diagnostics are the command's byte for byte; the module is about 43 KB larger gzipped.
- A YAML text that JSON cannot hold is printed as a diagnostic, `error[yaml.syntax]: <what>` then
  `  at <file>:<line>:<column>`, as a JSON syntax error is; it was `flowapi: <file>:<line>:<column>:
  <what>`.

## 0.1.0 — 2026-11-24

- Both SDKs refuse a request that would mean something other than it says, rather than write
  it: a CR, LF or NUL in a header's value or a `style: cookie` cookie (header injection; a form
  cookie is percent-encoded as before), a path parameter that leaves its whole segment empty or
  makes it `.` or `..` (`%2E` read as a dot too, each piece between the `/` that
  `allowReserved` keeps held to the same), and NaN or an infinity in a parameter or a JSON or
  form body (written as `NaN` and as `null` before). TypeScript: `<op>Request` throws a
  `FlowapiRequestError` (exported; `location`, `parameter`, `reason`). Rust: `<op>_request` returns
  `Result<sdk::Request, sdk::RequestError>` (`location`, `parameter`, `reason: sdk::Reason`,
  `Reason::code()` the same strings). A JSON response body's leading byte order mark is skipped.
- A header's or a cookie's name that is not an RFC 9110 token is left out of the operation with
  a warning (`parameter.token`); a response key that is not a status (`6XX`, `600`, a word) is
  left out with a warning, and a range written `4xx` is read with one (`responses.status`).
- The Rust `Integer` holds every JSON integer serde_json reads: exact from `i64::MIN` to
  `u64::MAX` (it refused everything past `i64::MAX`), past that the whole `f64` serde_json gives
  (digits past 2^53 are already lost there without its `arbitrary_precision`). It no longer
  dereferences to `i64`: `as_i64()`, `as_u64()`, `as_i128()`, `as_f64()`, `from_f64()`, `From`
  the integer types, `Display`, `Ord` and `Hash` as before. O3 for Rust runs our own cases beside
  the suite (`conformance/suite-rust/own/`: 2^63, 2^64 - 1, 2^64, 1e20, -1e19, 1e300 read and
  written back; 1.5 refused).
- More of a schema is stated by the type (O3 precision 63.3% to 69.0%, soundness still 100%):
  `propertyNames` (`false`, an `enum` or `const` of names as a closed object, `maxLength: 0` as
  the empty key, a literal `pattern` as a template signature) and `maxProperties: 0`; `contains`
  with `minContains` and `maxContains` as the array's length, `contains: false` and
  `maxContains: 0` of a kind test as the items' kinds; `if` that tests kinds or `required` as
  (if and then) or (not if and else); `oneOf` exact where its branches cannot overlap (kinds,
  literals) and kinds two branches both accept ruled out; `not` of any kind test (`enum: [null]`);
  `enum` and `const` values filtered by `minimum`, `maximum`, the exclusive bounds, `multipleOf`,
  `minLength`, `maxLength` and a literal `pattern`, each decided only where it is certain (no
  float tolerance). A keyword the type now states is no longer listed as unchecked; `not` of
  `integer`, which states nothing, now is.
- `patternProperties`: each literal pattern gets its template signature even beside patterns
  that have none, an unanchored `.*` at either end is read as nothing, and patterns of one
  template share a signature. The core reads a literal pattern (`graph::Affix`); the TypeScript
  target prints it.
- A keyword a later JSON Schema draft brought (`const`, `contains`, `propertyNames` in draft 6;
  `if`, `then`, `else` in 7; `minContains`, `maxContains`, `dependent*`, `unevaluated*` in
  2019-09; `prefixItems` in 2020-12) means nothing under an earlier draft's `$schema`.
- O5's random schemas also draw `propertyNames`, `contains` with its counts, `if`/`then`/`else`,
  the numeric and string bounds beside an `enum`, and `maxProperties`.

- An SDK with no HTTP library (`flowapi --sdk`, `TypeScript::with_sdk`): per operation a
  function that writes its request (path, query, headers, body by `style`, `explode`,
  `allowReserved` and media type) and one that reads its response (by status, range, `default`
  and `Content-Type`), sending nothing. Held by the spec's Style Examples table and the pitfalls
  of other generators run under Node (`conformance/sdk`, O8). The core's parameters gain their
  serialization (`spec::Serialization`; Swagger 2.0's `collectionFormat` mapped, `tsv` warned
  about) and the program its operations (`Program::endpoints`).
- The SDK for Rust too (`flowapi --target rust --sdk`, `Rust::with_sdk`): per operation an
  input struct, `<op>_request(&input) -> sdk::Request` (method, path, query, headers, the body's
  content type and bytes) and `<op>_response(status, headers, body)` into an enum of the
  responses (exact status, then `NXX`, then `default`; JSON by serde_json, `text/*` as a
  `String`, other bodies as bytes), or an `sdk::Error` that keeps the answer. A runtime module
  printed once (`pub mod sdk`) needs serde and serde_json only: a serde `Serializer` writes each
  value by RFC 6570 straight into the request, percent-encoding written by byte, numbers as
  JavaScript writes them. Held by oracle O8 for Rust (`conformance/sdk-rust`: the Style Examples,
  `conformance/sdk/cases.json`, and Rust's own cases, compiled into one crate and run).
- A schema named `Record` or `Object`, global types the output refers to, is declared under
  another name, with a warning.
- The Rust target (`crates/flowapi-rust`, `flowapi --target rust`): serde types, untagged enums
  ordered narrow to wide, `Option<Option<T>>` for optional and nullable, an `Integer` that reads
  `1.0`, closed objects with `deny_unknown_fields`, cycles boxed. Sound on the official suite
  (`conformance/results/suite-rust.md`).
- Two more oracles: random schemas checked against flowschema's verdicts
  (`conformance/props`, O5), the OAI's own example descriptions (`conformance/oai`, O2), and
  random inputs that must never panic (`crates/flowapi-ts/tests/fuzz.rs`, O7).
- Intersections are merged further: parts simplified before what holds them, to a fixpoint;
  shapes behind unnamed aliases merged; `(A | B) & C` split into `(A & C) | (B & C)`; an
  inherited member's type (`Object["constructor"]`) carried into the index signatures it falls
  under.
- A meta-schema that does not require the core vocabulary is an error; a parameter's or a
  header's `content` with more than one media type is warned about.
- First version: OpenAPI 3.0, 3.1 and 3.2 and JSON Schema (2020-12, and drafts 4 to 2019-09 by
  their `$schema`) read into a type graph and printed as TypeScript: components, operations
  (parameters by location, request bodies and responses by media type) and `Paths`.
- Every type is sound on the official JSON Schema Test Suite (`conformance/results/suite.md`).
- `$ref` by JSON Pointer, `$id`, `$anchor` and relative files; cycles; `allOf` merged and a
  shape distributed over `anyOf`/`oneOf`; `enum` and `const` as exact types, objects and arrays
  among them; small `minItems`/`maxItems` as tuples; `not: {type}`; `unevaluatedProperties` and
  `unevaluatedItems` `false` as closed shapes; `dependentRequired` and `dependentSchemas` as
  unions.
- Fixed against the specification: `then` and `else` mean nothing without `if`; a meta-schema's
  `$vocabulary` is read (validation off makes its keywords annotations; an unknown required
  vocabulary is an error); OpenAPI 3.2's `$self` names the document; in OpenAPI 3.0 a read-only
  or write-only property is not required in the one type, and only 3.0's own keywords are read;
  a repeated `$id` is a warning.
- Operations: a response is `{ headers?, content }`, its headers typed by name (`Content-Type`
  left out); `deprecated` operations, parameters and headers say so; a reference to a parameter,
  body, response, header or media type that names nothing is an error; fields beside a Path
  Item's `$ref` are kept; 3.2's `additionalOperations`, `query` and media types by reference are
  read; header parameters `Accept`, `Content-Type` and `Authorization` are ignored, and in 3.0 a
  body on GET, HEAD or DELETE. A meta-schema is found by its `$id` too.
- An object that holds no property prints as `Record<string, never>`.
- Objects are printed one member a line, each with its schema's description above it.
- Swagger 2.0 (OpenAPI 2.0) is read into the same model as 3.x: `definitions` as the named
  types; `body` parameters as the request body under each media type of `consumes` (the
  operation's, else the description's, else `application/json`), `formData` parameters as a form
  under `application/x-www-form-urlencoded` or `multipart/form-data`; a response's `schema`
  under each type of `produces`; non-body parameters and headers read as their own schemas
  (`type`, `format`, `items`, `enum`); `#/parameters/…` and `#/responses/…` followed. Its Schema
  Object takes only 2.0's keywords, `$ref` overrides its siblings, `type: file` is any value,
  and the `x-nullable` extension adds `null`. A document with both a body and a form is warned
  about (`swagger.body`); `host`, `basePath` and `schemes` are not read.
- The `flowapi` command reads YAML descriptions (and YAML files a `$ref` names) as YAML 1.2's
  core schema into JSON, aliases expanded within a bound; a diagnostic names the YAML line.
- The npm package `@localix-ai/flowapi` (`npm/`): the same generator compiled to WebAssembly
  for Node, Bun, Deno and browsers, with no runtime dependency: `generate`, `load`, the files a
  description reaches read by `@localix-ai/flowapi/node`, and a `flowapi` command whose output
  is the Rust command's byte for byte. It reads JSON only; YAML is the Rust command's.
