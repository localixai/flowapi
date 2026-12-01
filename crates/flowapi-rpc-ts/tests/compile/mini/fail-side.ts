// expect: TS2345 ui/confirm
// A client calling a method the client itself handles, not the server.
import { createPartialPeer } from '../src/index.js'

const client = createPartialPeer({ as: 'client', to: 'server' })
export const r = client.request('ui/confirm', { question: 'sure?' })
