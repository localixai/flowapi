//! The third module's answer, called natively: `rpc` gives the module `flowapi-rpc-ts` prints (its
//! kept files for the mini case), and a request that cannot be read is one error.

use flowapi_wasm_rpc::rpc;

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn document(uri: &str, text: &str) -> String {
    format!("{{\"uri\":{},\"text\":{}}}", quoted(uri), quoted(text))
}

/// The protocol and its extension, named by `layers`, give the module `flowapi-rpc-ts` prints for
/// them and no diagnostic; a layer that names no document, or no request at all, is one error.
#[test]
fn rpc_gives_the_module_of_a_protocol() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../flowapi-rpc-ts/tests");
    let read = |p: &str| std::fs::read_to_string(format!("{dir}/{p}")).unwrap_or_default();
    let documents = [
        document("mini/base.json", &read("cases/mini/base.json")),
        document("mini/ext.json", &read("cases/mini/ext.json")),
    ]
    .join(",");
    let request =
        format!(r#"{{"documents":[{documents}],"layers":["mini/base.json","mini/ext.json"]}}"#);
    let answer = rpc(request.as_bytes());
    for file in ["protocol.ts", "decoders.ts", "index.ts"] {
        let kept = format!(
            "{{\"path\":\"{file}\",\"text\":{}}}",
            quoted(&read(&format!("out/mini/{file}")))
        );
        assert!(answer.contains(&kept), "{file}: {answer}");
    }
    assert!(answer.ends_with(",\"diagnostics\":[]}"), "{answer}");
    let stray = format!(r#"{{"documents":[{documents}],"layers":["other.json"]}}"#);
    let stray = rpc(stray.as_bytes());
    assert!(
        stray.contains("`other.json`, is none of the documents"),
        "{stray}"
    );
    for bad in ["", "{}", r#"{"documents":[]}"#] {
        let answer = rpc(bad.as_bytes());
        assert!(
            answer.starts_with("{\"files\":[],\"diagnostics\":[{\"severity\":\"error\",\"code\":\"flowapi.request\""),
            "{bad}: {answer}"
        );
    }
}
