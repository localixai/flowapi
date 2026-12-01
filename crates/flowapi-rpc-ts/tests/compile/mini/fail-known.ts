// expect: TS2322 "busy"
// The catch-all is not a known variant: a mood of a later version is not a `KnownMood`.
import type { KnownMood } from '../src/index.js'

export const later: KnownMood = { kind: 'sleepy' }
