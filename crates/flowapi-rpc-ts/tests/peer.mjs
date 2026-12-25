// The peer run on the mini case's compiled module, with no I/O: two peers wired frame to frame,
// or one peer and frames written here. Each test names what it holds (P<n>). `tests(m, runtime)`
// is called by tsc.mjs with the case's `index.js` and `runtime/peer.js`.
import assert from 'node:assert/strict'

/** Lets every handler and answer already started finish. */
const settle = async () => {
  for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r))
}

/** Timers the test fires by hand. */
function fakeTimers() {
  const armed = new Set()
  return {
    set: (run, ms) => {
      const h = { run, ms }
      armed.add(h)
      return h
    },
    clear: (h) => armed.delete(h),
    fire: () => {
      const all = [...armed]
      armed.clear()
      for (const h of all) h.run()
    },
    get armed() {
      return armed.size
    },
  }
}

const serverHandlers = (over = {}) => ({
  'math/add': async (p) => ({ sum: p.a + p.b }),
  'math/stats': async (p) => ({ calls: p === undefined ? -1 : p.since }),
  'math/old': async (p) => ({ sum: p.numbers.reduce((a, b) => a + b, 0) }),
  '_ext/echo': async (p) => ({ text: p.text }),
  ...over,
})

/** A server and a client wired frame to frame; every frame kept by direction. */
function pair(m, server = {}, client = {}) {
  const s = m.createPeer({ as: 'server', to: 'client', ...server, handlers: serverHandlers(server.handlers) })
  const c = m.createPartialPeer({ as: 'client', to: 'server', ...client })
  const toServer = []
  const toClient = []
  s.subscribe((f) => (toClient.push(JSON.parse(f)), c.receive(f)))
  c.subscribe((f) => (toServer.push(JSON.parse(f)), s.receive(f)))
  return { s, c, toServer, toClient }
}

/** A lone peer and what it sends. */
function lone(m, options = {}) {
  const p = m.createPartialPeer({ as: 'server', to: 'client', ...options })
  return { p, out: () => p.drain().map((f) => JSON.parse(f)) }
}

/** A value awaited through two `await`s more, as code behind a wrapper awaits a request. */
const deep = async (promise) => {
  const value = await promise
  await null
  return value
}

/**
 * A client peer that sent the server a request (`math/add`, read back by its result decoder) and
 * awaits it through a wrapper, then writes `answered`; its `log/line` handler writes `log <text>`.
 * `call.id` is the request's id, `call.done` settles once the awaiting code ran.
 */
function awaiting(m, handlers = {}, options = {}) {
  const order = []
  const p = m.createPartialPeer({ as: 'client', to: 'server', ...options, handlers, notifications: { 'log/line': (x) => void order.push(`log ${x.text}`) } })
  const done = (async () => {
    await deep(deep(p.request('math/add', { a: 1, b: 2 })))
    order.push('answered')
  })()
  const [frame] = p.drain().map((f) => JSON.parse(f))
  return { p, order, call: { id: frame.id, done } }
}

