// expect: TS2322 AddResult
// A handler answering with what its method's result is not.
import { createPartialPeer } from '../src/index.js'

const server = createPartialPeer({ as: 'server', to: 'client' })
server.handle('math/add', async (p) => ({ total: p.a + p.b }))
