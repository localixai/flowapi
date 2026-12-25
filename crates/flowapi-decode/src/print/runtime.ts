/** A refusal: where in the value and why. Its path grows on the way out of the checks. */
class Fail {
  readonly path: string
  readonly message: string
  constructor(path: string, message: string) {
    this.path = path
    this.message = message
  }
  /** The same refusal, one step further from the root. */
  at(key: string | number): Fail {
    const step = typeof key === 'number' ? String(key) : key.replaceAll('~', '~0').replaceAll('/', '~1')
    return new Fail(`/${step}${this.path}`, this.message)
  }
}

/** A compiled schema: the value decoded, or a refusal; what it evaluated added to `s`. */
type Check = (v: unknown, s?: Seen) => unknown

/**
 * What a schema and those applied in place to the same value evaluated of it, for
 * `unevaluatedProperties` and `unevaluatedItems`: properties by name, or all; items up to an
 * index, and others by index.
 */
class Seen {
  readonly props = new Set<string>()
  all = false
  items = 0
  readonly some = new Set<number>()
  add(o: Seen): void {
    for (const k of o.props) this.props.add(k)
    for (const i of o.some) this.some.add(i)
    this.all ||= o.all
    this.items = Math.max(this.items, o.items)
  }
}

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

/** Whether an object holds `k`. A key set to `undefined` is absent, as JSON writes it. */
const has = (v: Record<string, unknown>, k: string): boolean =>
  v[k] !== undefined && Object.hasOwn(v, k)

/** The keys of an object that hold a value. */
function keys(v: Record<string, unknown>): string[] {
  const out = Object.keys(v)
  return out.every((k) => v[k] !== undefined) ? out : out.filter((k) => v[k] !== undefined)
}

/** A refusal at `k`. */
const fail = (k: string | number, message: string): Fail => new Fail('', message).at(k)

/** JSON Schema's equality: numbers by value, arrays item by item, objects key by key. */
function equal(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) return false
    return a.every((x, i) => equal(x, b[i]))
  }
  if (!isObject(a) || !isObject(b)) return false
  const ka = keys(a)
  return ka.length === keys(b).length && ka.every((k) => has(b, k) && equal(a[k], b[k]))
}

/**
 * Whether no two items are equal. Strings, numbers, booleans and `null` are looked up in a set,
 * which holds `0` and `-0` as one, as `equal` does; only objects and arrays are compared in pairs.
 */
function unique(items: readonly unknown[]): boolean {
  const plain = new Set<unknown>()
  const deep: unknown[] = []
  for (const item of items) {
    if (typeof item === 'object' && item !== null) {
      if (deep.some((other) => equal(item, other))) return false
      deep.push(item)
    } else {
      if (plain.has(item)) return false
      plain.add(item)
    }
  }
  return true
}

/** A string's length in code points, as JSON Schema counts it. */
function length(s: string): number {
  let n = s.length
  for (let i = 0; i < s.length - 1; i++) {
    const c = s.charCodeAt(i)
    if (c >= 0xd800 && c <= 0xdbff) {
      const d = s.charCodeAt(i + 1)
      if (d >= 0xdc00 && d <= 0xdfff) {
        n--
        i++
      }
    }
  }
  return n
}

/**
 * Whether a string is canonical padded base64, as the pattern
 * `^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$` says,
 * in one pass: the engines' regular expressions fail on strings of millions of characters.
 */