export function tests(m, runtime) {
  return [
    ['P1 a request is answered with its result, both ways', async () => {
      const { s, c } = pair(m, {}, { handlers: { 'ui/confirm': async (p) => ({ yes: p.question === 'ok?' }) } })
      assert.deepEqual(await c.request('math/add', { a: 2, b: 3 }), { sum: 5 })
      assert.deepEqual(await s.request('ui/confirm', { question: 'ok?' }), { yes: true })
      assert.equal(c.pending + s.pending, 0)
    }],
    ['P2 answers that come out of order reach their own requests', async () => {
      const gates = []
      const { c } = pair(m, { handlers: { 'math/add': (p) => new Promise((r) => gates.push(() => r({ sum: p.a + p.b }))) } })
      const first = c.request('math/add', { a: 1, b: 1 })
      const second = c.request('math/add', { a: 5, b: 5 })
      await settle()
      gates[1]()
      gates[0]()
      assert.deepEqual([await first, await second], [{ sum: 2 }, { sum: 10 }])
    }],
    ['P3 params the protocol lets be left out are left out of the frame', async () => {
      const { c, toServer } = pair(m)
      assert.deepEqual(await c.request('math/stats'), { calls: -1 })
      assert.equal('params' in toServer[0], false)
    }],
    ['P4 a notification reaches its handler; one with none is dropped', async () => {
      const lines = []
      const { s, c, toServer } = pair(m, {}, { notifications: { 'log/line': (p) => void lines.push(p.text) } })
      s.notify('log/line', { text: 'a' })
      s.notify('_ext/notice', { text: 'nobody listens' })
      await settle()
      assert.deepEqual(lines, ['a'])
      assert.equal(toServer.length, 0, 'a notification is never answered')
      void c
    }],
    ['P5 a request with no handler is answered "method not found"', async () => {
      const { s } = pair(m)
      await assert.rejects(s.request('ui/confirm', { question: '?' }), (e) => e instanceof m.RpcError && e.code === -32601)
    }],
    ['P6 a handler that throws an RpcError answers with it, data and all', async () => {
      const { c } = pair(m, { handlers: { 'math/add': async () => { throw new m.RpcError(-32001, m.errorMessages['-32001'], { max: 9 }) } } })
      await assert.rejects(c.request('math/add', { a: 1, b: 2 }), (e) => e instanceof m.RpcError && e.code === -32001 && e.data.max === 9 && e.message === 'over the limit')
    }],
    ['P7 any other throw is an internal error', async () => {
      const { c } = pair(m, { handlers: { 'math/add': async () => { throw new Error('boom') } } })
      await assert.rejects(c.request('math/add', { a: 1, b: 2 }), (e) => e.code === -32603 && e.message === 'boom')
    }],
    ['P8 an aborted signal gives up, sends the protocol\'s cancel, aborts the handler, and its late answer is no issue', async () => {
      const issues = []
      let seen
      let finish
      const { c, toServer } = pair(m, { handlers: { 'math/add': (p, ctx) => new Promise((r) => { seen = ctx.signal; finish = () => r({ sum: 0 }) }) } }, { onIssue: (i) => issues.push(i) })
      const controller = new AbortController()
      const call = c.request('math/add', { a: 1, b: 2 }, { signal: controller.signal })
      await settle()
      controller.abort('changed my mind')
      await assert.rejects(call, (e) => e instanceof m.PeerError && e.failure.kind === 'cancelled' && e.failure.reason === 'changed my mind')
      assert.deepEqual(toServer[1], { jsonrpc: '2.0', method: '$/cancel_request', params: { requestId: toServer[0].id } })
      assert.equal(seen.aborted, true)
      finish()
      await settle()
      assert.deepEqual(issues, [])
    }],
    ['P9 a signal aborted already sends nothing', async () => {
      const { c, toServer } = pair(m)
      const controller = new AbortController()
      controller.abort()
      await assert.rejects(c.request('math/add', { a: 1, b: 2 }, { signal: controller.signal }), (e) => e.failure.kind === 'cancelled')
      assert.equal(toServer.length, 0)
    }],
    ['P10 a handler cancelled that gives up answers with the protocol\'s code; the host names one only where the protocol has none', async () => {
      const giveUp = { '_ext/echo': (_, ctx) => new Promise((_, reject) => ctx.signal.addEventListener('abort', () => reject(new Error('stopped')))) }
      const { p, out } = lone(m, { handlers: giveUp })
      p.receive('{"jsonrpc":"2.0","id":"x","method":"_ext/echo","params":{"text":"t"}}')
      p.receive('{"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":"x"}}')
      await settle()
      assert.deepEqual(out(), [{ jsonrpc: '2.0', id: 'x', error: { code: -32800, message: 'Request cancelled' } }])
      const descriptor = { cancel: { method: 'stop', id: 'which' } }
      const q = runtime.createPartialPeer(descriptor, { as: 'server', to: 'client', cancelled: { code: -1, message: 'stopped' }, handlers: giveUp })
      q.receive('{"jsonrpc":"2.0","id":1,"method":"_ext/echo","params":{"text":"t"}}')
      q.receive('{"jsonrpc":"2.0","method":"stop","params":{"which":1}}')
      await settle()
      assert.deepEqual(q.drain().map((f) => JSON.parse(f).error), [{ code: -1, message: 'stopped' }])
    }],
    ['P11 a request with no answer in its time gives up and cancels', async () => {
      const timers = fakeTimers()
      const { p, out } = lone(m, { timers })
      const call = p.request('ui/confirm', { question: '?' }, { timeoutMs: 50 })
      assert.equal(timers.armed, 1)
      timers.fire()
      await assert.rejects(call, (e) => e instanceof m.PeerError && e.failure.kind === 'timeout' && e.failure.afterMs === 50)
      const frames = out()
      assert.deepEqual(frames[1], { jsonrpc: '2.0', method: '$/cancel_request', params: { requestId: frames[0].id } })
      assert.equal(p.pending, 0)
    }],
    ['P12 an answer in time stops the timer', async () => {
      const timers = fakeTimers()
      const { p, out } = lone(m, { timers, timeoutMs: 50 })
      const call = p.request('ui/confirm', { question: '?' })
      const [frame] = out()
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: frame.id, result: { yes: true } }))
      assert.deepEqual(await call, { yes: true })
      assert.equal(timers.armed, 0)
    }],
    ['P13 params a decoder refuses are answered "invalid params" with the path', async () => {
      const decoders = { server: { requests: { '_ext/echo': { params: (v) => (typeof v.text === 'string' ? { ok: true, value: v } : { ok: false, error: { path: '/text', message: 'not a string' } }) } } } }
      let called = false
      const { p, out } = lone(m, { decoders, handlers: { '_ext/echo': async () => ((called = true), { text: '' }) } })
      p.receive('{"jsonrpc":"2.0","id":7,"method":"_ext/echo","params":{"text":5}}')
      await settle()
      assert.deepEqual(out(), [{ jsonrpc: '2.0', id: 7, error: { code: -32602, message: 'Invalid params at /text: not a string', data: { path: '/text', message: 'not a string' } } }])
      assert.equal(called, false)
    }],
    ['P14 a decoder\'s value is what the handler and the caller get', async () => {
      // The server reads params by its own decoders; the client reads results by the server's.
      const decoders = { server: { requests: { 'math/add': { params: (v) => ({ ok: true, value: { ...v, b: 10 } }), result: (v) => ({ ok: true, value: { sum: v.sum * 2 } }) } } }, client: { requests: { 'math/add': { result: () => ({ ok: false, error: { path: '', message: 'the wrong side' } }) } } } }
      const { c } = pair(m, { decoders }, { decoders })
      assert.deepEqual(await c.request('math/add', { a: 1, b: 2 }), { sum: 22 })
    }],
    ['P15 a result a decoder refuses rejects the request with where', async () => {
      const decoders = { client: { requests: { 'ui/confirm': { result: () => ({ ok: false, error: { path: '/yes', message: 'not a boolean' } }) } } } }
      const { p, out } = lone(m, { decoders })
      const call = p.request('ui/confirm', { question: '?' })
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: out()[0].id, result: { yes: 'maybe' } }))
      await assert.rejects(call, (e) => e instanceof m.PeerError && e.failure.kind === 'decode' && e.failure.error.path === '/yes')
    }],
    ['P16 a notification a decoder refuses is an issue, not a call', async () => {
      const issues = []
      const decoders = { server: { notifications: { 'math/reset': () => ({ ok: false, error: { path: '/to', message: 'not a number' } }) } } }
      let called = false
      const { p } = lone(m, { decoders, onIssue: (i) => issues.push(i), notifications: { 'math/reset': () => void (called = true) } })
      p.receive('{"jsonrpc":"2.0","method":"math/reset","params":{"to":"zero"}}')
      await settle()
      assert.equal(called, false)
      assert.deepEqual(issues, [{ kind: 'notification', method: 'math/reset', error: { path: '/to', message: 'not a number' } }])
    }],
    ['P17 the capability hooks run before a request, a notification and a handler, and refuse by throwing', async () => {
      const seen = []
      const hooks = {
        request: (method) => { seen.push(`request ${method}`); if (method === 'ui/confirm') throw new Error('no ui') },
        notification: (method) => { seen.push(`notify ${method}`); throw new Error('no logs') },
        handler: (method) => void seen.push(`handle ${method}`),
      }
      const { p, out } = lone(m, { hooks, handlers: { '_ext/echo': async (x) => x } })
      await assert.rejects(p.request('ui/confirm', { question: '?' }), /no ui/)
      assert.throws(() => p.notify('log/line', { text: 'x' }), /no logs/)
      p.handle('math/add', async () => ({ sum: 0 }))
      assert.deepEqual(seen, ['handle _ext/echo', 'request ui/confirm', 'notify log/line', 'handle math/add'])
      assert.deepEqual(out(), [], 'nothing refused is sent')
    }],
    ['P18 a frame that is not JSON, not a message, or a batch', async () => {
      const { p, out } = lone(m, { handlers: serverHandlers() })
      p.receive('{nope')
      p.receive('{"jsonrpc":"1.0","id":1,"method":"math/add"}')
      p.receive('[]')
      p.receive('[{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":1,"b":1}},{"jsonrpc":"2.0","method":"math/reset","params":{"to":0}},{"jsonrpc":"2.0","id":2,"method":"nope"}]')
      await settle()
      // A lone message is answered after its turn, a frame refused whole at once: order aside.
      const frames = out()
      const single = frames.filter((f) => !Array.isArray(f)).map((f) => `${f.id} ${f.error.code}`)
      assert.deepEqual(single.sort(), ['1 -32600', 'null -32600', 'null -32700'])
      assert.deepEqual(frames.find(Array.isArray), [{ jsonrpc: '2.0', id: 1, result: { sum: 2 } }, { jsonrpc: '2.0', id: 2, error: { code: -32601, message: 'Method not found: nope' } }])
    }],
    ['P19 a response to no request is an issue; a method named like Object\'s own is not found', async () => {
      const issues = []
      const { p, out } = lone(m, { onIssue: (i) => issues.push(i), decoders: { server: { requests: {} } } })
      p.receive('{"jsonrpc":"2.0","id":99,"result":{}}')
      p.receive('{"jsonrpc":"2.0","id":1,"method":"constructor"}')
      await settle()
      assert.deepEqual(issues.map((i) => [i.kind, i.id]), [['response', 99]])
      assert.equal(out()[0].error.code, -32601)
    }],
    ['P20 closing gives up on every request and aborts every handler', async () => {
      let signal
      const { p, out } = lone(m, { handlers: { '_ext/echo': (_, ctx) => ((signal = ctx.signal), new Promise(() => {})) } })
      const call = p.request('ui/confirm', { question: '?' })
      p.receive('{"jsonrpc":"2.0","id":5,"method":"_ext/echo","params":{"text":"t"}}')
      await settle()
      out()
      p.close('bye')
      await assert.rejects(call, (e) => e.failure.kind === 'closed' && e.failure.reason === 'bye')
      assert.equal(signal.aborted, true)
      await assert.rejects(p.request('ui/confirm', { question: '?' }), (e) => e.failure.kind === 'closed')
      assert.deepEqual(out(), [], 'a closed peer sends nothing')
    }],
    ['P21 a protocol with no cancel gives up locally and sends nothing', async () => {
      const timers = fakeTimers()
      const p = runtime.createPartialPeer({}, { as: 'server', to: 'client', timers })
      const call = p.request('ui/confirm', { question: '?' }, { timeoutMs: 1 })
      timers.fire()
      await assert.rejects(call, (e) => e.failure.kind === 'timeout')
      assert.equal(p.drain().length, 1, 'the request alone')
    }],
    ['P22 progress the protocol reports reaches its request and starts its wait again', async () => {
      const timers = fakeTimers()
      const progress = { method: 'log/line', token: (p) => p.of, value: (p) => p.text, attach: (params, id) => ({ ...params, _meta: { progress: id } }) }
      const { p, out } = lone(m, { timers, progress })
      const seen = []
      const call = p.request('ui/confirm', { question: '?' }, { timeoutMs: 10, onProgress: (v) => seen.push(v) })
      const [frame] = out()
      assert.deepEqual(frame.params, { question: '?', _meta: { progress: frame.id } })
      const before = [...Array(timers.armed)]
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { of: frame.id, text: 'half' } }))
      assert.deepEqual(seen, ['half'])
      assert.equal(timers.armed, before.length, 'the timer is armed again, once')
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: frame.id, result: { yes: true } }))
      assert.deepEqual(await call, { yes: true })
    }],
    ['P23 drain hands frames out once; subscribe takes those waiting first', async () => {
      const { p } = lone(m)
      p.notify('log/line', { text: 'a' })
      const got = []
      const undo = p.subscribe((f) => got.push(JSON.parse(f).params.text))
      p.notify('log/line', { text: 'b' })
      undo()
      p.notify('log/line', { text: 'c' })
      assert.deepEqual(got, ['a', 'b'])
      assert.deepEqual(p.drain().map((f) => JSON.parse(f).params.text), ['c'])
      assert.deepEqual(p.drain(), [])
    }],
    ['P24 the printed decoders by default, by side: params refused with their path, a good call answered', async () => {
      const { p, out } = lone(m, { handlers: serverHandlers() })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":"1","b":2}}')
      p.receive('{"jsonrpc":"2.0","id":2,"method":"math/add","params":{"a":1,"b":2}}')
      await settle()
      const [refused, answered] = out().sort((x, y) => x.id - y.id)
      assert.equal(refused.error.code, -32602)
      assert.equal(refused.error.data.path, '/a')
      assert.deepEqual(answered.result, { sum: 3 })
    }],
    ['P25 the printed decoders apply the protocol\'s tolerance: a null `since` is read as its default', async () => {
      let seen
      const { p, out } = lone(m, { handlers: serverHandlers({ 'math/stats': async (q) => ((seen = q), { calls: 1 }) }) })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/stats","params":{"since":null}}')
      await settle()
      assert.deepEqual(seen, { since: 0 })
      assert.deepEqual(out()[0].result, { calls: 1 })
    }],
    ['P26 `decoders: false` hands code what arrives as it is', async () => {
      let seen
      const { p, out } = lone(m, { decoders: false, handlers: serverHandlers({ 'math/add': async (q) => ((seen = q), { sum: 0 }) }) })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":"1","b":2}}')
      await settle()
      assert.deepEqual(seen, { a: '1', b: 2 })
      assert.deepEqual(out()[0].result, { sum: 0 })
    }],
    ['P27 a response and a notification in one batch: the code awaiting the response runs first, however deep', async () => {
      const { p, order, call } = awaiting(m)
      p.receive(JSON.stringify([{ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }, { jsonrpc: '2.0', method: 'log/line', params: { text: 'first update' } }]))
      await call.done
      await settle()
      assert.deepEqual(order, ['answered', 'log first update'])
    }],
    ['P28 a response and a notification in two `receive` calls of one tick: the same order', async () => {
      const { p, order, call } = awaiting(m)
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'first update' } }))
      await call.done
      await settle()
      assert.deepEqual(order, ['answered', 'log first update'])
    }],
    ['P29 a request after a response: its handler is called after the awaiting code ran', async () => {
      const { p, order, call } = awaiting(m, { 'ui/confirm': async (x) => (order.push(`confirm ${x.question}`), { yes: true }) })
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: 'e', method: 'ui/confirm', params: { question: 'next?' } }))
      await call.done
      await settle()
      assert.deepEqual(order, ['answered', 'confirm next?'])
    }],
    ['P30 a handler that awaits does not hold the next message: delivery is ordered, handling is not serialized', async () => {
      const seen = []
      const { p } = lone(m, { notifications: { 'math/reset': async (x) => { seen.push(`start ${x.to}`); await new Promise(() => {}) } } })
      p.receive('{"jsonrpc":"2.0","method":"math/reset","params":{"to":1}}')
      p.receive('{"jsonrpc":"2.0","method":"math/reset","params":{"to":2}}')
      assert.deepEqual(seen, ['start 1', 'start 2'], 'both delivered at once, in order')
    }],
    ['P31 the host\'s `turn` is what a response waits for before the next message', async () => {
      const turns = []
      const { p, order, call } = awaiting(m, {}, { turn: (run) => void turns.push(run) })
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'held' } }))
      await call.done
      await settle()
      assert.deepEqual(order, ['answered'], 'nothing after the response until the turn')
      assert.equal(turns.length, 1)
      turns.shift()()
      assert.deepEqual(order, ['answered', 'log held'])
    }],
    ['P32 `receiveValue` takes parsed JSON: validated, answered and ordered as `receive`', async () => {
      const { p, order, call } = awaiting(m, { 'ui/confirm': async (x) => ({ yes: x.question === 'x' }) })
      p.receiveValue({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } })
      p.receiveValue({ jsonrpc: '2.0', method: 'log/line', params: { text: 'after' } })
      p.receiveValue('not a message')
      p.receiveValue([{ jsonrpc: '2.0', id: 1, method: 'ui/confirm', params: { question: 'x' } }])
      p.receiveValue({ jsonrpc: '2.0', id: 2, method: 'ui/confirm', params: { question: 5 } })
      await call.done
      await settle()
      assert.deepEqual(order, ['answered', 'log after'])
      const frames = p.drain().map((f) => JSON.parse(f))
      assert.deepEqual(frames.find((f) => !Array.isArray(f) && f.id === null).error.code, -32600)
      assert.deepEqual(frames.find(Array.isArray), [{ jsonrpc: '2.0', id: 1, result: { yes: true } }])
      assert.equal(frames.find((f) => f.id === 2).error.code, -32602)
    }],
    ['P34 `end`: a response and notifications queued, then the end in the same tick: all delivered in order, then the rest closed, then the end', async () => {
      const { p, order, call } = awaiting(m)
      const stats = p.request('math/stats', { since: 1 }).catch((e) => void order.push(`stats ${e.failure.kind} ${e.failure.reason}`))
      p.drain()
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'a' } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'b' } }))
      const ended = p.end('gone').then(() => void order.push('end'))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'after the end' } }))
      await Promise.all([call.done, stats, ended])
      assert.deepEqual(order, ['answered', 'log a', 'log b', 'stats closed gone', 'end'])
      assert.equal(p.pending, 0)
      await assert.rejects(p.request('math/add', { a: 1, b: 1 }), (e) => e.failure.kind === 'closed' && e.failure.reason === 'gone')
      assert.throws(() => p.notify('math/reset', { to: 0 }), (e) => e.failure.kind === 'closed')
      assert.deepEqual(p.drain(), [], 'an ended peer sends nothing')
      assert.equal(await p.end('again'), undefined, 'a second end is the same end')
    }],
    ['P35 `end` waits for the host\'s turn after a response before delivering the rest and ending', async () => {
      const turns = []
      const { p, order, call } = awaiting(m, {}, { turn: (run) => void turns.push(run) })
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'held' } }))
      p.end().then(() => void order.push('end'))
      await call.done
      await settle()
      assert.deepEqual(order, ['answered'], 'nothing after the response until the turn, and no end')
      turns.shift()()
      await settle()
      assert.deepEqual(order, ['answered', 'log held', 'end'])
    }],
    ['P36 `close`: what waits is dropped, what is in flight rejected at once; an `end` under way resolves', async () => {
      const turns = []
      const { p, order, call } = awaiting(m, {}, { turn: (run) => void turns.push(run) })
      const stats = p.request('math/stats', { since: 1 }).catch((e) => void order.push(`stats ${e.failure.kind} ${e.failure.reason}`))
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
      p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: 'dropped' } }))
      const ended = p.end('gone').then(() => void order.push('end'))
      p.close('stop')
      await Promise.all([call.done, stats, ended])
      turns.splice(0).forEach((run) => run())
      await settle()
      assert.deepEqual([...order].sort(), ['answered', 'end', 'stats closed stop'], 'the notification never delivered')
    }],
    ['P33 an open union: a later version\'s variant is decoded and is not known; a known one is', async () => {
      const moods = []
      const p = m.createPartialPeer({ as: 'client', to: 'server', notifications: { 'log/line': (x) => void moods.push(x.mood) } })
      p.receive('{"jsonrpc":"2.0","method":"log/line","params":{"text":"a","mood":{"kind":"busy","load":3}}}')
      p.receive('{"jsonrpc":"2.0","method":"log/line","params":{"text":"b","mood":{"kind":"sleepy","hours":8}}}')
      await settle()
      assert.deepEqual(moods.map((x) => [x.kind, m.isKnownMood(x)]), [['busy', true], ['sleepy', false]])
    }],
    ['P37 with no `setImmediate`, every peer turns on one message channel, never one each: a port with a listener lives as long as the page', async () => {
      const { setImmediate: immediate } = globalThis
      const Channel = globalThis.MessageChannel
      let made = 0
      globalThis.MessageChannel = class extends Channel {
        constructor() {
          super()
          made += 1
        }
      }
      delete globalThis.setImmediate
      try {
        for (let i = 0; i < 5; i++) {
          const { p, order, call } = awaiting(m)
          p.receive(JSON.stringify({ jsonrpc: '2.0', id: call.id, result: { sum: 3 } }))
          p.receive(JSON.stringify({ jsonrpc: '2.0', method: 'log/line', params: { text: `turn ${i}` } }))
          await call.done
          for (let w = 0; w < 5 && order.length < 2; w++) await new Promise((r) => setTimeout(r, 0))
          assert.deepEqual(order, ['answered', `log turn ${i}`], 'the turn ran')
        }
        assert.equal(made, 1, 'one channel for every peer')
      } finally {
        globalThis.setImmediate = immediate
        globalThis.MessageChannel = Channel
      }
    }],
    ['P38 what a handler answers that JSON cannot write is an internal error, and the rest of its batch goes out', async () => {
      const cycle = {}
      cycle.self = cycle
      const { p, out } = lone(m, {
        handlers: {
          'math/add': async () => ({ sum: 1n }),
          'math/stats': async () => cycle,
          'math/old': async () => { throw new m.RpcError(-32001, 'over the limit', { max: 1n }) },
          '_ext/echo': async (x) => ({ text: x.text }),
        },
      })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":1,"b":2}}')
      p.receive('{"jsonrpc":"2.0","id":2,"method":"math/stats"}')
      p.receive('{"jsonrpc":"2.0","id":3,"method":"math/old","params":{"numbers":[1]}}')
      p.receive('[{"jsonrpc":"2.0","id":4,"method":"math/add","params":{"a":1,"b":2}},{"jsonrpc":"2.0","id":5,"method":"_ext/echo","params":{"text":"t"}}]')
      await settle()
      const frames = out()
      assert.deepEqual(frames.filter((f) => !Array.isArray(f)).map((f) => [f.id, f.error?.code]).sort(), [[1, -32603], [2, -32603], [3, -32603]])
      const batch = frames.find(Array.isArray)
      assert.deepEqual([batch[0].id, batch[0].error.code], [4, -32603])
      assert.match(batch[0].error.message, /^Internal error: the answer cannot be written as JSON: /)
      assert.deepEqual(batch[1], { jsonrpc: '2.0', id: 5, result: { text: 't' } })
    }],
    ['P39 a request that cannot be written rejects and leaves nothing waiting', async () => {
      const timers = fakeTimers()
      const progress = { method: 'log/line', token: () => undefined, attach: () => { throw new Error('no token') } }
      const { p, out } = lone(m, { timers, timeoutMs: 50, progress })
      await assert.rejects(p.request('ui/confirm', { question: 1n }), TypeError)
      await assert.rejects(p.request('ui/confirm', { question: '?' }, { onProgress: () => {} }), /no token/)
      assert.deepEqual([p.pending, timers.armed, out()], [0, 0, []])
    }],
    ['P40 a subscriber that throws: the others get the frame; the peer\'s own frame is an issue, a caller\'s is thrown to it', async () => {
      const issues = []
      const { p } = lone(m, { onIssue: (i) => issues.push(i), handlers: serverHandlers() })
      const got = []
      p.subscribe(() => { throw new Error('closing') })
      p.subscribe((f) => got.push(f))
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":1,"b":2}}')
      p.receive('{nope')
      await settle()
      assert.deepEqual(got.map((f) => JSON.parse(f)).map((f) => [f.id, f.result ?? f.error.code]).sort(), [[null, -32700], [1, { sum: 3 }]])
      assert.deepEqual(issues.map((i) => [i.kind, i.message]), [['frame', 'closing'], ['frame', 'closing']])
      assert.deepEqual(issues.map((i) => i.frame), got)
      await assert.rejects(p.request('ui/confirm', { question: '?' }), /closing/)
      assert.equal(p.pending, 0)
      assert.throws(() => p.notify('log/line', { text: 'x' }), /closing/)
      assert.deepEqual(issues.slice(2).map((i) => JSON.parse(i.frame).method), ['$/cancel_request'], 'neither the request nor the notification is an issue')
    }],
    ['P41 a throw of the host\'s progress convention or of `onProgress` is an issue, and its batch is answered', async () => {
      const issues = []
      const token = (x) => { if (x.of === 'bad') throw new Error('no such token'); return x.of }
      const { p, out } = lone(m, { decoders: false, onIssue: (i) => issues.push(i), handlers: serverHandlers(), progress: { method: 'log/line', token } })
      p.request('ui/confirm', { question: '?' }, { onProgress: () => { throw new Error('no bar') } }).catch(() => {})
      const [{ id }] = out()
      const told = (of) => ({ jsonrpc: '2.0', method: 'log/line', params: { of } })
      p.receiveValue([told('bad'), told(id), { jsonrpc: '2.0', id: 1, method: 'math/add', params: { a: 1, b: 2 } }])
      await settle()
      assert.deepEqual(issues.map((i) => [i.kind, i.method, i.error.message]), [['notification', 'log/line', 'no such token'], ['notification', 'log/line', 'no bar']])
      assert.deepEqual(out(), [[{ jsonrpc: '2.0', id: 1, result: { sum: 3 } }]])
    }],
    ['P42 a decoder that throws: a request is answered with an internal error, a notification is an issue, a result rejects', async () => {
      const issues = []
      const broken = () => { throw new Error('a broken decoder') }
      const decoders = { server: { requests: { '_ext/echo': { params: broken } }, notifications: { 'math/reset': broken } }, client: { requests: { 'ui/confirm': { result: broken } } } }
      const { p, out } = lone(m, { decoders, onIssue: (i) => issues.push(i), handlers: serverHandlers(), notifications: { 'math/reset': () => {} } })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"_ext/echo","params":{"text":"t"}}')
      p.receive('{"jsonrpc":"2.0","method":"math/reset","params":{"to":0}}')
      await settle()
      assert.deepEqual(out().map((f) => [f.id, f.error.code, f.error.message]), [[1, -32603, 'a broken decoder']])
      assert.deepEqual(issues.map((i) => [i.kind, i.method, i.error.message]), [['request', '_ext/echo', 'a broken decoder'], ['notification', 'math/reset', 'a broken decoder']])
      const call = p.request('ui/confirm', { question: '?' })
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: out()[0].id, result: { yes: true } }))
      await assert.rejects(call, /a broken decoder/)
    }],
    ['P43 required params left out, or `null`: a request is answered "invalid params", a notification is an issue, no handler is called', async () => {
      const issues = []
      const called = []
      const handlers = serverHandlers({ 'math/add': async (x) => (called.push(x), { sum: 0 }) })
      const { p, out } = lone(m, { onIssue: (i) => issues.push(i), handlers, notifications: { 'math/reset': (x) => void called.push(x) } })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add"}')
      p.receive('{"jsonrpc":"2.0","id":2,"method":"math/add","params":null}')
      p.receive('{"jsonrpc":"2.0","method":"math/reset"}')
      p.receive('{"jsonrpc":"2.0","id":3,"method":"math/stats"}')
      await settle()
      const [first, second, third] = out().sort((x, y) => x.id - y.id)
      assert.deepEqual([first.error?.code, second.error?.code], [-32602, -32602])
      assert.deepEqual(third.result, { calls: -1 }, 'params that may be left out reach the handler as `undefined`')
      assert.deepEqual(called, [])
      assert.deepEqual(issues.map((i) => [i.kind, i.method, i.error.path]), [['notification', 'math/reset', '']])
    }],
    ['P44 `timeoutMs: Infinity` waits without end, over a default too; a time no timer holds is a RangeError', async () => {
      const timers = fakeTimers()
      const { p, out } = lone(m, { timers, timeoutMs: 50 })
      const call = p.request('ui/confirm', { question: '?' }, { timeoutMs: Infinity })
      assert.equal(timers.armed, 0)
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: out()[0].id, result: { yes: true } }))
      assert.deepEqual(await call, { yes: true })
      for (const timeoutMs of [NaN, -1, -Infinity, 2 ** 31]) {
        await assert.rejects(Promise.race([p.request('ui/confirm', { question: '?' }, { timeoutMs }), settle()]), RangeError, String(timeoutMs))
        assert.throws(() => lone(m, { timeoutMs }), RangeError)
      }
      assert.deepEqual([p.pending, timers.armed, out()], [0, 0, []])
      const longest = lone(m, { timers, timeoutMs: Infinity })
      longest.p.request('ui/confirm', { question: '?' }).catch(() => {})
      assert.equal(timers.armed, 0)
      longest.p.request('ui/confirm', { question: '?' }, { timeoutMs: 2 ** 31 - 1 }).catch(() => {})
      assert.equal(timers.armed, 1)
    }],
    ['P45 a subscriber that throws at frames that waited for it: each is told of, those after it are sent, and the undo is returned', async () => {
      const issues = []
      const timers = fakeTimers()
      const { p } = lone(m, { timers, timeoutMs: 50, onIssue: (i) => issues.push(i), handlers: serverHandlers() })
      const first = p.request('ui/confirm', { question: '1' })
      p.notify('log/line', { text: 'x' })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":1,"b":2}}')
      await settle()
      const last = p.request('ui/confirm', { question: '2' })
      const seen = []
      const undo = p.subscribe((f) => {
        seen.push(f)
        if (seen.length < 4) throw new Error('closing')
      })
      await assert.rejects(Promise.race([first, settle()]), /closing/)
      assert.deepEqual([seen.length, p.pending, timers.armed], [4, 1, 1])
      assert.deepEqual(issues, seen.slice(1, 3).map((frame) => ({ kind: 'frame', frame, message: 'closing' })))
      p.receive(JSON.stringify({ jsonrpc: '2.0', id: JSON.parse(seen[3]).id, result: { yes: true } }))
      assert.deepEqual(await last, { yes: true })
      undo()
      p.notify('log/line', { text: 'y' })
      assert.deepEqual([seen.length, p.drain().length], [4, 1])
    }],
    ['P46 what `onIssue` throws ends nothing: what is behind the issue is still answered, and no rejection is left unhandled', async () => {
      const unhandled = []
      const note = (e) => void unhandled.push(e.message)
      process.on('unhandledRejection', note)
      try {
        const { p } = lone(m, {
          onIssue: () => { throw new Error('a broken log') },
          handlers: serverHandlers(),
          notifications: { 'math/reset': () => { throw new Error('boom') } },
        })
        const add = (id) => ({ jsonrpc: '2.0', id, method: 'math/add', params: { a: 1, b: id } })
        const reset = { jsonrpc: '2.0', method: 'math/reset', params: { to: 0 } }
        p.receiveValue([reset, add(1)])
        p.receiveValue([{ ...reset, params: { to: 'zero' } }, { jsonrpc: '2.0', id: 99, result: {} }, add(2)])
        await settle()
        assert.deepEqual(p.drain().map((f) => JSON.parse(f)), [1, 2].map((id) => [{ jsonrpc: '2.0', id, result: { sum: 1 + id } }]))
        p.subscribe(() => { throw new Error('closing') })
        p.receiveValue(add(3))
        await settle()
        assert.deepEqual(unhandled, [])
      } finally {
        await settle()
        process.off('unhandledRejection', note)
      }
    }],
    ['P47 a result JSON leaves out (a function, a symbol, a `toJSON` that gives nothing) is an internal error; one that is `undefined` is `null`', async () => {
      const { p, out } = lone(m, {
        handlers: {
          'math/add': async () => () => 3,
          'math/old': async () => Symbol('sum'),
          'math/stats': async () => ({ toJSON: () => undefined }),
          '_ext/echo': async () => undefined,
        },
      })
      p.receiveValue({ jsonrpc: '2.0', id: 1, method: 'math/add', params: { a: 1, b: 2 } })
      p.receiveValue({ jsonrpc: '2.0', id: 2, method: 'math/old', params: { numbers: [1] } })
      p.receiveValue({ jsonrpc: '2.0', id: 3, method: 'math/stats' })
      p.receiveValue({ jsonrpc: '2.0', id: 4, method: '_ext/echo', params: { text: 't' } })
      await settle()
      const message = 'Internal error: the answer cannot be written as JSON: it leaves the result out'
      const refused = [1, 2, 3].map((id) => ({ jsonrpc: '2.0', id, error: { code: -32603, message } }))
      assert.deepEqual(out().sort((x, y) => x.id - y.id), [...refused, { jsonrpc: '2.0', id: 4, result: null }])
    }],
    ['P48 a request one subscriber threw at and another took is given up on: it rejects, the other side is told, its late answer is no issue', async () => {
      const issues = []
      const timers = fakeTimers()
      const { p } = lone(m, { timers, timeoutMs: 50, onIssue: (i) => issues.push(i) })
      const [handed, taken] = [[], []]
      p.subscribe((f) => {
        const { method } = JSON.parse(f)
        handed.push(method)
        if (method === 'ui/confirm') throw new Error('a broken log')
      })
      const undo = p.subscribe((f) => taken.push(JSON.parse(f)))
      await assert.rejects(p.request('ui/confirm', { question: '?' }), /a broken log/)
      const [{ id }] = taken
      assert.deepEqual(taken.slice(1), [{ jsonrpc: '2.0', method: '$/cancel_request', params: { requestId: id } }])
      p.receiveValue({ jsonrpc: '2.0', id, result: { yes: true } })
      assert.deepEqual([issues, p.pending, timers.armed], [[], 0, 0])
      // One that no subscriber took never went out: there is nothing to cancel.
      undo()
      await assert.rejects(p.request('ui/confirm', { question: '?' }), /a broken log/)
      assert.deepEqual([handed, issues], [['ui/confirm', '$/cancel_request', 'ui/confirm'], []])
    }],
    ['P49 a request answered while it is handed over stays answered: the next subscriber\'s throw cancels nothing', async () => {
      const { p } = lone(m)
      const taken = []
      p.subscribe((f) => {
        const { id, method } = JSON.parse(f)
        taken.push(method)
        p.receiveValue({ jsonrpc: '2.0', id, result: { yes: true } })
      })
      p.subscribe(() => { throw new Error('a broken log') })
      assert.deepEqual(await p.request('ui/confirm', { question: '?' }), { yes: true })
      assert.deepEqual(taken, ['ui/confirm'])
    }],
    ['P50 a handler that fails is told on its own side too, with what it threw; an RpcError and a cancel are answers, no issue', async () => {
      const issues = []
      const bug = new TypeError('no such column')
      const failing = {
        'math/add': async () => { throw bug },
        'math/stats': async () => 1n,
        'math/old': async () => { throw new m.RpcError(-32001, 'over the limit', { max: 9 }) },
        '_ext/echo': (_, ctx) => new Promise((_, reject) => ctx.signal.addEventListener('abort', () => reject(new Error('stopped')))),
      }
      const { p, out } = lone(m, { onIssue: (i) => issues.push(i), handlers: failing })
      p.receive('{"jsonrpc":"2.0","id":1,"method":"math/add","params":{"a":1,"b":2}}')
      p.receive('{"jsonrpc":"2.0","id":"s","method":"math/stats"}')
      p.receive('{"jsonrpc":"2.0","id":3,"method":"math/old","params":{"numbers":[1]}}')
      p.receive('{"jsonrpc":"2.0","id":4,"method":"_ext/echo","params":{"text":"t"}}')
      p.receive('{"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":4}}')
      await settle()
      assert.deepEqual(new Map(out().map((f) => [f.id, f.error.code])), new Map([[1, -32603], ['s', -32603], [3, -32001], [4, -32800]]))
      assert.deepEqual(issues.map((i) => [i.kind, i.id, i.method]), [['request', 1, 'math/add'], ['request', 's', 'math/stats']])
      assert.equal(issues[0].error, bug)
      assert.match(issues[1].error.message, /BigInt/)
    }],
    ['P51 a notification the protocol does not name is an issue, whatever the decoders; one it names with no handler, one the host handles and its progress are not', async () => {
      for (const decoders of [undefined, false, { server: {} }]) {
        const issues = []
        const got = []
        const { p, out } = lone(m, {
          ...(decoders === undefined ? {} : { decoders }),
          onIssue: (i) => issues.push(i),
          notifications: { 'host/own': (x) => void got.push(x) },
          progress: { method: 'host/progress', token: () => undefined },
        })
        const tell = (method) => p.receiveValue({ jsonrpc: '2.0', method, params: { to: 0 } })
        for (const method of ['math/reset', 'host/own', 'host/progress', 'math/later', 'constructor']) tell(method)
        // The client's own, which this side sends and does not take.
        tell('log/line')
        await settle()
        assert.deepEqual(issues, ['math/later', 'constructor', 'log/line'].map((method) => ({ kind: 'unknown', method })))
        assert.deepEqual([got, out()], [[{ to: 0 }], []])
      }
    }],
  ]
}
