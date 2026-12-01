//! Oracle O3d: every group of the JSON-Schema-Test-Suite that applies to 2020-12 compiled into a
//! decoder by flowapi-decode, every case's data decoded under Node in one run, and the decoder's
//! verdict held to the case's `valid` both ways: a valid case refused or an invalid case accepted
//! is a failure, and there is no list of exceptions. A group whose schema uses a keyword the
//! decoders do not check yet (or a meta-schema they do not read) is out of scope, counted and
//! named by the generator's own error; any other error generating it is a failure.
//!
//! `cargo run --release` runs the whole suite (a heavy run) and writes
//! `conformance/results/suite-decode.md`; `cargo run -- <keyword file>…` runs those files only and
//! writes nothing.

#[path = "../../suite/src/load.rs"]
#[allow(dead_code, reason = "the loader is O3's, shared as it is")]
mod load;

use load::{Admission, Group};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// What generating a group gave.
enum Made {
    Written(String),
    Scope(String),
    Error(String),
}

/// One keyword file's counts.
#[derive(Default)]
struct Counts {
    groups: usize,
    run: usize,
    scope: Vec<String>,
    cases: usize,
    agree: usize,
    failures: Vec<String>,
}

fn main() -> std::process::ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let only: Vec<String> = std::env::args().skip(1).collect();
    let suite = load::suite(&root.join("suites/json-schema-test-suite/tests"));
    let out = root.join("out/suite-decode");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("the output folder");
    std::fs::write(out.join("package.json"), "{ \"type\": \"module\" }\n").expect("written");
    let mut made: Vec<(String, &Group, Made)> = Vec::new();
    for f in suite
        .iter()
        .filter(|f| only.is_empty() || only.contains(&f.name))
    {
        for g in f.groups.iter().filter(|g| g.admission == Admission::Run) {
            made.push((f.name.clone(), g, make(&f.name, g, &out)));
        }
    }
    let files: Vec<String> = made
        .iter()
        .filter_map(|(_, _, m)| match m {
            Made::Written(file) => Some(file.clone()),
            Made::Scope(_) | Made::Error(_) => None,
        })
        .collect();
    let run = std::process::Command::new("node")
        .arg(root.join("suite-decode/src/run.mjs"))
        .arg(&out)
        .args(&files)
        .output()
        .expect("node runs");
    let verdicts: serde_json::Value =
        serde_json::from_slice(&run.stdout).unwrap_or(serde_json::Value::Null);
    let counts = count(&made, &verdicts);
    let report = report(&counts);
    print!("{report}");
    if only.is_empty() {
        std::fs::write(root.join("results/suite-decode.md"), &report).expect("the results");
    }
    let failed = counts.values().any(|c| !c.failures.is_empty());
    if failed {
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}

/// The group's decoders and its cases as one module.
fn make(file: &str, g: &Group, out: &Path) -> Made {
    let uri = format!(
        "https://json-schema.org/flowapi-suite/{file}/{}.json",
        g.index
    );
    let mut texts = vec![(uri, pretty(&g.schema))];
    texts.extend(g.external.iter().map(|(u, s)| (u.clone(), pretty(s))));
    let mut docs = flowapi::Documents::new();
    for (u, text) in &texts {
        if let Err(d) = docs.add(u.clone(), text) {
            return Made::Error(format!("{d} (document {u})"));
        }
    }
    let (named, _, _) = flowapi::spec::roots(&docs);
    let roots: Vec<flowapi_decode::Root> = named
        .into_iter()
        .map(|(name, schema)| flowapi_decode::Root {
            name,
            ty: None,
            schema,
        })
        .collect();
    let (text, diags) = flowapi_decode::schemas(&docs, &roots, "./types.js");
    let errors: Vec<&flowapi::Diagnostic> = diags
        .all()
        .iter()
        .filter(|d| d.severity == flowapi::Severity::Error)
        .collect();
    let scope = |d: &&flowapi::Diagnostic| d.code == "decode.keyword" || d.code == "decode.dialect";
    if !errors.is_empty() {
        let message: Vec<String> = errors
            .iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect();
        return if errors.iter().all(scope) {
            Made::Scope(message.join("; "))
        } else {
            Made::Error(message.join("; "))
        };
    }
    let Some(mut text) = text else {
        return Made::Error(String::from("no output and no error"));
    };
    let data: Vec<&serde_json::Value> = g.cases.iter().map(|c| &c.data).collect();
    let json = serde_json::to_string(&data).expect("the cases print as JSON");
    let literal = serde_json::to_string(&json).expect("a string prints as JSON");
    let _ = writeln!(
        text,
        "\nexport const cases: unknown[] = JSON.parse({literal})"
    );
    let name = format!("{file}-{}.ts", g.index);
    std::fs::write(out.join(&name), text).expect("the module");
    Made::Written(name)
}

