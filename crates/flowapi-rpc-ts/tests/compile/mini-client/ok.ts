// What must compile against the mini case written for its client alone (`--as client`): a client
// peer, full and partial, with the same tables and results as the module for both sides.
import { createPartialPeer, createPeer, decoders } from '../src/index.js'

const client = createPeer({
  as: 'client',
  to: 'server',
  handlers: { 'ui/confirm': async (p) => ({ yes: p.question.length > 0 }) },
  notifications: { 'log/line': (p) => void p.text },
})
export const sum: Promise<number> = client.request('math/add', { a: 1, b: 2 }).then((r) => r.sum)
export const partial = createPartialPeer({ as: 'client', to: 'server' })
export const read = decoders['client']
