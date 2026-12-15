# O9: MCP, the Model Context Protocol

Written by `node conformance/mcp/run.mjs`; do not edit. Each revision's `schema.json` through flowapi: the TypeScript held to the official `schema.ts` both ways by tsc (sound: every value of the official type is one of ours; precise: the reverse), the Rust built and every example the revision ships read into its type and written back equal. A type the official files disagree on is listed in `conformance/mcp/known.json` with why.

| Revision | Types in schema.ts | Compared | Sound | Precise | Known upstream | Examples read and written back |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2024-11-05 | 79 | 79 | 79 | 79 | 0 | - |
| 2025-03-26 | 83 | 83 | 83 | 83 | 0 | - |
| 2025-06-18 | 91 | 91 | 91 | 91 | 0 | - |
| 2025-11-25 | 145 | 145 | 145 | 145 | 0 | - |
| 2026-07-28 | 155 | 155 | 144 | 155 | 11 | 131 of 131 |
| draft | 155 | 155 | 144 | 155 | 11 | 130 of 130 |

## Known upstream

- 2026-07-28: its `schema.json` says `JSONValue` is `anyOf [JSONObject, array, {"type": ["string", "integer", "boolean"]}]`, while `schema.ts` says `string | number | boolean | null | JSONObject | JSONArray`: the generated JSON Schema lost `null` and narrowed `number` to `integer`. flowapi follows `schema.json`; with `JSONValue` as `schema.ts` has it, every type of the revision is sound and precise. Not sound against `schema.ts` for it: CallToolResultResponse, CreateMessageRequest, CreateMessageRequestParams, GetPromptResultResponse, InputRequest, InputRequests, InputRequiredResult, JSONArray, JSONObject, JSONValue, ReadResourceResultResponse.
- draft: its `schema.json` says `JSONValue` is `anyOf [JSONObject, array, {"type": ["string", "integer", "boolean"]}]`, while `schema.ts` says `string | number | boolean | null | JSONObject | JSONArray`: the generated JSON Schema lost `null` and narrowed `number` to `integer`. flowapi follows `schema.json`; with `JSONValue` as `schema.ts` has it, every type of the revision is sound and precise. Not sound against `schema.ts` for it: CallToolResultResponse, CreateMessageRequest, CreateMessageRequestParams, GetPromptResultResponse, InputRequest, InputRequests, InputRequiredResult, JSONArray, JSONObject, JSONValue, ReadResourceResultResponse.

## Failures

None.
