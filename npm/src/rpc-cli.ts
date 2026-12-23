// The command's `rpc`: a JSON-RPC protocol in the ACP convention and its extensions written as a
// TypeScript module, with the Rust command's arguments, messages and exit codes
// (crates/flowapi-cli/src/rpc.rs), over the third module, `flowapi-rpc.wasm`.

import { mkdirSync, writeFileSync } from 'node:fs'
import { formatDiagnostic, loadRpc } from './index.ts'
import { readProtocol } from './node.ts'
import { join, parent } from './paths.ts'
import { Usage } from './sdk-cli.ts'
import { typescriptOnly } from './target.ts'

/** `rpc <protocol> [--extend <extension>]… -o <dir> [--as <side>] [--quiet]`, as `rpc.rs` reads it. */
export interface Rpc {
  readonly kind: 'rpc'
  readonly base: string
  readonly extensions: readonly string[]
  readonly out: string
  readonly as: string | undefined
  readonly quiet: boolean
}

/** Reads `rpc`'s arguments; `'help'` for `-h`. */
export function parseRpc(args: readonly string[]): Rpc | 'help' {
  let base: string | undefined
  let out: string | undefined
  let side: string | undefined
  let quiet = false
  const extensions: string[] = []
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string
    if (arg === '-h' || arg === '--help') return 'help'
    if (arg === '-q' || arg === '--quiet') quiet = true
    else if (arg === '-o' || arg === '--out' || arg === '--output') {
      out = args[++i]
      if (out === undefined) throw new Usage('`-o` needs a directory')
    } else if (arg === '--extend') {
      const extension = args[++i]
      if (extension === undefined) throw new Usage('`--extend` needs an extension')
      extensions.push(extension)
    } else if (arg === '--as') {
      side = args[++i]
      if (side === undefined) throw new Usage('`--as` needs a side')
    } else if (arg === '-t' || arg === '--target') {
      typescriptOnly(args[++i])
    } else if (arg.startsWith('-')) throw new Usage(`unknown flag \`${arg}\` for \`rpc\``)
    else if (base !== undefined) throw new Usage('one protocol at a time: name an extension with `--extend`')
    else base = arg
  }
  if (base === undefined) throw new Usage('`rpc` needs a protocol')
  if (out === undefined) throw new Usage('`rpc` needs `-o <dir>`')
  return { kind: 'rpc', base, extensions, out, as: side, quiet }
}

/** Runs `rpc`: 0 when written, 1 when a file cannot be read or written or a finding is an error. */
export async function runRpc(command: Rpc): Promise<number> {
  let read
  try {
    read = await readProtocol(command.base, command.extensions)
  } catch (error) {
    process.stderr.write(`flowapi: ${error instanceof Error ? error.message : String(error)}\n`)
    return 1
  }
  const result = (await loadRpc()).rpc(read.documents, read.layers, { as: command.as })
  for (const d of result.diagnostics) {
    if (d.severity === 'error' || !command.quiet) process.stderr.write(`${formatDiagnostic(d)}\n`)
  }
  if (result.files.length === 0) {
    process.stderr.write(`flowapi: ${command.base} cannot be read into a protocol: nothing was written\n`)
    return 1
  }
  for (const file of result.files) {
    const path = join(command.out, file.path)
    try {
      mkdirSync(parent(path) || '.', { recursive: true })
      writeFileSync(path, file.text)
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error)
      process.stderr.write(`flowapi: cannot write ${path}: ${reason}\n`)
      return 1
    }
  }
  return 0
}
