//! The table printed for each description in `tests/cases/` (`flowapi_sdk::table`, after the
//! TypeScript target's SDK for the same program), against the `.ts` kept beside it, this layer's
//! diagnostics after it as comments. `FLOWAPI_BLESS=1 cargo test -p flowapi-sdk --test table`
//! writes them anew; a change to one is read in review like code. `tests/tsc.mjs` type-checks
//! each kept table after the `--sdk` output it is appended to, and imports it under Node.
//!
//! servers.json (3.1), servers30.json and servers32.json (the same in 3.0 and 3.2, with `.` and
//! `./test`, relative to where the description is served): servers with variables (`enum`,
//! `description`, an `x-` member read by no one), a relative one, and each one
//! left out (a variable not defined, no `url`, no `default`) or kept with a warning (a `default`
//! outside `enum`, an empty `enum`, a query in the URL); a Path Item's servers, an operation's
//! over them, and empty lists that override nothing. defaults.json: 3.0 with no servers (`/`)
//! and no `security`, a cookie key, `mutualTLS` which 3.0 does not define, and how each body is
//! read (`text`, `json`, a range by what is sent). security.json: every scheme 3.1 has, one
//! behind a `$ref`, each one left out, the description's alternatives, `security: []`, scopes,
//! an empty requirement, a name no scheme has, and malformed lists. swagger20.json: `host`,
//! `basePath` and `schemes` lifted, an operation's own `schemes`, `securityDefinitions` with
//! 2.0's flows named as 3.x's, types 2.0 does not have. swagger-host.json: a host and no
//! `schemes` (the description's own scheme). swagger-nohost.json: no host (a relative URL, an
//! operation's `schemes` changing nothing) and a `basePath` without `/`. v32.json: a server's
//! `name`, a deprecated scheme, a Path Item behind `$ref` with servers and an
//! `additionalOperations` method, a requirement named by URI, the `query` method. encoding.json
//! (3.1): `multipart/form-data`'s and a form's Encoding Objects by name (a part's type with
//! parameters, a list of types kept, styles, a type inferred from `contentEncoding` through
//! `$ref` and `allOf`, never `oneOf`), one behind a request body's `$ref`, responses' and JSON's
//! encoding not read, a multipart body with none. encoding-v30.json: 3.0's fields (no style for
//! `multipart/form-data`, `format: binary` and `byte`). encoding-v32.json: `prefixEncoding`,
//! `itemEncoding`, nesting and its depth bound, `Content-Transfer-Encoding` from
//! `contentEncoding`. swagger-forms.json: 2.0's `formData` `collectionFormat` as styles.
//! A case's `x-flowapi-calls` are requests `tests/tsc.mjs` writes through its table.
//!
//! Each case names the requirements it covers in `x-flowapi-covers` (the ledger reads them).
#![expect(
    clippy::expect_used,
    reason = "a description that is not JSON fails the test by panicking"
)]

use flowapi::Documents;
use std::fmt::Write;
use std::path::Path;

fn table(uri: &str, text: &str) -> String {
    let mut docs = Documents::new();
    docs.add(uri, text).expect("JSON");
    let target = flowapi_ts::TypeScript::new("out.ts").with_sdk();
    let (program, _) = flowapi::program(&docs, &target);
    let program = program.expect("no error");
    let (mut text, diags) = flowapi_sdk::table(&docs, &program);
    for d in diags.all() {
        let _ = writeln!(text, "// {d}");
    }
    text
}

#[test]
fn tables_print_as_kept() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let bless = std::env::var_os("FLOWAPI_BLESS").is_some();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    names.sort();
    let mut changed = Vec::new();
    for case in names {
        let text = std::fs::read_to_string(&case).unwrap();
        let name = case.file_name().unwrap().to_string_lossy().into_owned();
        let printed = table(&name, &text);
        // G4: the same input prints the same bytes.
        assert_eq!(printed, table(&name, &text), "{name} printed twice differs");
        let kept = case.with_extension("ts");
        if bless {
            std::fs::write(&kept, &printed).unwrap();
        } else if std::fs::read_to_string(&kept).ok().as_deref() != Some(printed.as_str()) {
            changed.push(format!("{}:\n{printed}", kept.display()));
        }
    }
    assert!(
        changed.is_empty(),
        "printed otherwise than kept:\n{}",
        changed.join("\n")
    );
}

/// A description with no operation has no table, as it has no SDK.
#[test]
fn no_operations_no_table() {
    let text =
        r#"{"openapi":"3.1.0","info":{"title":"t","version":"1"},"servers":[{"url":"https://x"}]}"#;
    assert_eq!(table("none.json", text), "");
}

