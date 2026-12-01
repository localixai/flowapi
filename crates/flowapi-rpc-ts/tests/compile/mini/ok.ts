// What must compile against the mini case: a full server, a partial client, requests each way
// with their results typed by the tables, params left out where the protocol allows, options,
// handlers set later, the `_meta` and error tables, an open union narrowed once its guard took the
// catch-all out.
import { createPartialPeer, createPeer, isKnownMood, RpcError, type KnownMood, type MetaCarriers, type MetaKeys, type Mood, type ProtocolError, type ProtocolErrorData } from '../src/index.js'

const server = createPeer({
  as: 'server',
  to: 'client',
  handlers: {
    'math/add': async (p) => ({ sum: p.a + p.b }),
    'math/stats': async (p) => ({ calls: p?.since ?? 0 }),
    'math/old': async (p) => ({ sum: p.numbers.reduce((a, b) => a + b, 0) }),
    '_ext/echo': async (p) => ({ text: p.text }),
  },
  notifications: { 'math/reset': (p) => void p.to },
})
export const yes: Promise<boolean> = server.request('ui/confirm', { question: 'sure?' }).then((r) => r.yes)
server.notify('log/line', { text: 'started' })
server.notify('$/cancel_request', { requestId: 1 })

const client = createPartialPeer({ as: 'client', to: 'server', timeoutMs: 1000 })
export const raw = createPartialPeer({ as: 'client', to: 'server', decoders: false })
export const sum: Promise<number> = client.request('math/add', { a: 1, b: 2 }, { timeoutMs: 10, onProgress: () => {} }).then((r) => r.sum)
export const calls: Promise<number> = client.request('math/stats').then((r) => r.calls)
client.handle('ui/confirm', async (p, ctx) => ({ yes: p.question.length > 0 && !ctx.signal.aborted }))
client.onNotification('log/line', (p) => void p.text)
client.notify('math/reset', { to: 0 })

export const meta: MetaCarriers['AddParams'] = { 'ext/trace': 'abc' }
export const version: MetaKeys['ext/version'] = 2
export const limit: ProtocolErrorData['-32001'] = { max: 3 }
export const errors: ProtocolError[] = [{ code: -32001, message: 'over', data: { max: 1 } }, { code: -32002, message: 'busy' }]
export const thrown = new RpcError(-32001, 'over the limit', { max: 1 })

export function load(mood: Mood): number {
  if (!isKnownMood(mood)) return -1
  const known: KnownMood = mood
  switch (known.kind) {
    case 'calm':
      return 0
    case 'busy':
      return known.load
    default: {
      const none: never = known
      return none
    }
  }
}
