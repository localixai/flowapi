// How long decoding ACP's `session/update` takes beside reading its JSON, and beside the zod
// validator ACP's own TypeScript SDK checks the same notification with: a stream of messages
// written by hand from the ACP v2 schema (stream.json, the params of each notification), each
// read with `JSON.parse` alone, then with `JSON.parse` and flowapi's decoder, then with
// `JSON.parse` and the SDK's validator. The SDK is pinned in ../competitors/package.json at the
// release whose `schema/v2/schema.unstable.json` flowapi's tests hold (same SHA-256), so both read
// the same schema. Its validators are not among the package's exports; the file is loaded by path.
// The decoders are the ones `cargo test -p flowapi-decode --test protocol` writes into the
// target's temporary folder. The budget is in ../budgets.json (`decode-vs-zod`), held here.
// Run from the repository root, after that test:
//   node bench/decode/run.mjs
// Writes bench/results/decode.md, where a figure the README or the site quotes comes from (G12),
// and decode.json, which `check` holds to the budget.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { cpus, totalmem } from 'node:os'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const module = resolve('target/tmp/flowapi-decode/acp/decoders.ts')
const { decoders } = await import(pathToFileURL(module).href)
const decode = decoders.client.notifications['session/update']
const sdk = resolve('bench/competitors/node_modules/@agentclientprotocol/sdk')
const sdkVersion = JSON.parse(readFileSync(resolve(sdk, 'package.json'), 'utf8')).version
const zodVersion = JSON.parse(readFileSync(resolve('bench/competitors/node_modules/zod/package.json'), 'utf8')).version
const zod = await import(pathToFileURL(resolve(sdk, 'dist/v2/unstable/schema/zod.gen.js')).href)
const validator = zod.zUpdateSessionNotification
const budgets = JSON.parse(readFileSync(resolve('bench/budgets.json'), 'utf8'))
const budget = budgets.rules.find((r) => r.id === 'decode-vs-zod')

const lines = JSON.parse(readFileSync(new URL('stream.json', import.meta.url), 'utf8')).map((m) => JSON.stringify(m))
for (const line of lines) {
  const r = decode(JSON.parse(line))
  if (!r.ok) throw new Error(`flowapi refused ${line}\n${r.error.path}: ${r.error.message}`)
  const z = validator.safeParse(JSON.parse(line))
  if (!z.success) throw new Error(`zod refused ${line}\n${z.error.message}`)
}
const bytes = lines.reduce((n, l) => n + Buffer.byteLength(l), 0)

/** The best of `rounds` timings of `n` passes over the stream, in nanoseconds per message. */
function time(run, n = 4000, rounds = 7) {
  let best = Infinity
  let sink = 0
  for (let r = 0; r < rounds; r++) {
    const start = process.hrtime.bigint()
    for (let i = 0; i < n; i++) for (const line of lines) sink ^= run(line) ? 1 : 0
    best = Math.min(best, Number(process.hrtime.bigint() - start) / (n * lines.length))
  }
  if (sink === 2) console.log('')
  return best
}

const parsed = lines.map((l) => JSON.parse(l))
let k = 0
const ours = (l) => decode(JSON.parse(l)).ok
const theirs = (l) => validator.safeParse(JSON.parse(l)).success
time(ours, 1000, 2)
time(theirs, 1000, 2)
const parse = time((l) => JSON.parse(l) !== null)
const both = time(ours)
const alone = time(() => decode(parsed[k++ % parsed.length]).ok)
const zodBoth = time(theirs)
const zodAlone = time(() => validator.safeParse(parsed[k++ % parsed.length]).success)
const mb = (ns) => ((bytes / lines.length) / ns) * 1000
const ns = (n) => `${n.toFixed(0)} ns`
const over = (n) => `+${(((n - parse) / parse) * 100).toFixed(0)}%`
const ratio = zodAlone / alone
const out = [
  '# Decoding ACP\'s `session/update`',
  '',
  `Written by \`node bench/decode/run.mjs\`; do not edit. ${new Date().toISOString().slice(0, 10)}, Node.js ${process.version}, ${cpus()[0]?.model ?? 'unknown CPU'}, ${cpus().length} cores, ${(totalmem() / 1e9).toFixed(1)} GB.`,
  '',
  `${lines.length} messages of \`bench/decode/stream.json\`, ${Math.round(bytes / lines.length)} bytes each on average, each read by \`JSON.parse\` alone, then with the decoder flowapi prints for ACP v2's \`session/update\`, then with the zod validator ACP's TypeScript SDK ${sdkVersion} checks it with (\`zUpdateSessionNotification\`, zod ${zodVersion}), both from the same schema. "Alone" is the check on values already parsed. The best of 7 rounds of 4,000 passes over the stream, after a warm-up. Both accept every message of the stream.`,
  '',
  '| Read | per message | MB/s |',
  '| --- | ---: | ---: |',
  `| \`JSON.parse\` | ${ns(parse)} | ${mb(parse).toFixed(0)} |`,
  `| \`JSON.parse\` and flowapi's decoder | ${ns(both)} (${over(both)}) | ${mb(both).toFixed(0)} |`,
  `| \`JSON.parse\` and ACP SDK's zod | ${ns(zodBoth)} (${over(zodBoth)}) | ${mb(zodBoth).toFixed(0)} |`,
  `| flowapi's decoder alone | ${ns(alone)} | |`,
  `| ACP SDK's zod alone | ${ns(zodAlone)} | |`,
  '',
  `flowapi's decoder alone is ${ratio.toFixed(1)}x faster than the SDK's zod alone.`,
  '',
]
mkdirSync(resolve('bench/results'), { recursive: true })
writeFileSync(resolve('bench/results/decode.md'), out.join('\n'))
const round = (n) => Math.round(n * 10) / 10
const figures = {
  node: process.version,
  acpSdk: sdkVersion,
  zod: zodVersion,
  messages: lines.length,
  bytesPerMessage: Math.round(bytes / lines.length),
  ns: { parse: round(parse), parseAndFlowapi: round(both), parseAndZod: round(zodBoth), flowapi: round(alone), zod: round(zodAlone) },
  zodOverFlowapi: round(ratio),
}
writeFileSync(resolve('bench/results/decode.json'), `${JSON.stringify(figures, null, 2)}\n`)
console.log(out.join('\n'))
if (budget && ratio < budget.minRatio) {
  console.error(`decode-vs-zod: ${ratio.toFixed(2)}x, the budget is ${budget.minRatio}x`)
  process.exit(1)
}
