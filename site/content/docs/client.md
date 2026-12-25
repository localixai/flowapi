# A whole SDK

From a description and a short config, `flowapi-sdk.yml`, flowapi writes a TypeScript SDK's whole repository: the client, its runtime, a mock server, tests, a README and CI. This page covers the config, what the client does on every call, authentication, and how `generate` writes and rewrites the repository.

With npm, write `npx @localix-ai/flowapi` for `flowapi` in the commands below; the [Rust command](getting-started.md#the-rust-command) is `flowapi` itself.

## The config

`flowapi-sdk.yml` names what a description cannot: the resources, a name for each operation, pagination, environments and authentication. Four commands read the description, so the person or agent writing the config does not have to:

```sh
flowapi summary openapi.json --tag pets               # the operations in compact JSON
flowapi config draft openapi.json -o flowapi-sdk.yml  # a first config
flowapi config check flowapi-sdk.yml --json           # every issue at once
flowapi config schema > flowapi-sdk.schema.json       # the format as JSON Schema
```

A description named `summary` or `config` is read by its path: `flowapi ./summary`.

### summary

The operations in compact JSON, each with the pagination it looks like it has. It stays under `--max-bytes` (60 KB): over it, it gives the tags with their counts, to be read one at a time with `--tag` or `--path`.

### config draft

A first config that passes the check, but for the warnings of a scheme the client cannot send itself. The same description written in another order gives the same draft.

- Every operation is in a resource.
- A method's name leaves out the words its resource already says: `actions/get-actions-cache-retention-limit-for-enterprise` in `actions` is `get_cache_retention_limit_for_enterprise`. It keeps a word that qualifies it (`users`' `list_followers_for_authenticated_user`), and where two names meet, both take a longer one.
- Every security scheme is listed with an environment variable named after the API and the scheme. A description without security gets a commented example and no `security`, so `config check` warns `config.auth.none` until it is declared or `security: []` is written.

### config check

The config is held to its format (a member it does not name is an error) and to the description:

