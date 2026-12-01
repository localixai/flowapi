// expect: TS2554 Expected 2-3 arguments
// A request whose params the protocol requires, sent without them.
import { createPartialPeer } from '../src/index.js'

const client = createPartialPeer({ as: 'client', to: 'server' })
export const r = client.request('math/add')
