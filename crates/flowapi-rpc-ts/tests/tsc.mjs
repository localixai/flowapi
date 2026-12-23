// The protocols kept in tests/out/ type-checked, compiled and run. For each case its kept files
// and the runtime (src/runtime/) are written to a temporary folder beside the case's files of
// tests/compile/; the TypeScript compiler the oracles use checks them under strict,
// exactOptionalPropertyTypes and noUncheckedIndexedAccess with `lib: ["es2022"]` alone (the
// runtime names no platform type). `ok.ts` must compile; each `fail-*.ts` must fail with the
// error its first line names (`// expect: TS<code> <words of the message>`) and no other. Then
// the mini case again with the DOM's declarations, its `AbortSignal` given as a request's signal,
// and emitted as JavaScript that Node imports to run tests/peer.mjs and tests/spec.mjs. Every runtime file holds at
// most 300 lines of working code (G10, as for Rust).
// Run from the repository root, after `(cd conformance/ts && npm ci)`:
//   node crates/flowapi-rpc-ts/tests/tsc.mjs
// Exits 1 when anything fails.
import { execFileSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const tsc = resolve('conformance/ts/node_modules/.bin/tsc')
const crate = 'crates/flowapi-rpc-ts'
const runtime = join(crate, 'src/runtime')
const strict = ['--ignoreConfig', '--strict', '--exactOptionalPropertyTypes', '--noUncheckedIndexedAccess', '--noPropertyAccessFromIndexSignature', '--target', 'es2022', '--module', 'nodenext', '--pretty', 'false']
const failures = []

for (const name of readdirSync(runtime)) {
  const lines = readFileSync(join(runtime, name), 'utf8').split('\n').map((l) => l.trim())
  const working = lines.filter((l) => l !== '' && !l.startsWith('//') && !l.startsWith('/*') && !l.startsWith('*')).length
  if (working > 300) failures.push(`${runtime}/${name}: ${working} lines of working code, over 300`)
}

/** The compiler's errors, by file name; `{}` when it accepts them all. */
function check(args) {
  try {
    execFileSync(tsc, args, { encoding: 'utf8' })
    return {}
  } catch (e) {
    const byFile = {}
    for (const line of e.stdout.split('\n')) {
      const m = /^(.+?)\(\d+,\d+\): error (TS\d+): (.*)$/.exec(line)
      if (m === null) continue
      const file = m[1].split('/').pop()
      ;(byFile[file] ??= []).push({ code: m[2], message: m[3], line })
    }
    if (Object.keys(byFile).length === 0) byFile['?'] = [{ code: '?', message: e.stdout, line: e.stdout }]
    return byFile
  }
}

const root = mkdtempSync(join(tmpdir(), 'flowapi-rpc-'))
let compiled = 0
for (const name of readdirSync(join(crate, 'tests/compile')).sort()) {
  const dir = join(root, name)
  cpSync(join(crate, 'tests/out', name), join(dir, 'src'), { recursive: true })
  rmSync(join(dir, 'src', 'diagnostics.txt'))
  cpSync(runtime, join(dir, 'src', 'runtime'), { recursive: true })
  cpSync(join(crate, 'tests/compile', name), join(dir, 'compile'), { recursive: true })
  writeFileSync(join(dir, 'package.json'), '{"type":"module"}')
  const sources = readdirSync(join(dir, 'src'), { recursive: true }).filter((f) => f.endsWith('.ts')).map((f) => join(dir, 'src', f))
  const cases = readdirSync(join(dir, 'compile')).filter((f) => f.endsWith('.ts')).sort()
  const started = Date.now()
  const errors = check([...strict, '--lib', 'es2022', '--noEmit', ...sources, ...cases.map((c) => join(dir, 'compile', c))])
  for (const [file, list] of Object.entries(errors)) {
    if (!file.startsWith('fail-')) failures.push(`${name}/${file} must compile:\n${list.map((e) => e.line).join('\n')}`)
  }
  for (const c of cases.filter((c) => c.startsWith('fail-'))) {
    const expect = /^\/\/ expect: (TS\d+) (.+)$/m.exec(readFileSync(join(dir, 'compile', c), 'utf8'))
    const got = errors[c] ?? []
    if (expect === null) failures.push(`${name}/${c}: no \`// expect: TS<code> <words>\` line`)
    else if (got.length === 0) failures.push(`${name}/${c} compiled; it must fail with ${expect[1]}`)
    else if (!got.every((e) => e.code === expect[1]) || !got.some((e) => e.message.includes(expect[2]))) {
      failures.push(`${name}/${c} must fail with ${expect[1]} naming "${expect[2]}", and only so:\n${got.map((e) => e.line).join('\n')}`)
    } else compiled++
  }
  console.log(`${name}: ${sources.length} files type-checked, ${cases.length} cases, in ${((Date.now() - started) / 1000).toFixed(1)} s`)
}

// The mini case with the DOM's declarations: the platform's AbortSignal is a request's signal.
let passed = 0
const mini = join(root, 'mini')
writeFileSync(join(mini, 'dom.ts'), [
  `import { createPartialPeer } from "./src/index.js";`,
  `const client = createPartialPeer({ as: "client", to: "server", timers: { set: (run, ms) => setTimeout(run, ms), clear: (h) => clearTimeout(h as number) } });`,
  `export const sum = client.request("math/add", { a: 1, b: 2 }, { signal: new AbortController().signal });`,
].join('\n'))
const sources = readdirSync(join(mini, 'src'), { recursive: true }).filter((f) => f.endsWith('.ts')).map((f) => join(mini, 'src', f))
const dom = check([...strict, '--lib', 'es2022,dom', '--noEmit', ...sources, join(mini, 'dom.ts')])
if (Object.keys(dom).length > 0) failures.push(`the DOM's AbortSignal is not a request's signal:\n${Object.values(dom).flat().map((e) => e.line).join('\n')}`)
const emitted = check([...strict, '--lib', 'es2022', '--rootDir', join(mini, 'src'), '--outDir', join(mini, 'js'), ...sources])
if (Object.keys(emitted).length > 0) failures.push(`the mini case does not emit:\n${Object.values(emitted).flat().map((e) => e.line).join('\n')}`)
else {
  const m = await import(pathToFileURL(join(mini, 'js', 'index.js')).href)
  const peer = await import(pathToFileURL(join(mini, 'js', 'runtime', 'peer.js')).href)
  const all = [...(await import('./peer.mjs')).tests(m, peer), ...(await import('./spec.mjs')).tests(m, peer)]
  for (const [name, test] of all) {
    try {
      await test()
      passed++
    } catch (e) {
      failures.push(`${name}: ${e?.stack ?? e}`)
    }
  }
}
rmSync(root, { recursive: true, force: true })
if (failures.length > 0) {
  console.error(failures.join('\n\n'))
  process.exit(1)
}
console.log(`${compiled} compile-fail cases failed as they must; ${passed} runtime tests passed`)
