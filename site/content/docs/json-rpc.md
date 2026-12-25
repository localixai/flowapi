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

The random schemas of [conformance](conformance.md) go through the decoders too: on 600 schemas with 12 values each, flowschema and the decoders agree on all 7200 values ([conformance/results/props-decode.md](https://github.com/localixai/flowapi/blob/main/conformance/results/props-decode.md)).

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