function base64(s: string): boolean {
  const n = s.length
  if (n % 4 !== 0) return false
  const pad = n === 0 || s[n - 1] !== '=' ? 0 : s[n - 2] === '=' ? 2 : 1
  for (let i = 0; i < n - pad; i++) {
    const c = s.charCodeAt(i)
    const ok = (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c === 43 || c === 47
    if (!ok) return false
  }
  if (pad === 2) return 'AQgw'.includes(s[n - 3] ?? '')
  if (pad === 1) return 'AEIMQUYcgkosw048'.includes(s[n - 2] ?? '')
  return true
}

/** A number as an integer and a power of ten, from its shortest decimal text. */
function decimal(n: number): [bigint, number] {
  const [digits = '0', exponent = '0'] = String(Math.abs(n)).split('e')
  const [whole = '0', fraction = ''] = digits.split('.')
  return [BigInt(whole + fraction), Number(exponent) - fraction.length]
}

/** Whether `x` is a multiple of `m`, on the decimal values written, not their binary halves. */
function multiple(x: number, m: number): boolean {
  if (Number.isSafeInteger(x) && Number.isSafeInteger(m)) return x % m === 0
  const [a, ea] = decimal(x)
  const [b, eb] = decimal(m)
  const e = Math.min(ea, eb)
  return (a * 10n ** BigInt(ea - e)) % (b * 10n ** BigInt(eb - e)) === 0n
}

/** The deeper of two refusals: the one that got further into the value. */
const deeper = (a: Fail | undefined, b: Fail): Fail => (a === undefined || b.path.length > a.path.length ? b : a)

/** A refusal of a union: the deepest of its branches', or what the union is when none went in. */
const none = (deepest: Fail | undefined, what: string): Fail =>
  deepest === undefined || deepest.path === '' ? new Fail('', `matches none of the schemas of ${what}`) : deepest

/** The first value a branch decodes; else the refusal that went deepest. */
function first(v: unknown, branches: readonly Check[]): unknown {
  let deepest: Fail | undefined
  for (const b of branches) {
    const r = b(v)
    if (!(r instanceof Fail)) return r
    deepest = deeper(deepest, r)
  }
  return none(deepest, 'anyOf')
}

/** The value the one passing branch decodes; a refusal when none or several pass. */
function only(v: unknown, branches: readonly Check[]): unknown {
  let found: unknown
  let n = 0
  let deepest: Fail | undefined
  for (const b of branches) {
    const r = b(v)
    if (r instanceof Fail) {
      deepest = deeper(deepest, r)
      continue
    }
    if (++n > 1) return new Fail('', 'matches more than one schema of oneOf')
    found = r
  }
  return n === 1 ? found : none(deepest, 'oneOf')
}

/** `first`, every branch run so that each passing one's evaluation is added to `s`. */
function firstSeen(v: unknown, branches: readonly Check[], s: Seen): unknown {
  let found: unknown
  let n = 0
  let deepest: Fail | undefined
  for (const b of branches) {
    const t = new Seen()
    const r = b(v, t)
    if (r instanceof Fail) {
      deepest = deeper(deepest, r)
      continue
    }
    s.add(t)
    if (++n === 1) found = r
  }
  return n > 0 ? found : none(deepest, 'anyOf')
}

/** `only`, the passing branch's evaluation added to `s`. */
function onlySeen(v: unknown, branches: readonly Check[], s: Seen): unknown {
  let found: unknown
  let seen: Seen | undefined
  let deepest: Fail | undefined
  for (const b of branches) {
    const t = new Seen()
    const r = b(v, t)
    if (r instanceof Fail) {
      deepest = deeper(deepest, r)
      continue
    }
    if (seen !== undefined) return new Fail('', 'matches more than one schema of oneOf')
    seen = t
    found = r
  }
  if (seen === undefined) return none(deepest, 'oneOf')
  s.add(seen)
  return found
}

/** The schema resources entered while a value is decoded, outermost first: the dynamic scope. */
const scope: number[] = []

/** What a `$dynamicRef` reaches: the anchor of the outermost resource in scope that has one. */
function dynamic(anchors: ReadonlyMap<number, Check>, own: Check): Check {
  for (const r of scope) {
    const c = anchors.get(r)
    if (c !== undefined) return c
  }
  return own
}

/** The branches that can pass: those whose `const` on `key` is the value's, and those without. */
function pick(
  v: unknown,
  key: string,
  table: ReadonlyMap<string, readonly Check[]>,
  rest: readonly Check[],
  all: readonly Check[],
): readonly Check[] {
  if (!isObject(v)) return all
  const tag = v[key]
  return typeof tag === 'string' && Object.hasOwn(v, key) ? (table.get(tag) ?? rest) : rest
}

/** `o`, decoded from the object `v`, with `k` set to `r`: copied from `v` on the first change. */
function put(o: unknown, v: Record<string, unknown>, k: string, r: unknown): Record<string, unknown> {
  const out = (o === v ? { ...v } : o) as Record<string, unknown>
  if (k === '__proto__') Object.defineProperty(out, k, { value: r, writable: true, enumerable: true, configurable: true })
  else out[k] = r
  return out
}

/** `o`, decoded from the object `v`, without `k`. */
function drop(o: unknown, v: Record<string, unknown>, k: string): Record<string, unknown> {
  const out = (o === v ? { ...v } : o) as Record<string, unknown>
  delete out[k]
  return out
}

/** `o`, decoded from the array `v`, with item `i` set to `r`. */
function putItem(o: unknown, v: readonly unknown[], i: number, r: unknown): unknown[] {
  const out = (o === v ? v.slice() : o) as unknown[]
  out[i] = r
  return out
}

/** Two values decoded from `v` by schemas that both apply to it, as one: what each changed. */
function merge(v: unknown, a: unknown, b: unknown): unknown {
  if (b === v || a === b) return a
  if (a === v) return b
  if (isObject(v) && isObject(a) && isObject(b)) {
    let out: unknown = a
    for (const k of Object.keys(b)) if (b[k] !== v[k]) out = put(out, a, k, merge(v[k], a[k], b[k]))
    for (const k of Object.keys(v)) if (!Object.hasOwn(b, k)) out = drop(out, a, k)
    return out
  }
  if (Array.isArray(v) && Array.isArray(a) && Array.isArray(b) && a.length === v.length && b.length === v.length) {
    return a.map((x, i) => merge(v[i], x, b[i]))
  }
  return b
}

/** A compiled schema's answer as a decoder gives it. */
function done<T>(check: Check, input: unknown): Decoded<T> {
  let r: unknown
  try {
    r = check(input)
  } catch (e) {
    if (e instanceof RangeError) return { ok: false, error: { path: '', message: 'nested too deeply to decode' } }
    throw e
  }
  if (r instanceof Fail) return { ok: false, error: { path: r.path, message: r.message } }
  return { ok: true, value: r as T }
}
