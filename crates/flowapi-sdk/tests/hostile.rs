//! Text of a description that is written to be read as code: the name of an HTTP scheme, a 3.2
//! method, a path. Only what is printed is looked at; nothing printed is run.
#![expect(
    clippy::expect_used,
    reason = "a description that is not JSON fails the test by panicking"
)]

use flowapi::Documents;
use flowapi_sdk::Input;
use serde_json::json;
use std::borrow::Cow;
use std::fmt::Write as _;

const CONFIG: &str = "version: 1\nspec: spec.json\npackage: { name: a-sdk, client: Client, license: Apache-2.0 }\n\
    environments: { production: \"https://a.example\", default: production, env_var: A_URL }\n\
    auth: { Key: { env_var: A_KEY } }\nresources:\n  a:\n    methods:\n      get: getA\n";

/// The repository's files, by path, and what was found.
fn repository(spec: &str, config: &str) -> (Vec<(String, String)>, String) {
    let mut docs = Documents::new();
    docs.add("spec.json", spec).expect("JSON");
    let yaml = flowapi_yaml::Text::read("flowapi-sdk.yml", Cow::Borrowed(config)).expect("YAML");
    let target = flowapi_ts::TypeScript::new("src/api.ts").with_sdk();
    let (program, core) = flowapi::program(&docs, &target);
    let program = program.expect("no error");
    let input = Input {
        config: yaml.json(),
        config_bytes: config.as_bytes(),
        spec_bytes: spec.as_bytes(),
    };
    let repo = flowapi_sdk::repo_files(&docs, &program, &input, None);
    let mut found = flowapi_sdk::issues_text(&repo.issues, "flowapi-sdk.yml", &|o| yaml.place(o));
    for d in core.all().iter().chain(repo.diagnostics.all()) {
        let _ = writeln!(found, "{d}");
    }
    let files = repo.files.into_iter().map(|f| (f.path, f.text)).collect();
    (files, found)
}

fn text<'f>(files: &'f [(String, String)], path: &str) -> &'f str {
    files
        .iter()
        .find(|(p, _)| p == path)
        .map(|(_, t)| t.as_str())
        .expect(path)
}

fn with_scheme(scheme: &str) -> String {
    json!({
        "openapi": "3.1.0",
        "info": { "title": "A", "version": "1" },
        "paths": { "/a": { "get": {
            "operationId": "getA",
            "security": [{ "Key": [] }],
            "responses": { "204": { "description": "none" } }
        } } },
        "components": { "securitySchemes": { "Key": { "type": "http", "scheme": scheme } } }
    })
    .to_string()
}

/// A scheme is a token (RFC 9110, 11.1): any other is left out, with a warning, and none of it is
/// printed; one the config declares is an error.
#[test]
fn a_scheme_that_is_no_token_is_left_out() {
    let scheme = "x')\n})\nplanted()\ntest('y', () => {\n  ('";
    let (files, found) = repository(
        &with_scheme(scheme),
        &CONFIG.replace("auth: { Key: { env_var: A_KEY } }\n", ""),
    );
    assert!(found.contains("security.scheme.token"), "{found}");
    for (path, text) in &files {
        // The description itself is kept beside the client as it was given.
        if path != "spec.json" {
            assert!(!text.contains("planted()"), "{path}:\n{text}");
        }
    }
    let declared = CONFIG.replace(
        "Key: { env_var: A_KEY }",
        "Mine: { type: http, scheme: \"x') planted() ('\", env_var: A_KEY }",
    );
    let (files, found) = repository(&with_scheme("bearer"), &declared);
    assert!(found.contains("error[config.auth.scheme]"), "{found}");
    assert!(files.is_empty(), "an error prints nothing");
}

/// A token may hold a quote: the generated test holds the whole of it in a string.
#[test]
fn a_scheme_with_a_quote_stays_in_its_string() {
    let (files, _) = repository(&with_scheme("x'+planted+'"), CONFIG);
    let test = text(&files, "tests/auth.test.mjs");
    let want = r#"assert.equal(r.headers.authorization, "x'+planted+' test-credential")"#;
    assert!(test.contains(want), "{test}");
}

/// A method is a token (RFC 9110, 9.1), so none closes the comment it is printed in.
#[test]
fn a_method_that_is_no_token_is_left_out() {
    let method = "X*/ static { planted() } /*";
    let operation =
        |id: &str| json!({ "operationId": id, "responses": { "204": { "description": "none" } } });
    let spec = json!({
        "openapi": "3.2.0",
        "info": { "title": "A", "version": "1" },
        "paths": { "/a": {
            "get": operation("getA"),
            "additionalOperations": { method: operation("planted"), "PURGE": operation("purgeA") }
        } }
    })
    .to_string();
    let config = CONFIG.replace("auth: { Key: { env_var: A_KEY } }\n", "security: []\n")
        + "      purge: purgeA\n";
    let (files, found) = repository(&spec, &config);
    assert!(found.contains("operation.token"), "{found}");
    let class = text(&files, "src/resources/a.ts");
    assert!(class.contains("`PURGE /a`"), "{class}");
    for (path, text) in &files {
        if path != "spec.json" {
            assert!(!text.contains("planted"), "{path}:\n{text}");
        }
    }
}

/// A draft names an operation's route in a YAML comment: a line break in the path ends no comment.
#[test]
fn a_route_stays_on_the_comments_line() {
    let spec = |path: &str| {
        json!({
            "openapi": "3.1.0",
            "info": { "title": "A", "version": "1" },
            "paths": { path: { "get": {
                "operationId": "getA", "responses": { "204": { "description": "none" } }
            } } }
        })
        .to_string()
    };
    for end in ["\n", "\r", "\u{85}", "\u{2028}"] {
        let path = format!("/a{end}injected: yes");
        let mut docs = Documents::new();
        let text = spec(&path);
        docs.add("spec.json", &text).expect("JSON");
        let draft = flowapi_sdk::draft(&docs, "spec.json").expect("a description");
        assert!(
            draft.contains("  # GET /a injected: yes\n"),
            "{end:?}:\n{draft}"
        );
    }
}
