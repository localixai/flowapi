// The decoders `cargo test -p flowapi-decode --test protocol` writes into the target's temporary
// folder, type-checked against their types and run under Node: each tolerance rule shown on the
// small case and on ACP v2, each test naming the rule (D<n>); and each pattern of
// tests/patterns.json, whose verdict flowapi gives when generating, held to the engine's own
// `new RegExp(pattern, 'u')`. The TypeScript compiler is the one the oracles use, under strict,
// exactOptionalPropertyTypes, noUncheckedIndexedAccess and noUnusedLocals; Node
// runs the `.ts` files by stripping their types, which the printed decoders allow.
// Run from the repository root, after the test above and `(cd conformance/ts && npm ci)`:
//   node crates/flowapi-decode/tests/decode.mjs
// Exits 1 when anything fails.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const tsc = resolve('conformance/ts/node_modules/.bin/tsc')
const dir = resolve('target/tmp/flowapi-decode')
const strict = ['--ignoreConfig', '--strict', '--exactOptionalPropertyTypes', '--noUncheckedIndexedAccess', '--noPropertyAccessFromIndexSignature', '--noUnusedLocals', '--target', 'es2022', '--module', 'nodenext', '--noEmit', '--pretty', 'false']
const failures = []

try {
  execFileSync(tsc, [...strict, join(dir, 'tolerance/decoders.ts'), join(dir, 'acp/decoders.ts')], { encoding: 'utf8' })
} catch (e) {
  failures.push(`tsc:\n${e.stdout.split('\n').slice(0, 20).join('\n')}`)
}

const tests = []
const test = (name, run) => tests.push([name, run])
const ok = (decoded) => {
  assert.equal(decoded.ok, true, JSON.stringify(decoded.error))
  return decoded.value
}

const mini = await import(pathToFileURL(join(dir, 'tolerance/decoders.ts')).href)
const acp = await import(pathToFileURL(join(dir, 'acp/decoders.ts')).href)
const block = { type: 'text', text: 'hi' }
const base = { changes: [block], tags: [] }

test('D1 default-on-error: an optional property its schema refuses is left out', () => {
  const v = ok(mini.decodeUpdate({ ...base, kind: 7, _meta: 'x' }))
  assert.deepEqual(v, base)
})
test('D2 default-on-error: a property with a `default` is read as it', () => {
  assert.deepEqual(ok(mini.decodeUpdate({ ...base, capabilities: { fs: 'yes' } })).capabilities, {})
})
test('D3 default-on-error: a required array is read as `[]`; absent it is still missing', () => {
  assert.deepEqual(ok(mini.decodeUpdate({ ...base, tags: 'a' })).tags, [])
  const missing = mini.decodeUpdate({ changes: [block] })
  assert.equal(missing.ok, false)
  assert.equal(missing.error.message, 'missing property `tags`')
})
test('D4 skip-invalid-items: refused items are dropped, the others kept in order', () => {
  const v = ok(mini.decodeUpdate({ ...base, tags: ['a', 1, 'b'], content: [block, { type: 'text' }, block] }))
  assert.deepEqual(v.tags, ['a', 'b'])
  assert.deepEqual(v.content, [block, block])
})
test('D5 skip-invalid-items: minItems counts the array as sent; not an array is refused', () => {
  assert.deepEqual(ok(mini.decodeUpdate({ ...base, changes: [{}] })).changes, [])
  const empty = mini.decodeUpdate({ ...base, changes: [] })
  assert.deepEqual([empty.ok, empty.error.path], [false, '/changes'])
  assert.equal(mini.decodeUpdate({ ...base, changes: 'x' }).ok, false)
})
test('D6 default-on-null: `null` is read as `[]`; any other refused value is refused', () => {
  assert.deepEqual(ok(mini.decodeUpdate({ ...base, args: null })).args, [])
  const bad = mini.decodeUpdate({ ...base, args: [1] })
  assert.deepEqual([bad.ok, bad.error.path], [false, '/args/0'])
})
test('D7 the input is never changed; a value no rule touched is the one given', () => {
  const input = { ...base, kind: 7 }
  ok(mini.decodeUpdate(input))
  assert.equal(input.kind, 7)
  const clean = { ...base, kind: 'read' }
  assert.equal(ok(mini.decodeUpdate(clean)), clean)
})
test('D8 the table by side: params and results', () => {
  assert.equal(mini.decoders.agent.requests['session/new'].result, mini.decodeNewResult)
  assert.equal(mini.decoders.client.notifications['session/update'], mini.decodeUpdate)
  assert.equal(ok(mini.decoders.agent.requests['session/new'].params({ cwd: '/' })).cwd, '/')
})

