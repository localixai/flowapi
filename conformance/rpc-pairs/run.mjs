// O10: a protocol read alike in both languages. Values of ACP (the stream of bench/decode and a few
// more), and each of them with one node changed (every node put in turn to each of a few other
// values, every member left out), are read by the TypeScript decoders flowapi prints, which accept
// exactly what the schema and the protocol's tolerance rules do, and by its Rust types. A value the
// decoders accept must be read by Rust, into the same value; one they refuse may still be read by
// Rust, whose types do not state every keyword (a wider type is sound). So may a part of a value be
// kept by Rust as it was sent where the decoders drop it by a tolerance rule: an empty `changes`,
// which `minItems` refuses. Both are counted.
// Run from the repository root after `cargo test -p flowapi-decode --test protocol`, which writes
// the decoders:
//   node conformance/rpc-pairs/run.mjs
// Exits 1 when a value is read otherwise.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { isDeepStrictEqual } from 'node:util'
import { pathToFileURL } from 'node:url'

const ts = await import(pathToFileURL(resolve('target/tmp/flowapi-decode/acp/decoders.ts')).href)
const update = (u) => ({ sessionId: 's', update: u })
const text = (t) => ({ type: 'content', content: { type: 'text', text: t } })
const seeds = [
  ...JSON.parse(readFileSync('bench/decode/stream.json', 'utf8')).map((v) => ['UpdateSessionNotification', v]),
  ['UpdateSessionNotification', update({
    sessionUpdate: 'tool_call_update', toolCallId: 't', title: 'T', kind: 'edit', status: 'completed',
    content: [text('a'), { type: 'diff', changes: [{ type: 'add', path: '/a', content: 'x' }] }],
    locations: [{ path: '/a', line: 3 }], rawInput: { a: [1] }, _meta: { k: 1 },
  })],
  ['UpdateSessionNotification', update({
    sessionUpdate: 'config_option_update',
    configOptions: [{ configId: 'm', name: 'M', type: 'select', currentValue: 'a', options: [{ value: 'a', name: 'A' }] }, { configId: 'b', name: 'B', type: 'boolean', currentValue: true }],
  })],
  // Unions told apart no better than by trying each member, with rules inside them.
  ['UpdateSessionNotification', update({ sessionUpdate: 'state_update', state: 'idle', stopReason: 'end_turn', _meta: { a: 1 } })],
  ['UpdateSessionNotification', update({ sessionUpdate: 'state_update', state: 'idle', stopReason: 'error', message: 'm' })],
  ['CreateElicitationRequest', { mode: 'form', sessionId: 's', toolCallId: 't', message: 'm', requestedSchema: { type: 'object', properties: { a: { type: 'array', items: { type: 'string', enum: ['x'] } }, b: { type: 'array', items: { anyOf: [{ const: 'x', title: 'X' }] } } } } }],
  ['CreateElicitationRequest', { mode: 'url', requestId: 1, message: 'm', url: 'https://localix.ai', elicitationId: 'e' }],
  ['InitializeResponse', { protocolVersion: 2, info: { name: 'a', version: '1' }, capabilities: { session: {} }, authMethods: [{ methodId: 'm', name: 'M', type: 'terminal', args: ['x'], env: [{ name: 'A', value: '1' }] }] }],
  ['RequestPermissionRequest', { sessionId: 's', title: 't', description: null, options: [{ optionId: 'o', name: 'O', kind: 'allow_once' }], subject: { type: 'tool_call', toolCall: { toolCallId: 't', status: 'pending' } } }],
  ['NewSessionResponse', { sessionId: 's', configOptions: [] }],
]
const others = [null, 7, 1.5, 'x', true, [], {}, [null], { type: 'x' }]

/** `value` with each node changed, one at a time. */
function* changed(value) {
  yield* others
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) for (const v of changed(value[i])) yield value.with(i, v)
    yield [...value, 7, ...value]
  } else if (typeof value === 'object' && value !== null) {
    for (const [k, inner] of Object.entries(value)) {
      const { [k]: _, ...rest } = value
      yield rest
      for (const v of changed(inner)) yield { ...value, [k]: v }
    }
    yield { ...value, later: [{ version: 3 }] }
  }
}

const seen = new Set()
const cases = []
for (const [type, seed] of seeds) {
  for (const value of [seed, ...changed(seed)]) {
    const line = `${type} ${JSON.stringify(value)}`
    if (seen.has(line)) continue
    seen.add(line)
    cases.push({ type, line, value })
  }
}
execFileSync('cargo', ['build', '--release', '--locked', '--quiet', '--manifest-path', 'conformance/rpc-pairs/Cargo.toml'], { stdio: 'inherit' })
const out = execFileSync(resolve('conformance/rpc-pairs/target/release/flowapi-rpc-pairs'), { input: cases.map((c) => c.line).join('\n'), encoding: 'utf8', maxBuffer: 1 << 28 })
const lines = out.trimEnd().split('\n')

let accepted = 0
let refused = 0
let wider = 0
let kept = 0
const wrong = []
cases.forEach((c, i) => {
  const theirs = ts[`decode${c.type}`](c.value)
  const read = lines[i]
  if (!theirs.ok) {
    refused++
    if (!read.startsWith('!')) wider++
    return
  }
  accepted++
  if (read.startsWith('!')) wrong.push(`refused by Rust: ${c.line}\n  ${read}`)
  else if (isDeepStrictEqual(JSON.parse(read), JSON.parse(JSON.stringify(theirs.value)))) return
  else if (isDeepStrictEqual(JSON.parse(read), c.value)) kept++
  else wrong.push(`read otherwise: ${c.line}\n  ts:   ${JSON.stringify(theirs.value)}\n  rust: ${read}`)
})
for (const w of wrong.slice(0, 20)) console.error(w.slice(0, 900))
console.log(`${cases.length} values: ${accepted} accepted, ${accepted - wrong.length - kept} of them read alike in Rust and ${kept} kept by it as sent; ${refused} refused, ${wider} of them read by Rust's wider types`)
if (wrong.length > 0 || accepted === 0) process.exit(1)
