# JSON-RPC protocols

`flowapi rpc` writes a JSON-RPC protocol in the ACP convention as a TypeScript module for a client or a server: the types, each side's methods, a peer with no I/O and decoders that accept exactly what each schema accepts.

## What it reads

The protocol is a JSON Schema 2020-12 document. Its `$defs` are the types, and a few `x-` keys say the rest:

- `x-methods`: for each side, the requests it handles (params and result) and the notifications it takes;
- `x-meta`: the `_meta` keys and the types that carry them;
- `x-errors`: the error codes and the type of each one's `data`;
- `x-deserialize-*`: how leniently a property is read.

ACP v1 has no `x-methods`; its methods are read from its message unions. An extension is a document of the same form read over the protocol with `--extend`. It can add methods, `_meta` keys and error codes, but it cannot redefine one or add a side. An `x-` key flowapi does not know is a warning.

The command is in flowapi 0.4.0 and later, in the Rust command and in the npm package alike.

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

### Order

What arrives reaches your code in the order it came over the wire. When a response settles a request, the next message waits for a turn of the event loop (`turn`; the platform's `setImmediate`, `MessageChannel` or `setTimeout` when not given), so the code awaiting that request runs first, however many `await`s deep. A `session/update` cannot reach its handler before the `session/new` answer that came ahead of it. Code that waits on I/O or a timer in between is not waited for, and handlers that await run side by side.

### Cancellation and stopping

A request takes a `signal`, a `timeoutMs` and an `onProgress`. Cancellation is the protocol's own, read from the document. In ACP, aborting the signal sends `$/cancel_request`, a `$/cancel_request` from the other side aborts the handler's `signal`, and a handler that gives up is answered with -32800. A protocol that names no cancellation code takes one from the host (`cancelled`); where the protocol names one, `createPeer` refuses another at compile time. A protocol without progress notifications (ACP has none) takes the host's convention (`progress`).

Call `end()` when the transport closes: what already arrived is still delivered in order, then the requests in flight are rejected and the handlers still working aborted. `close()` stops the peer at once. Either way, it sends nothing more.

## The decoders

`createPeer` decodes everything that arrives before a handler or a caller sees it: a request's params, a notification's params, and the result of each request the peer sent. Params that do not fit are answered with -32602 and the JSON Pointer where they failed. A result that does not fit rejects its request with a `PeerError`, and a notification that does not fit goes to `onIssue`. Pass `decoders: false` to hand code the values as they arrived, or other decoders in their place.

A decoder accepts exactly what its JSON Schema 2020-12 accepts, every asserting keyword included (`unevaluatedProperties`, `unevaluatedItems` and `$dynamicRef` among them). It refuses everything else with a JSON Pointer and a reason. `format` is an annotation, as 2020-12 reads it. A `pattern` is checked when the module is written. One that is not an ECMAScript regular expression under the `u` flag is an error, and so is one that Node.js 20, the oldest engine the decoders target, would not compile: a modifier group such as `(?i:…)`, which ECMAScript 2025 added, or a script that Unicode 16 or 17 added. That way a module never throws where it loads.

The protocol's tolerance rules apply on top. `x-deserialize-default-on-error` turns a property that does not fit into its `default`, leaves it out when it is optional, or gives it its type's empty value. `x-deserialize-skip-invalid-items` drops the array items that do not fit, and `x-deserialize-default-on-null` reads `null` as the `default` or the empty value. A rule that fires works on a copy, and the value received stays as it was. The decoders import nothing.

### How they are checked

Each group of the official JSON Schema Test Suite that applies to 2020-12 is compiled into a decoder, and each of its cases is decoded under Node. A valid case refused or an invalid case accepted counts as a failure, and there is no list of exceptions. 1314 of 1314 cases come out as the suite marks them, in 407 of the 409 groups; the other two name a meta-schema the decoders do not read ([conformance/results/suite-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/suite-decode.md)).

The random schemas of [conformance](conformance.md) go through the decoders too: on 600 schemas with 12 values each, flowschema and the decoders agree on all 7200 values ([conformance/results/props-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/props-decode.md)).

On ACP's `session/update`, 215 bytes a message on average, the decoder takes 86 ns, so `JSON.parse` and the decoder together take 25% longer than `JSON.parse` alone. The zod validator ACP's own TypeScript SDK 2.9.1 checks the same notification with, from the same schema, takes 15,344 ns: the decoder is 178 times faster ([bench/results/decode.md](https://github.com/localixai/flowapi/blob/main/bench/results/decode.md)).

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