/// A JSON Schema document is no description: nothing is read.
#[test]
fn a_schema_reads_nothing() {
    let mut docs = Documents::new();
    docs.add("s.json", r#"{"type":"string"}"#).expect("JSON");
    let target = flowapi_ts::TypeScript::new("out.ts").with_sdk();
    let (program, _) = flowapi::program(&docs, &target);
    let (service, diags) = flowapi_sdk::read(&docs, &program.expect("no error"));
    assert_eq!(service, flowapi_sdk::Service::default());
    assert!(diags.all().is_empty());
}

/// A Server Object of another document: a relative URL is relative to that document, printed
/// relative to the first; one with a scheme, a host, an absolute path or a templated host as it is.
// req: oas-3.1.relative-references-in-api-urls.may-note-themselves-relative-referring-document — `./v2` of `paths/pets.json` is `paths/v2` from the description
// req: oas-3.2.server-object.relative-references-in-api-urls.may-note-themselves-relative-referring-document — the same in 3.2
#[test]
fn servers_of_another_document_are_relative_to_it() {
    for version in ["3.1.0", "3.2.0"] {
        let root = format!(
            r#"{{"openapi":"{version}","info":{{"title":"t","version":"1"}},"paths":{{"/pets":{{"$ref":"paths/pets.json"}}}}}}"#
        );
        let pets = r#"{"servers":[{"url":"./v2"},{"url":"../shared/v1"},{"url":"."},{"url":"/abs"},{"url":"//h.example/x"},{"url":"https://a.example/{v}","variables":{"v":{"default":"1"}}},{"url":"{scheme}://b.example","variables":{"scheme":{"default":"https"}}}],"get":{"operationId":"listPets","responses":{"204":{"description":"none"}}}}"#;
        let mut docs = Documents::new();
        docs.add("api/openapi.json", &root).expect("JSON");
        docs.add("api/paths/pets.json", pets).expect("JSON");
        let target = flowapi_ts::TypeScript::new("out.ts").with_sdk();
        let (program, _) = flowapi::program(&docs, &target);
        let (text, _) = flowapi_sdk::table(&docs, &program.expect("no error"));
        let want = r#"servers: [{ url: "paths/v2" }, { url: "shared/v1" }, { url: "paths" }, { url: "/abs" }, { url: "//h.example/x" }, { url: "https://a.example/{v}", variables: { "v": { default: "1" } } }, { url: "{scheme}://b.example", variables: { "scheme": { default: "https" } } }],"#;
        assert!(text.contains(want), "{version}:\n{text}");
    }
}

// req: oas-3.0.appendix-f-resolving-security-requirements-in-a-referenced-document.recommended-however-documented-section-tools-resolve-component — a name in a referenced document's operation resolves from the entry document
// req: oas-3.1.appendix-f-resolving-security-requirements-in-a-referenced-document.recommended-however-documented-section-tools-resolve-component — the same in 3.1
// req: oas-3.2.security-schemes.recommended-implementation-defined-whether-component-name-used — 3.2: resolved from the entry document, the RECOMMENDED choice
/// Appendix F: an operation in a referenced document names `Key`, which both documents declare
/// differently; the entry document's is the one sent, in every version that has the appendix.
#[test]
fn security_names_resolve_from_the_entry_document() {
    for version in ["3.0.3", "3.1.0", "3.2.0"] {
        let entry = format!(
            r#"{{"openapi":"{version}","info":{{"title":"t","version":"1"}},"servers":[{{"url":"https://x"}}],
            "paths":{{"/a":{{"$ref":"other.json#/paths/~1a"}}}},
            "components":{{"securitySchemes":{{"Key":{{"type":"apiKey","in":"header","name":"X-Entry"}}}}}}}}"#
        );
        let other = format!(
            r#"{{"openapi":"{version}","info":{{"title":"o","version":"1"}},
            "paths":{{"/a":{{"get":{{"operationId":"get","security":[{{"Key":[]}}],"responses":{{"200":{{"description":"ok"}}}}}}}}}},
            "components":{{"securitySchemes":{{"Key":{{"type":"apiKey","in":"query","name":"other"}}}}}}}}"#
        );
        let mut docs = Documents::new();
        docs.add("entry.json", &entry).expect("JSON");
        docs.add("other.json", &other).expect("JSON");
        let target = flowapi_ts::TypeScript::new("out.ts").with_sdk();
        let (program, _) = flowapi::program(&docs, &target);
        let (service, diags) = flowapi_sdk::read(&docs, &program.expect("no error"));
        let get = service.operations.first().expect("one operation");
        let names: Vec<&str> = get
            .security
            .iter()
            .flat_map(|r| r.schemes.iter().map(|(n, _)| n.as_str()))
            .collect();
        assert_eq!(names, ["Key"], "{version}");
        let key = service
            .schemes
            .iter()
            .find(|s| s.name == "Key")
            .expect("Key");
        assert!(
            matches!(&key.auth, flowapi_sdk::Auth::ApiKey { name, .. } if name == "X-Entry"),
            "{version}: {key:?}"
        );
        assert!(diags.all().is_empty(), "{version}: {:?}", diags.all());
    }
}

/// A requirement may name its scheme by the description's URI, which need not be spelled as the
/// description's path was given.
#[test]
fn a_requirement_names_the_description_in_another_spelling() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/security32.json");
    let text = std::fs::read_to_string(case).unwrap();
    assert!(text.contains("\"security32.json#/components/securitySchemes/cookieKey\""));
    assert_eq!(
        table("./security32.json", &text),
        table("security32.json", &text)
    );
}
