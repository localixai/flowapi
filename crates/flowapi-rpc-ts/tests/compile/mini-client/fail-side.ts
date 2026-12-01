// expect: TS2322 "server"
// A server's peer from the module written for the client: only the client's can be made.
import { createPartialPeer } from '../src/index.js'

export const server = createPartialPeer({ as: 'server', to: 'client' })