fn pretty(v: &serde_json::Value) -> String {
    serde_json::to_string_pretty(v).expect("a schema prints as JSON")
}

/// Each file's counts: every case of a group written held to its `valid`.
fn count(
    made: &[(String, &Group, Made)],
    verdicts: &serde_json::Value,
) -> BTreeMap<String, Counts> {
    let mut by_file: BTreeMap<String, Counts> = BTreeMap::new();
    for (file, g, m) in made {
        let c = by_file.entry(file.clone()).or_default();
        c.groups += 1;
        let name = match m {
            Made::Scope(why) => {
                c.scope
                    .push(format!("{} ({}): {why}", g.index, g.description));
                continue;
            }
            Made::Error(why) => {
                c.failures.push(format!(
                    "{} ({}): generation: {why}",
                    g.index, g.description
                ));
                continue;
            }
            Made::Written(name) => name,
        };
        c.run += 1;
        let Some(list) = verdicts.get(name).and_then(serde_json::Value::as_array) else {
            let why = verdicts
                .get(name)
                .map_or_else(|| String::from("no verdict"), ToString::to_string);
            c.failures
                .push(format!("{} ({}): {why}", g.index, g.description));
            continue;
        };
        for (case, verdict) in g.cases.iter().zip(list) {
            c.cases += 1;
            let accepted = verdict.as_bool() == Some(true);
            if accepted == case.valid {
                c.agree += 1;
                continue;
            }
            let what = if case.valid {
                "valid, refused"
            } else {
                "invalid, accepted"
            };
            c.failures.push(format!(
                "{} ({}) / {}: {what}: `{}` {verdict}",
                g.index, g.description, case.description, case.data
            ));
        }
    }
    by_file
}

fn report(counts: &BTreeMap<String, Counts>) -> String {
    let mut out = String::from(
        "# O3d: the JSON-Schema-Test-Suite through flowapi's decoders\n\nWritten by `cd conformance/suite-decode && cargo run --release`; do not edit. A decoder's verdict on every case of a group in scope equals the case's `valid`, both ways.\n\n| File | Groups | Run | Out of scope | Cases | Agree | Failures |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );
    let mut total = Counts::default();
    for (name, c) in counts {
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {} | {} |",
            c.groups,
            c.run,
            c.scope.len(),
            c.cases,
            c.agree,
            c.failures.len()
        );
        total.groups += c.groups;
        total.run += c.run;
        total.cases += c.cases;
        total.agree += c.agree;
        total
            .scope
            .extend(c.scope.iter().map(|s| format!("{name} {s}")));
        total
            .failures
            .extend(c.failures.iter().map(|s| format!("{name} {s}")));
    }
    let _ = writeln!(
        out,
        "| **all** | {} | {} | {} | {} | {} | {} |\n\n## Out of scope\n",
        total.groups,
        total.run,
        total.scope.len(),
        total.cases,
        total.agree,
        total.failures.len()
    );
    for s in &total.scope {
        let _ = writeln!(out, "- {s}");
    }
    out.push_str("\n## Failures\n\n");
    if total.failures.is_empty() {
        out.push_str("None.\n");
    }
    for s in &total.failures {
        let _ = writeln!(out, "- {s}");
    }
    out
}
