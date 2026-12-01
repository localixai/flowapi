// expect: TS2322 never
// A host naming a cancelled request's error where the protocol names its own code.
import { createPartialPeer } from '../src/index.js'

export const client = createPartialPeer({ as: 'client', to: 'server', cancelled: { code: -1, message: 'stopped' } })
