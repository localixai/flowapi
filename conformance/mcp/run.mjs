// Oracle O9: MCP, the Model Context Protocol, from its own files (conformance/suites/mcp). For
// every revision, flowapi reads `schema.json`, and:
//   - the TypeScript it writes is held to `schema.ts`, the source that JSON Schema is generated
//     from, both ways, type by type, by tsc: every value of the official type is a value of ours
//     (sound) and the reverse (precise). TypeScript's `object` (which arrays and functions are
//     too) is read as a JSON object, as `{"type": "object"}` says;
//   - the Rust it writes builds with no warning, and every example the revision ships reads into
//     its type and is written back equal to it (JSON's equality: `1` and `1.0` are one number).
// A type the official files themselves disagree on is listed, with why, in `known.json`; the run
// fails when the types that are not sound differ from that list either way.
// Run from the repository root after `cargo build --release`: node conformance/mcp/run.mjs
import { execFileSync, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const suite = 'conformance/suites/mcp'
const out = 'conformance/mcp/out'
const flowapi = 'target/release/flowapi'
const tsc = 'conformance/ts/node_modules/.bin/tsc'
const known = JSON.parse(readFileSync('conformance/mcp/known.json', 'utf8'))
const revisions = readdirSync(suite).filter((d) => /^\d{4}-\d\d-\d\d$|^draft$/.test(d)).sort()
mkdirSync(out, { recursive: true })
rmSync(join(out, 'ts'), { recursive: true, force: true })

const failures = []
const fail = (message) => failures.push(message)
const exported = (text, re) => new Set([...text.matchAll(re)].map((m) => m[1]))

// TypeScript: generated beside the official source, a check file of assignments, one tsc run.
const deep =
  'type Deep<T> = T extends readonly (infer E)[] ? Deep<E>[] : T extends object ? ' +
  '(object extends T ? { [key: string]: unknown } : { [K in keyof T]: Deep<T[K]> }) : T;'
const rows = []
const lineOf = new Map()
for (const rev of revisions) {
  const dir = join(out, 'ts', rev)
  mkdirSync(dir, { recursive: true })
  const run = spawnSync(flowapi, [join(suite, rev, 'schema.json'), '-q', '-o', join(dir, 'generated.ts')], { encoding: 'utf8' })
  if (run.status !== 0) {
    fail(`${rev}: flowapi did not generate TypeScript: ${run.stderr.trim()}`)
    continue
  }
  copyFileSync(join(suite, rev, 'schema.ts'), join(dir, 'official.ts'))
  const official = readFileSync(join(dir, 'official.ts'), 'utf8')
  const generic = exported(official, /export (?:interface|type) (\w+)\s*</g)
  const ours = exported(readFileSync(join(dir, 'generated.ts'), 'utf8'), /export type (\w+)/g)
  const theirs = [...exported(official, /export (?:interface|type|enum) (\w+)\b/g)].filter((n) => !generic.has(n))
  const common = theirs.filter((n) => ours.has(n)).sort()
  const lines = ['import type * as O from "./official";', 'import type * as G from "./generated";', deep]
  for (const t of common) {
    lines.push(`export const sound_${t}: G.${t} = null as unknown as Deep<O.${t}>;`)
    lineOf.set(`${dir}/check.ts:${lines.length}`, [rev, 'sound', t])
    lines.push(`export const precise_${t}: Deep<O.${t}> = null as unknown as G.${t};`)
    lineOf.set(`${dir}/check.ts:${lines.length}`, [rev, 'precise', t])
  }
  writeFileSync(join(dir, 'check.ts'), `${lines.join('\n')}\n`)
  rows.push({ rev, official: theirs.length, common: common.length, missing: theirs.filter((n) => !ours.has(n)), sound: new Set(), precise: new Set(), examples: null })
}
const flags = ['--ignoreConfig', '--strict', '--exactOptionalPropertyTypes', '--noEmit', '--target', 'es2022', '--module', 'esnext', '--moduleResolution', 'bundler', '--skipLibCheck', '--pretty', 'false']
let diagnostics = ''
try {
  execFileSync(tsc, [...flags, ...rows.map((r) => join(out, 'ts', r.rev, 'check.ts'))], { encoding: 'utf8' })
} catch (e) {
  diagnostics = e.stdout ?? ''
}
for (const m of diagnostics.matchAll(/^(\S+?)\((\d+),\d+\): error/gm)) {
  const hit = lineOf.get(`${m[1]}:${m[2]}`)
  const row = hit && rows.find((r) => r.rev === hit[0])
  if (row) row[hit[1]].add(hit[2])
  else fail(`tsc: ${m[0]}`)
}
for (const r of rows) {
  const unsound = [...r.sound].sort()
  const expected = [...(known[r.rev]?.unsound ?? [])].sort()
  if (unsound.join() !== expected.join()) fail(`${r.rev}: not sound: [${unsound}], known.json says [${expected}]`)
  if (r.missing.length) fail(`${r.rev}: no type for ${r.missing.join(', ')}`)
}

// Rust: one crate, a module per revision, a binary that reads every example and writes it back.
const crate = join(out, 'rust')
mkdirSync(join(crate, 'src', 'bin'), { recursive: true })
writeFileSync(join(crate, 'Cargo.toml'), '[package]\nname = "mcp-oracle"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n[dependencies]\nserde = { version = "1", features = ["derive"] }\nserde_json = "1"\n\n[workspace]\n')
const modules = []
const arms = []
for (const rev of revisions) {
  const mod = `v${rev.replaceAll('-', '')}`
  const file = join(crate, 'src', `${mod}.rs`)
  const run = spawnSync(flowapi, [join(suite, rev, 'schema.json'), '--target', 'rust', '-q', '-o', file], { encoding: 'utf8' })
  if (run.status !== 0) {
    fail(`${rev}: flowapi did not generate Rust: ${run.stderr.trim()}`)
    continue
  }
  // MCP's large unions are generated as they are, not boxed by a guess at their size.
  modules.push(`#[expect(clippy::large_enum_variant, reason = "generated")]\npub mod ${mod};`)
  const types = exported(readFileSync(file, 'utf8'), /^pub (?:struct|enum|type) (\w+)/gm)
  const examples = join(suite, rev, 'examples')
  if (!existsSync(examples)) continue
  for (const ty of readdirSync(examples).sort()) {
    const name = ty === 'Result' ? 'Result2' : ty
    if (!types.has(name)) {
      fail(`${rev}: an example of ${ty}, which has no Rust type`)
      continue
    }
    arms.push(`        ("${rev}", "${ty}") => round::<mcp_oracle::${mod}::${name}>(&text),`)
  }
}
writeFileSync(join(crate, 'src', 'lib.rs'), `//! MCP's revisions as flowapi writes them.\n${modules.join('\n')}\n`)
writeFileSync(join(crate, 'src', 'bin', 'roundtrip.rs'), `use serde_json::Value;

/// JSON's equality: numbers by value.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, a)| y.get(k).is_some_and(|b| same(a, b))),
        _ => a == b,
    }
}

fn round<T: serde::de::DeserializeOwned + serde::Serialize>(text: &str) -> Result<(), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let read: T = serde_json::from_value(value.clone()).map_err(|e| format!("not read: {e}"))?;
    let back = serde_json::to_value(&read).map_err(|e| e.to_string())?;
    if same(&back, &value) { Ok(()) } else { Err(format!("written back as {back}")) }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (rev, ty, path) = (args.next().unwrap_or_default(), args.next().unwrap_or_default(), args.next().unwrap_or_default());
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let result = match (rev.as_str(), ty.as_str()) {
${arms.join('\n')}
        _ => Err(String::from("no such type")),
    };
    if let Err(why) = result {
        println!("{why}");
        std::process::exit(1);
    }
}
`)
const build = spawnSync('cargo', ['build', '--release', '--quiet', '--message-format', 'short'], { cwd: crate, encoding: 'utf8' })
const said = `${build.stdout}${build.stderr}`.split('\n').filter((l) => /\b(warning|error)\b/.test(l))
if (build.status !== 0 || said.length) fail(`the Rust does not build cleanly:\n  ${said.slice(0, 10).join('\n  ')}`)
else {
  const bin = join(crate, 'target', 'release', 'roundtrip')
  for (const r of rows) {
    const examples = join(suite, r.rev, 'examples')
    if (!existsSync(examples)) continue
    r.examples = { read: 0, of: 0 }
    for (const ty of readdirSync(examples).sort()) {
      for (const f of readdirSync(join(examples, ty)).sort()) {
        r.examples.of++
        const run = spawnSync(bin, [r.rev, ty, join(examples, ty, f)], { encoding: 'utf8' })
        if (run.status === 0) r.examples.read++
        else fail(`${r.rev}: ${ty}/${f}: ${run.stdout.trim()}`)
      }
    }
  }
}

const lines = [
  '# O9: MCP, the Model Context Protocol',
  '',
  'Written by `node conformance/mcp/run.mjs`; do not edit. Each revision\'s `schema.json` through flowapi: the TypeScript held to the official `schema.ts` both ways by tsc (sound: every value of the official type is one of ours; precise: the reverse), the Rust built and every example the revision ships read into its type and written back equal. A type the official files disagree on is listed in `conformance/mcp/known.json` with why.',
  '',
  '| Revision | Types in schema.ts | Compared | Sound | Precise | Known upstream | Examples read and written back |',
  '| --- | ---: | ---: | ---: | ---: | ---: | ---: |',
]
for (const r of rows) {
  const ex = r.examples ? `${r.examples.read} of ${r.examples.of}` : '-'
  lines.push(`| ${r.rev} | ${r.official} | ${r.common} | ${r.common - r.sound.size} | ${r.common - r.precise.size} | ${r.sound.size} | ${ex} |`)
}
lines.push('', '## Known upstream', '')
for (const [rev, k] of Object.entries(known)) lines.push(`- ${rev}: ${k.why} Not sound against \`schema.ts\` for it: ${k.unsound.join(', ')}.`)
lines.push('', '## Failures', '', failures.length ? failures.map((f) => `- ${f}`).join('\n') : 'None.', '')
writeFileSync('conformance/results/mcp.md', lines.join('\n'))
console.log(lines.slice(4, 6 + rows.length).join('\n'))
if (failures.length) {
  console.log(`\n${failures.length} failures: conformance/results/mcp.md`)
  process.exit(1)
}
