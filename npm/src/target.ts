// The language a command prints. The package's modules hold the TypeScript printers alone: a command
// asked for Rust names the Rust command, at the package's own version.

import { readFileSync } from 'node:fs'
import { Usage } from './sdk-cli.ts'

/** Takes `--target`'s value: `ts`, or a usage error that says where the other language is. */
export function typescriptOnly(target: string | undefined): void {
  if (target === 'rust') throw new Usage(`\`--target rust\` is the Rust command's: cargo install --locked --git https://github.com/localixai/flowapi --tag v${version()} flowapi-cli`)
  if (target !== 'ts') throw new Usage('`--target` is `ts` or `rust`')
}

/** The package's version. */
export function version(): string {
  const manifest = readFileSync(new URL('../package.json', import.meta.url), 'utf8')
  return (JSON.parse(manifest) as { version: string }).version
}
