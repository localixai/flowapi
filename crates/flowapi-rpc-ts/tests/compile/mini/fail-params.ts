// expect: TS2322 string
// A request's params of the wrong type: `a` is a number.
import { createPartialPeer } from '../src/index.js'

const client = createPartialPeer({ as: 'client', to: 'server' })
export const r = client.request('math/add', { a: '1', b: 2 })
