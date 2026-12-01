// expect: TS2741 math/old
// The full constructor without a handler for one request its side handles.
import { createPeer } from '../src/index.js'

export const server = createPeer({
  as: 'server',
  to: 'client',
  handlers: {
    'math/add': async (p) => ({ sum: p.a + p.b }),
    'math/stats': async () => ({ calls: 0 }),
    '_ext/echo': async (p) => ({ text: p.text }),
  },
})
