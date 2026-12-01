// Runs every group module the harness wrote: each exports `decodeRoot` and `cases` (the cases'
// data as `JSON.parse` reads the suite's text). Prints one JSON object: for each module, the
// decoder's verdict on each case, or the error that stopped the module.
//   node run.mjs <folder> <module>…
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const [dir, ...files] = process.argv.slice(2)
const out = {}
for (const file of files) {
  try {
    const m = await import(pathToFileURL(join(dir, file)).href)
    out[file] = m.cases.map((data) => {
      const r = m.decodeRoot(data)
      return r.ok ? true : `${r.error.path || '/'}: ${r.error.message}`
    })
  } catch (e) {
    out[file] = { error: String(e && e.stack ? e.stack.split('\n').slice(0, 3).join(' | ') : e) }
  }
}
process.stdout.write(JSON.stringify(out))
