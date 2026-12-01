// expect: TS2322 number
// A result read as another type: `sum` is a number.
import { createPartialPeer } from '../src/index.js'

const client = createPartialPeer({ as: 'client', to: 'server' })
export const r: Promise<string> = client.request('math/add', { a: 1, b: 2 }).then((x) => x.sum)
