# Where this suite comes from

Copied unchanged from `github.com/modelcontextprotocol/modelcontextprotocol`, at commit
`583690ba12fa3fd1c30a316495151226ac37f090` (2026-12-14): each released revision's `schema/<date>/`
and `schema/draft/`, its `schema.json` (what flowapi reads) and `schema.ts` (the source the
JSON Schema is generated from, which the oracle compares the types with), and, where the revision
has them, its `examples/` (one directory per type, each file a value of it). Licence: `LICENSE`
beside this file (Apache-2.0 for the specification, MIT for contributions not relicensed).

Nothing here is ours: change nothing in place, so an update stays a plain copy.

To update: clone the repository, copy each revision's `schema.json`, `schema.ts` and
`examples/` over these (a new revision as a new directory), put the new commit here, and run the
oracle (`conformance/README.md`, O9).

    git clone --depth 1 https://github.com/modelcontextprotocol/modelcontextprotocol
    git -C modelcontextprotocol log -1 --format='%H %cs'
