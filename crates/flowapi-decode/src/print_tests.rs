//! Which functions a module prints: only those its exported decoders reach.

use super::Printer;
use crate::compile::compile;
use crate::reduce::reduce;
use crate::tolerance::Rules;
use flowapi::Documents;

/// A recursive pair under one schema, never exported, and a flat schema that is: the pair's
/// functions call each other, and its owner calls them, yet nothing exported reaches any of them.
#[test]
fn a_function_nothing_exported_reaches_is_not_printed_nor_what_it_calls() {
    let pair = r##"{"$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object",
      "properties": {"a": {"$ref": "#/$defs/even"}},
      "$defs": {
        "even": {"type": "object", "properties": {"next": {"$ref": "#/$defs/odd"}}},
        "odd": {"type": "object", "properties": {"next": {"$ref": "#/$defs/even"}}, "required": ["next"]}
      }}"##;
    let flat = r#"{"$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object",
      "properties": {"x": {"type": "object", "properties": {"y": {"type": "string"}}, "required": ["y"]}}}"#;
    let mut docs = Documents::new();
    assert!(docs.add("https://example.com/pair.json", pair).is_ok());
    assert!(docs.add("https://example.com/flat.json", flat).is_ok());
    let (_, all, _) = flowapi::spec::roots(&docs);
    let index = flowapi::spec::index(&docs, &all);
    let roots: Vec<_> = all
        .into_iter()
        .zip(["Pair", "Flat"])
        .map(|(r, name)| (name.to_owned(), r))
        .collect();
    let (compiled, diags) = compile(&docs, &index, &Rules::default(), &roots);
    assert!(!diags.has_errors());
    let compiled = reduce(compiled);
    let mut printer = Printer::new(&compiled);
    let flat_root = compiled
        .roots
        .iter()
        .find(|(n, _)| n == "Flat")
        .map(|&(_, id)| id);
    let Some(flat_root) = flat_root else {
        panic!("the flat schema is compiled")
    };
    assert_eq!(printer.callee(flat_root), "Flat$");
    let out = printer.functions();
    assert!(out.contains("function Flat$("), "{out}");
    assert!(!out.contains("function Pair"), "{out}");
}