- every operation is in a resource, or in `skip` with a reason;
- every reference names an operation, and a typo names the closest;
- names are compared as words, so `list_all` and `listAll` are one name;
- a method's pagination fits its operation's parameters and response schema;
- `auth` and `security` name schemes that exist ([below](#what-config-check-says-about-auth)).

Each issue has a code, a JSON Pointer, the YAML line and a hint.

## The client

`generate` prints the client in TypeScript: `src/api.ts` (the [`--sdk`](sdk.md) output and the operations table), a class for each resource (`client.pets.photos.list(params, options)`), the client class with its options, and the runtime in `src/core/`. The runtime has no dependency and type-checks with `lib: ["es2022"]` alone. A call is awaited for its data; `asResponse()` and `withResponse()` give the raw response.

### Where a call goes

The first of these that is set:

1. the call's `baseURL`;
2. the client's `baseURL`;
3. the operation's own servers (an operation's over its Path Item's);
4. the config's environment;
5. the description's first server.

Each `{name}` in a server's URL is the caller's `serverVariables` value, checked against the variable's `enum`, or else its `default`. A relative server URL (`.`, `./v2`, `/v1`, or one of another document, written relative to the first) is resolved against `descriptionURL`, where the description is served (OpenAPI 3.1 and 3.2, "Relative References in API URLs"). A URL with a user name or password in it is never sent.

### Retries

By RFC 9110 9.2.2, a failed connection or a 408, 409, 429 or 5xx is retried when:

- the request is idempotent (GET, HEAD, OPTIONS, TRACE, PUT, DELETE);
- the server answers `x-should-retry: true` (`false` stops any retry);
- or it carries an idempotency key. With `defaults.idempotency_key: Idempotency-Key` in the config, every call of another method (POST, PATCH) sends a random key in that header, the same on each of its attempts, so the server can apply it once.

A POST without a key is never sent twice on the client's own. A 403 is not retried; a status that is no status code is read as a 5xx. `retries` is 1 unless the config says more, since a retry that failed is not retried again; a larger `maxRetries` is the caller's choice. The wait is what `retry-after-ms` or `Retry-After` ask (a wait past `maxRetryDelay` is refused), else a backoff.

### Redirects

The runtime follows redirects itself, not through `fetch`:

| Answer | What the client does |
| --- | --- |
| A 3xx with a `Location`, but 304, 305 and 306 | Follows it |
| 303 | A GET with no content |
| 301 or 302 to a POST | A GET, as browsers do |
| Any other method and status | Its method and content kept |
| A `Location` with no fragment | Keeps the request's |
| A loop, or a chain past 20 | Refused |
| Another origin | Refused unless `allowCrossOriginRedirects`, and then sent without the credentials |

A GET or HEAD with content, and an OPTIONS with content but no `Content-Type`, are refused before anything is sent.

### The rest of a call

- Each attempt is timed out with its body read; a stream's timer stops at its headers.
- Its listener is removed from the caller's `AbortSignal`. A deadline there (`AbortSignal.timeout`) is a timeout error, on a stream too; any other abort is `APIUserAbortError` on a call and ends a stream quietly.
- Credentials are masked in its logs.
- Lists are read by each pagination scheme, with a guard against a server that loops.
- Server-sent events and JSON lines are read whatever the chunks.

## Authentication

The client sends what an operation's security says, as OpenAPI writes it: the alternatives in order, the first it holds every credential of; the schemes of one alternative together; `{}` a credential that is optional; `security: []` none. An operation's own security wins over the description's, and a name in a referenced document is read from the entry document (Appendix F). Each scheme is an option of the client, else read from the environment variables `auth` names.

| Scheme | Sent as |
| --- | --- |
| `apiKey` | The key in its header, query parameter or cookie |
| `http` `bearer` | `Authorization: Bearer <token>`, the token held to RFC 6750's syntax |
| `http` `basic` | `Authorization: Basic <base64>` of the UTF-8 `user:password` (RFC 7617: no `:` in the user-id, no control character) |
| Another `http` scheme | `Authorization: <scheme> <credential>`. One that answers a challenge (`digest`, `negotiate`, `hoba`…) is refused, and a call gives `Authorization` itself |
| `oauth2`, `openIdConnect` | `Authorization: Bearer <token>`, a token or a function that gives one |
| `oauth2`, client credentials flow | The same, the token requested by the client ([below](#the-client-credentials-flow)) |
| `mutualTLS` | Nothing a request carries: the option `true`, and a `fetch` that presents the certificate |

A call none of whose alternatives can be met throws `CredentialError` before sending, naming the options and variables that would meet each. Credentials go only over `https:` or to `localhost`, `127.0.0.1` and `[::1]`; elsewhere the call throws `InsecureCredentialError`, unless `allowInsecureCredentials: true`, before any credential is read or token requested. A deprecated scheme still works, its option marked `@deprecated`.

### The client credentials flow

By RFC 6749 4.4: a POST of the form to `tokenUrl` (relative to the server's URL where it is relative, its query kept), the client's id and secret by HTTP basic and never in the body, the scopes the operation needs. The token is held until shortly before it expires, one request serves every call that waits on it, and it is requested again once on a 401. An error answer is a `TokenError`.

### In the config

`auth` declares what the description lacks, as the Security Scheme Object names it, and `security` lays over the operations' own: the top level for those with none, a method's over everything.

```yaml
auth:
  Token: { type: http, scheme: bearer, env_var: GITHUB_TOKEN }   # a scheme the description lacks
  ApiKey: { env_var: ACME_KEY }                                  # one it declares: options only
  Admin:
    type: http
    scheme: basic
    username_env_var: ACME_USER
    password_env_var: ACME_PASSWORD
  Service:
    type: oauth2
    token_url: https://login.acme.com/token
    client_id_env_var: ACME_ID
    client_secret_env_var: ACME_SECRET
    scopes: [read]
security: [{ Token: [] }, {}]                                    # a token, optional
```

### What config check says about auth

| Code | Level | When |
| --- | --- | --- |
| `config.auth.declared` | error | A scheme of the description is given a `type` again |
| `config.auth.unknown`, `config.security.unknown` | error | A name no scheme has |
| `config.auth.field` | error | A missing or foreign member |
| `config.auth.type`, `config.auth.in` | error | A `type` or `in` no scheme has |
| `config.auth.option` | error | An option of another kind, or without its pair |
| `config.auth.none` | warning | No operation needs a credential (`security: []` says so on purpose) |
| `config.auth.unlisted` | warning | An operation needs a scheme `auth` does not list |
| `config.auth.env` | warning | A scheme names no variable |
| `config.auth.refused` | warning | The description has a scheme that answers a challenge |
| `config.auth.mutual_tls` | warning | The description asks for a client certificate |
| `config.auth.deprecated` | warning | The description marks a scheme deprecated |

The generated repository's mock answers 401 with what is missing, its token endpoint holds the client to RFC 6749, its tests send made-up credentials of each kind, and its README has a row for every scheme.

## The repository

```sh
flowapi generate flowapi-sdk.yml --out .          # the repository, and .flowapi/lock.json
flowapi generate flowapi-sdk.yml --out . --check  # in CI: exits 1 when the output would differ
```

It is one package with no dependency at run time and `typescript` as its one development dependency.

| Part | What it is |
| --- | --- |
| The build | `tsc` twice, ES modules and CommonJS, each with its types; `exports` sends `import` and `require` each to its own |
| `scripts/` | POSIX scripts: `build`, `lint`, `test`, `check`, `mock` |
| The mock server | On `node:http`, printed from the description, strict where a client goes wrong (a path, a method, a required parameter, a body's media type), answering each operation with an example of its schema |
| Tests | A `node --test` file per resource, calling every method against the mock |
| `README.md` | Its counts and examples written from the config, never typed, each example compiled against the client by flowapi's tests |
| `api.md` | Every method's signature in the package's types |
| The rest | The repository's `AGENTS.md`, the license (MIT or Apache-2.0), CI on Node 20, 22 and 24, release-please's config |

The README's heading is `readme.title`, else the description's `info.title` with `TypeScript SDK` (`Twilio Studio API` is `Twilio Studio TypeScript SDK`). Its first paragraph is `readme.intro`, else `package.description`, which is also `package.json`'s description and defaults to a sentence of `info`; `package.keywords` go to `package.json`. Each method's doc comment is its operation's summary and description as plain text, with a link to its `externalDocs` and `@deprecated` where the description says so.

### Writing it again

`.flowapi/lock.json` holds the hash of every file written, of the description and of the config.

- A generated file changed by hand since is a conflict: nothing is written and `generate` exits 1.
- `src/lib/` and `examples/` are yours; `CHANGELOG.md` is written once.
- A file the lock does not list is never touched.
- A file no longer generated is deleted, unless it was changed.
- Every write is staged first, so a refusal leaves the folder as it was.
