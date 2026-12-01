// expect: TS2741 mcp/message
// A client peer of ACP without a handler for one request the client handles.
import { createPeer } from '../src/index.js'

export const client = createPeer({
  as: 'client',
  to: 'agent',
  handlers: {
    'session/request_permission': async () => ({ outcome: { outcome: 'cancelled' } }),
    'elicitation/create': async () => ({ action: 'cancel' }),
  },
})
