//! Oracle O5d. O5's random schemas from its fixed seed, flowschema's verdict on each random value
//! against the decoder flowapi-decode prints for the schema, all decoded under Node in one run. A
//! value flowschema accepts and the decoder refuses, or the other way round, is a failure. Schemas
//! whose keywords flowschema does not check, or the decoders do not check yet, are left out and
//! counted.
//!
//! `cargo run --release` (a heavy run) writes `conformance/results/props-decode.md`;
//! `cargo run --release -- <seed> [schemas]` another sample, written under `out/`.

#[path = "../../props/src/random.rs"]
mod random;

use std::fmt::Write as _;
use std::path::Path;

const SCHEMAS: usize = 600;
const VALUES: usize = 12;

fn main() -> std::process::ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("../out/props-decode");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("out/");
    std::fs::write(out.join("package.json"), "{ \"type\": \"module\" }\n").expect("written");
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse::<u64>().ok());
    let count = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(SCHEMAS);
    let mut r = random::Rng(seed.unwrap_or(0x5eed_f10a_0001));
    let mut files = Vec::new();
    let mut cases: Vec<(String, Vec<(bool, String)>, String)> = Vec::new();
    let (mut unchecked, mut scope) = (0, 0);
    for n in 0..count {
        let schema = random::schema(&mut r, 4);
        let checked = flowschema::Schema::new(&schema);
        if !checked.unchecked().is_empty() {
            unchecked += 1;
            continue;
        }
        let text = schema.to_string();
        let mut docs = flowapi::Documents::new();
        docs.add("https://example.com/root.json", &text)
            .expect("JSON");
        let (named, _, _) = flowapi::spec::roots(&docs);
        let roots: Vec<flowapi_decode::Root> = named
            .into_iter()
            .map(|(name, schema)| flowapi_decode::Root {
                name,
                ty: None,
                schema,
            })
            .collect();
        let (module, diags) = flowapi_decode::schemas(&docs, &roots, "./types.js");
        let Some(mut module) = module else {
            // Only a keyword the decoders do not check yet leaves a schema out; anything else
            // that stops generation is a failure below, as a schema with no verdicts.
            if diags.all().iter().any(|d| d.code == "decode.keyword") {
                scope += 1;
            } else {
                cases.push((
                    format!("s{n}.ts"),
                    vec![(true, String::from("(none)"))],
                    text,
                ));
            }
            continue;
        };
        let values: Vec<serde_json::Value> = (0..VALUES)
            .map(|_| random::value(&mut r, 4, &schema))
            .collect();
        let verdicts = values
            .iter()
            .map(|v| (checked.matches(v), v.to_string()))
            .collect();
        let json = serde_json::to_string(&values).expect("JSON");
        let literal = serde_json::to_string(&json).expect("JSON");
        let _ = writeln!(
            module,
            "\nexport const cases: unknown[] = JSON.parse({literal})"
        );
        let file = format!("s{n}.ts");
        std::fs::write(out.join(&file), module).expect("written");
        files.push(file.clone());
        cases.push((file, verdicts, text));
    }
    let run = std::process::Command::new("node")
        .arg(root.join("../suite-decode/src/run.mjs"))
        .arg(&out)
        .args(&files)
        .output()
        .expect("node runs");
    let decoded: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap_or_default();
    let (mut agree, mut total) = (0, 0);
    let mut failures = String::new();
    for (file, verdicts, schema) in &cases {
        let list = decoded.get(file).and_then(serde_json::Value::as_array);
        for (i, (valid, value)) in verdicts.iter().enumerate() {
            total += 1;
            let got = list.and_then(|l| l.get(i));
            let accepted = got.and_then(serde_json::Value::as_bool) == Some(true);
            let refused = got.is_some_and(serde_json::Value::is_string);
            if (accepted && *valid) || (refused && !*valid) {
                agree += 1;
            } else {
                let got = got.map_or_else(|| String::from("no verdict"), ToString::to_string);
                let _ = writeln!(
                    failures,
                    "- `{schema}` on `{value}`: flowschema {valid}, decoder {got}"
                );
            }
        }
    }
    let report = format!(
        "# O5d: random schemas, flowschema against flowapi's decoders\n\nWritten by `cd conformance/props-decode && cargo run --release`; do not edit. {count} schemas from O5's seed ({unchecked} left out: a keyword flowschema does not check; {scope}: one the decoders do not check yet), {VALUES} values each.\n\n| Values | Agree |\n| ---: | ---: |\n| {total} | {agree} |\n\n## Failures\n\n{}\n",
        if failures.is_empty() {
            "None."
        } else {
            failures.as_str()
        }
    );
    let path = match seed {
        None => root.join("../results/props-decode.md"),
        Some(n) => out.join(format!("props-decode-{n}.md")),
    };
    std::fs::write(path, &report).expect("results");
    println!("values {total}, agree {agree}; left out {unchecked} + {scope}");
    if agree == total {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
