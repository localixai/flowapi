// What the command reads, for Node, Bun and Deno: a description and every file its references
// reach by a relative path, read as `crates/flowapi-cli/src/load.rs` reads them (the same URIs
// in the same order), so the output is the command's byte for byte. A YAML file is read by the
// module as the command reads it (`crates/flowapi-yaml`): which file is YAML, the JSON it is read
// into and the YAML line a diagnostic names are decided there, never here.

import { readFile, stat } from 'node:fs/promises'
import { dirname, isAbsolute, join, normalize } from 'node:path'
import { load, type Source } from './index.ts'
import type { Document, Options, Result } from './types.ts'

/** A file the package cannot read. */
export class ReadError extends Error {
  override readonly name = 'ReadError'
}

/**
 * The description at `path` and every file its `$ref`s and `$schema`s name by a relative path,
 * the description first. A file a reference names that does not exist is left to the generator,
 * which reports the reference it cannot resolve.
 */
export async function readDescription(path: string, source?: Source): Promise<Document[]> {
  const flowapi = await load(source)
  const out: Document[] = []
  const queue = [path]
  // Each path met, by its one spelling (the description keeps the one given, which its diagnostics
  // name): whether it is a file still to be read.
  const unread = new Map<string, boolean>()
  for (let next = queue.pop(); next !== undefined; next = queue.pop()) {
    const uri = next
    const name = normalize(uri)
    if (unread.get(name) === false) continue
    unread.set(name, false)
    const text = await read(uri)
    for (const reference of flowapi.references(text, uri)) {
      const hash = reference.indexOf('#')
      const resource = hash === -1 ? reference : reference.slice(0, hash)
      if (resource === '' || resource.includes('://') || resource.startsWith('urn:')) continue
      const file = decoded(resource)
      const reached = normalize(isAbsolute(file) ? file : join(dirname(uri), file))
      let read = unread.get(reached)
      if (read === undefined) {
        read = await isFile(reached)
        unread.set(reached, read)
      }
      if (read) queue.push(reached)
    }
    out.push({ uri, text })
  }
  return out
}

/**
 * A JSON-RPC protocol and its extensions as `flowapi rpc` reads them: each path normalized as the
 * command normalizes it, each file and every file its references reach read once, and the layers'
 * URIs in order, the protocol's first.
 */
export async function readProtocol(
  path: string,
  extensions: readonly string[] = [],
  source?: Source,
): Promise<{ documents: Document[]; layers: string[] }> {
  const documents: Document[] = []
  const layers: string[] = []
  for (const layer of [path, ...extensions].map((p) => normalize(p))) {
    for (const d of await readDescription(layer, source)) {
      if (!documents.some((o) => o.uri === d.uri)) documents.push(d)
    }
    layers.push(layer)
  }
  return { documents, layers }
}

/** Generates TypeScript from the description at `path` and the files its references reach. */
export async function generateFile(path: string, options?: Options): Promise<Result> {
  const flowapi = await load()
  return flowapi.generate(await readDescription(path), options)
}

/**
 * A reference is a URI: `a%20b.yaml` is the file `a b.yaml`. Its escapes decoded as the core decodes
 * them (`uri::decoded`): one that is not two hex digits is kept, and all of them when the bytes are
 * not UTF-8.
 */
function decoded(resource: string): string {
  try {
    return decodeURIComponent(resource.replace(/%(?![0-9a-f]{2})/gi, '%25'))
  } catch {
    return resource
  }
}

async function read(path: string): Promise<string> {
  try {
    return await readFile(path, 'utf8')
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error)
    throw new ReadError(`cannot read ${path}: ${reason}`, { cause: error })
  }
}

async function isFile(path: string): Promise<boolean> {
  try {
    return (await stat(path)).isFile()
  } catch {
    // Not there, or not readable: the generator names the reference it cannot resolve.
    return false
  }
}
