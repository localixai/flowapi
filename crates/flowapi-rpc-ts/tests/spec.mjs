// JSON-RPC 2.0's own examples (section 7), read out of the specification's page as it is pinned
// (conformance/specs/jsonrpc/2.0.html): a server of their methods is sent each text of the client's
// and answers with the server's. Then what the specification says that no example shows. Answers are
// compared as JSON, a batch's in any order, as section 6 allows; the message of an error holds more
// here than the specification's few words, which it begins with. `tests(m, runtime)` is called by
// tsc.mjs as peer.mjs's is.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const page = readFileSync('conformance/specs/jsonrpc/2.0.html', 'utf8')

/** Each example: what is sent, one text after another, and what comes back to each. */
const examples = [...page.matchAll(/([^<>]+)(?:<\/p>)?\s*<pre>([\s\S]*?)<\/pre>/g)]
  .map(([, name, pre]) => [name, pre.replaceAll(/<br>/g, '\n').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&nbsp;', ' ')])
  .filter(([name]) => name.trim() !== 'Syntax:')
  .map(([name, text]) => {
    const exchanges = []
    for (const part of text.split(/^(?=-->|<--)/m)) {
      const said = part.slice(3).trim()
      if (part.startsWith('-->')) exchanges.push({ sent: said, back: undefined })
      else if (part.startsWith('<--') && !said.startsWith('//')) exchanges.at(-1).back = JSON.parse(said)
    }
    return { name: name.trim(), exchanges }
  })

const settle = async () => {
  for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r))
}

/** A batch's answers in one order, whatever order they and their members came in. */
const sorted = (v) => (Array.isArray(v) ? v.map((x) => JSON.stringify(Object.entries(x).sort())).sort() : v)

/** An error's message as the specification writes it: what it begins with. */
const plain = (v) => {
  if (Array.isArray(v)) return v.map(plain)
  if (v?.error === undefined) return v
  const { code, message } = v.error
  const known = ['Parse error', 'Invalid Request', 'Method not found', 'Invalid params', 'Internal error'].find((k) => message.startsWith(k))
  return { ...v, error: { code, message: known ?? message } }
}

export function tests(_, runtime) {
  /** What the examples' server sends back to one text. */
  const answers = async (text, options = {}) => {
    const p = runtime.createPartialPeer({}, {
      as: 'server',
      to: 'client',
      handlers: {
        subtract: async (p) => (Array.isArray(p) ? p[0] - p[1] : p.minuend - p.subtrahend),
        sum: async (p) => p.reduce((a, b) => a + b, 0),
        get_data: async () => ['hello', 5],
      },
      ...options,
    })
    p.receive(text)
    await settle()
    return p.drain().map((f) => plain(JSON.parse(f)))
  }
  const one = async (text) => {
    const all = await answers(text)
    assert.equal(all.length, 1, `${text}: ${JSON.stringify(all)}`)
    return all[0]
  }
  /** A client with one request sent, and how it ends when `text` arrives. */
  const answered = async (text) => {
    const p = runtime.createPartialPeer({}, { as: 'client', to: 'server' })
    const call = p.request('sum', [1])
    p.receive(text)
    return call.then((value) => ({ value }), (e) => ({ failure: e.failure, code: e.code }))
  }
  return [
    ['every example of the specification is there', () => assert.equal(examples.length, 12)],
    // req: jsonrpc-2.0.request-object.method — the examples, each method called by its name
    // req: jsonrpc-2.0.request-object.params — by position, by name, left out
    // req: jsonrpc-2.0.error-object.32700
    // req: jsonrpc-2.0.error-object.32600
    // req: jsonrpc-2.0.error-object.32601
    // req: jsonrpc-2.0.batch.should-response-object-exist-each-request-object
    // req: jsonrpc-2.0.batch.must-not-no-response-objects-contained-within-response
    ...examples.map(({ name, exchanges }) => [`the specification: ${name}`, async () => {
      for (const { sent, back } of exchanges) {
        assert.deepEqual((await answers(sent)).map(sorted), back === undefined ? [] : [sorted(back)], sent)
      }
    }]),
    // req: jsonrpc-2.0.request-object.id — a string, a number or null, and nothing else
    // req: jsonrpc-2.0.request-object.id.must-identifier-established-client-contain-string-number
    // req: jsonrpc-2.0.response-object.id.must-error-detecting-id-request-object-e
    ['an id comes back as it was sent, null too; another value is none', async () => {
      for (const id of ['"a"', '1', '-7', '1.5', 'null']) {
        assert.deepEqual(await one(`{"jsonrpc":"2.0","id":${id},"method":"sum","params":[1]}`), { jsonrpc: '2.0', id: JSON.parse(id), result: 1 })
        assert.deepEqual(await one(`{"jsonrpc":"2.0","id":${id},"params":[1]}`), { jsonrpc: '2.0', id: JSON.parse(id), error: { code: -32600, message: 'Invalid Request' } })
      }
      for (const id of ['true', '[]', '{}']) {
        assert.deepEqual(await one(`{"jsonrpc":"2.0","id":${id},"method":"sum","params":[1]}`), { jsonrpc: '2.0', id: null, error: { code: -32600, message: 'Invalid Request' } })
      }
    }],
    // req: jsonrpc-2.0.parameter-structures.must-present-parameters-rpc-call-provided-structured
    ['params that are neither an object nor an array are no request; null is none', async () => {
      for (const params of ['1', '"a"', 'true']) {
        assert.equal((await one(`{"jsonrpc":"2.0","id":1,"method":"get_data","params":${params}}`)).error.code, -32600)
      }
      assert.deepEqual((await one('{"jsonrpc":"2.0","id":1,"method":"get_data","params":null}')).result, ['hello', 5])
    }],
    // req: jsonrpc-2.0.request-object.jsonrpc.must-exactly-2-0
    ['another version is no request', async () => {
      for (const version of ['', '"jsonrpc":"1.0",', '"jsonrpc":2,']) {
        assert.equal((await one(`{${version}"id":1,"method":"sum","params":[1]}`)).error.code, -32600)
      }
    }],
    // req: jsonrpc-2.0.response-object.must-either-result-member-error-member-included
    ['an answer with both a result and an error, with neither, or of another version, ends its request unread', async () => {
      assert.deepEqual(await answered('{"jsonrpc":"2.0","id":1,"result":1}'), { value: 1 })
      assert.deepEqual(await answered('{"jsonrpc":"2.0","id":1,"result":null}'), { value: null })
      for (const text of ['{"jsonrpc":"2.0","id":1,"result":1,"error":{"code":1,"message":""}}', '{"id":1,"result":1}', '{"jsonrpc":"2.0","id":1}']) {
        assert.equal((await answered(text)).failure.kind, 'decode', text)
      }
      assert.equal((await answered('{"jsonrpc":"2.0","id":1,"error":{"code":7,"message":""}}')).code, 7)
    }],
  ]
}