const update = (u) => ({ sessionId: 's', update: u })
const notify = acp.decoders.client.notifications['session/update']
test('D9 ACP: a tool call update with a bad kind and a bad content item', () => {
  const u = { sessionUpdate: 'tool_call_update', toolCallId: 't', kind: 7, content: [{ type: 'content', content: block }, { type: 'content' }] }
  const v = ok(notify(update(u))).update
  assert.equal('kind' in v, false)
  assert.deepEqual(v.content, [{ type: 'content', content: block }])
})
test('D10 ACP: initialize result with bad capabilities reads `{}`', () => {
  const r = { protocolVersion: 2, info: { name: 'a', version: '1' }, capabilities: { session: 5 } }
  // `session` is itself default-on-error inside the capabilities, so they hold and lose it.
  assert.deepEqual(ok(acp.decodeInitializeResponse(r)).capabilities, {})
  assert.deepEqual(ok(acp.decodeInitializeResponse({ ...r, capabilities: 3 })).capabilities, {})
})
test('D11 ACP: a provider whose `supported` is not an array reads `[]`', () => {
  const p = { providerId: 'p', supported: 'anthropic', required: false }
  assert.deepEqual(ok(acp.decodeProviderInfo(p)).supported, [])
  assert.deepEqual(ok(acp.decodeProviderInfo({ ...p, supported: ['openai', 3] })).supported, ['openai'])
})
test('D12 ACP: a terminal auth method with `args: null` reads `[]`', () => {
  const m = { methodId: 'm', name: 'n', args: null, env: null }
  const v = ok(acp.decodeAuthMethodTerminal(m))
  assert.deepEqual([v.args, v.env], [[], []])
})
test('D13 ACP: exact where no rule applies: a malformed known variant is refused', () => {
  const bad = notify(update({ sessionUpdate: 'agent_message_chunk', messageId: 'm' }))
  assert.equal(bad.ok, false)
  const custom = notify(update({ sessionUpdate: '_mine', anything: 1 }))
  assert.equal(custom.ok, true)
})

test('D14 every pattern flowapi takes compiles under the `u` flag, and every one it refuses does not', () => {
  const corpus = JSON.parse(readFileSync(join(dir, 'patterns.json'), 'utf8'))
  const wrong = corpus.filter(([p, ok]) => {
    let engine = true
    try {
      new RegExp(p, 'u')
    } catch {
      engine = false
    }
    // "later": valid, but refused because Node.js 20, the decoders' oldest engine, does not
    // compile it; a newer engine may or may not.
    return ok === 'later' ? false : engine !== ok
  })
  assert.deepEqual(wrong, [])
})

test('D15 base64 is checked by a loop: a file of 4.5 MB passes, and the loop answers as the pattern does', () => {
  const pattern = new RegExp('^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$', 'u')
  const data = (n) => mini.decodeNewResult({ sessionId: 's', data: n })
  // 6 million characters: the pattern itself throws RangeError in V8 and answers false in JSC.
  assert.equal(data(Buffer.alloc(4_500_000, 7).toString('base64')).ok, true)
  assert.equal(data(`${'QUJD'.repeat(1_500_000)}Q`).ok, false)
  const same = (s) => assert.equal(data(s).ok, pattern.test(s), JSON.stringify(s))
  // Every string of up to four characters over the kinds the pattern tells apart, alone and
  // after a whole group: a last character both endings take, one only `=` takes, one neither does.
  const alphabet = ['A', 'E', 'B', '/', '=', '-', '\n', '\u00e9', '\ud83d']
  let strings = ['']
  for (let n = 0; n <= 4; n++) {
    for (const s of strings) for (const before of ['', 'QUJD']) same(before + s)
    strings = strings.flatMap((s) => alphabet.map((c) => s + c))
  }
  // Every ASCII character at each place of a last group, whole and padded either way.
  for (const group of ['QUJD', 'QUI=', 'QQ==']) {
    for (let at = 0; at < 4; at++) {
      for (let c = 0; c < 128; c++) same(`QUJD${group.slice(0, at)}${String.fromCharCode(c)}${group.slice(at + 1)}`)
    }
  }
  for (let n = 0; n < 40; n++) {
    const s = Buffer.from(Array.from({ length: n }, (_, i) => (i * 37 + n) % 256)).toString('base64')
    assert.equal(data(s).ok, true, s)
  }
})

test('D16 uniqueItems: plain values are read in one pass, and the answer is that of comparing every pair', () => {
  const holds = (ids) => mini.decodeNewResult({ sessionId: 's', ids }).ok
  const many = Array.from({ length: 1000 }, (_, i) => `id ${i}`)
  // The reads of an item are counted, not timed: a few each, where comparing pairs takes a thousand.
  let reads = 0
  const counted = new Proxy(many, {
    get: (ids, key) => {
      if (/^\d+$/.test(String(key))) reads++
      return Reflect.get(ids, key)
    },
  })
  assert.equal(holds(counted), true)
  assert.ok(reads <= 10 * many.length, `${reads} reads`)
  assert.equal(holds([...many, 'id 7']), false)
  // Values in groups of equal ones: a pair is unique when its two are of different groups.
  const groups = [[0, -0], [1, 1], ['1', '1'], [true, true], [false], [null, null], [''], [{}, {}], [[], []], [{ a: 1, b: [0] }, { b: [-0], a: 1 }], [{ a: 1 }], [[1, 2], [1, 2]], [[2, 1]]]
  const values = groups.flatMap((g, of) => g.map((v) => ({ v, of })))
  values.forEach((a, i) => values.forEach((b, j) => {
    if (i === j) return
    assert.equal(holds([a.v, 'between', b.v]), a.of !== b.of, JSON.stringify([a.v, b.v]))
  }))
  assert.equal(holds(groups.map((g) => g[0])), true)
})

for (const [name, run] of tests) {
  try {
    run()
  } catch (e) {
    failures.push(`${name}: ${e.message}`)
  }
}
console.log(`${tests.length - failures.filter((f) => !f.startsWith('tsc')).length}/${tests.length} tests passed`)
if (failures.length > 0) {
  console.error(failures.join('\n'))
  process.exit(1)
}
