// What must compile against ACP v2: a client that prompts an agent and answers its requests,
// with every handler the client side needs, and params left out where ACP lets them be; its open
// unions narrowed by tag once their guards took the catch-all out.
import { createPeer, isKnownSessionUpdate, isKnownStateUpdate, type PromptResponse, type SessionId, type SessionUpdate, type StateUpdate } from '../src/index.js'

const client = createPeer({
  as: 'client',
  to: 'agent',
  handlers: {
    'session/request_permission': async () => ({ outcome: { outcome: 'cancelled' } }),
    'elicitation/create': async () => ({ action: 'cancel' }),
    'mcp/message': async () => ({ result: null }),
  },
  notifications: { 'session/update': (p) => void p.update },
})
const session: SessionId = 's'
export const prompted: Promise<PromptResponse> = client.request('session/prompt', { sessionId: session, prompt: [{ type: 'text', text: 'hi' }] })
export const listed = client.request('session/list')
client.notify('session/cancel', { sessionId: session })

export function toolCall(u: SessionUpdate): string | undefined {
  if (!isKnownSessionUpdate(u)) return undefined
  return u.sessionUpdate === 'tool_call_update' ? u.toolCallId : undefined
}

export function state(s: StateUpdate): string {
  if (!isKnownStateUpdate(s)) return `later: ${s.state}`
  switch (s.state) {
    case 'running':
    case 'idle':
    case 'requires_action':
    case 'unknown':
      return s.state
    default: {
      const none: never = s
      return none
    }
  }
}
