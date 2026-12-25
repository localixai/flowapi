//! Text of a description that is written to be read as Rust: a route that leaves its comment, and
//! code blocks rustdoc would run as tests of the crate that holds the types.
#![expect(
    clippy::expect_used,
    reason = "a description that is not JSON fails the test by panicking"
)]

use flowapi::Documents;

fn sdk(path: &str) -> String {
    // `{:?}` writes a line break as JSON does.
    let spec = format!(
        r#"{{"openapi": "3.1.0", "info": {{"title": "A", "version": "1"}}, "paths": {{{path:?}: {{"get": {{
            "operationId": "getA", "responses": {{"204": {{"description": "none"}}}}}}}}}}}}"#
    );
    let mut docs = Documents::new();
    docs.add("a.json", &spec).expect("JSON");
    let (output, _) = flowapi::generate(&docs, &flowapi_rust::Rust::new("a.rs").with_sdk());
    output
        .expect("no error")
        .files
        .into_iter()
        .map(|f| f.text)
        .collect()
}

#[test]
fn a_route_stays_in_its_comment() {
    let broken = sdk("/a\npub fn planted() {}\n//");
    assert!(
        broken.contains("\n/// `GET /a pub fn planted() {} //`: the request"),
        "{broken}"
    );
    // The same but for the path sent, a string literal.
    assert_eq!(
        broken.replace("/a\\npub fn planted() {}\\n//", "PATH"),
        sdk("/a pub fn planted() {} //").replace("/a pub fn planted() {} //\")", "PATH\")"),
    );
}

fn doc(text: &str) -> String {
    let mut out = String::new();
    flowapi_rust::text::doc(&mut out, "", text);
    out
}

/// Each code block is marked `text` alone, the one mark rustdoc runs nothing under, wherever the
/// block stands and however it is fenced; and what follows its end is no code.
#[test]
fn no_code_block_is_a_doctest() {
    for (text, want) in [
        ("```\na\n```", "```text\na\n```"),
        ("```rust\na\n```\nb", "```text\na\n```\nb"),
        ("```should_panic\na\n```", "```text\na\n```"),
        ("```text,rust\na\n```", "```text\na\n```"),
        // A longer fence holds a shorter one; a tilde's holds a backtick's.
        ("````\n```\na\n````", "````text\n```\na\n````"),
        ("~~~\n```\na\n~~~~", "~~~text\n```\na\n~~~"),
        ("```\n~~~\n``` a\n```", "```text\n~~~\n``` a\n```"),
        // In a quote and in a list item; a line that has lost its marker is still in the block.
        (
            "> ```\n> a\n>\n> b\n> ```\nc",
            "> ```text\n> a\n>\n> b\n> ```\nc",
        ),
        ("> ```\na\n> ```\nc", "> ```text\n> a\n> ```\nc"),
        ("- ```rust\n    a\n  ```\nb", "- ```text\n    a\n  ```\nb"),
        ("- ```\na\n```\nb", "- ```text\n  a\n  ```\nb"),
        ("12) > ~~~\n    > a", "12) > ~~~text\n    > a\n    > ~~~"),
        // A task's: whether a block may stand after its box is not the same in every rustdoc.
        (
            "- [ ] ```rust\n  a\n  ```\n- [x] b",
            "- \\[ ]\n  ```text\n  a\n  ```\n- [x] b",
        ),
        ("1. [X] ~~~\na", "1. \\[x]\n   ~~~text\n   a\n   ~~~"),
        (
            "a\n> - [\t]\t```\n> b",
            "a\n\n> - \\[ ]\n>   ```text\n>   b\n>   ```",
        ),
        ("- [ ]     a", "- [ ] a"),
        ("- [ ] -      a", "- \\[ ] -      a"),
        ("- [ ] > ```\na", "- \\[ ] > ```\n  a"),
        ("- [ ]\n```\na", "- [ ]\n```text\na\n```"),
        // Not a task's: no space after it, another letter, or in no item.
        ("- [ ]```\na", "- [ ]```\n  a"),
        ("- [y] ```\na", "- [y] ```\n  a"),
        ("[ ] ```\na", "[ ] ```\na"),
        // A list item cannot open in every paragraph's middle: a line of its own.
        ("a\n2. ```\nb\n```\nc", "a\n\n2. ```text\n   b\n   ```\nc"),
        // A mark that is inline code opens nothing.
        ("```a` b\n```\nc\n```\nd", "```a` b\n```text\nc\n```\nd"),
        // Code by its indent alone, after a marker.
        ("-      a", "- a"),
        (">\ta", "> a"),
        ("10.  # a\nb", "10. # a\n    b"),
        ("> -      a", "> - a"),
        // A footnote holds a block as an item does.
        ("[^1]: ```\na", "\\[^1]: ```\na"),
        ("> [^1]:      a", "> \\[^1]:      a"),
        ("[^1]: a", "[^1]: a"),
        // HTML hides a fence: one that ends at an empty line is ended, after any other none opens.
        ("<div>\n```\n\n```\na", "<div>\n\n```text\n\n```\na"),
        ("<!--\n```\n-->\n```\na", "<!--\n\\```\n-->\n\\```\na"),
        (
            "<PRE>\n- ~~~\n</PRE>\n~~~\na",
            "<PRE>\n- \\~~~\n</PRE>\n\\~~~\na",
        ),
        ("<!--\n123456789. -->\na", "<!--\n123456789. -->\na"),
        // One that ends on the line it opens on hides none after that line.
        (
            "<!-- a -->\nb\n```json\nc\n```",
            "<!-- a -->\nb\n```text\nc\n```",
        ),
        ("- <pre>a</pre>\n~~~\nb", "- <pre>a</pre>\n~~~text\nb\n~~~"),
        ("<div>\n<?a?>\n```\nb", "<div>\n<?a?>\n\n```text\nb\n```"),
        // Its end is of its own name and in lower case, as rustdoc looks for it.
        ("<PRE>a</PRE>\n```\nb", "<PRE>a</PRE>\n\\```\nb"),
        ("<pre>a</style>\n```\nb", "<pre>a</style>\n\\```\nb"),
        ("<![CDATA[a>\n```\nb", "<![CDATA[a>\n\\```\nb"),
        // A longer name is another tag's.
        (
            "<prefix>-id is a key.\n```\na",
            "<prefix>-id is a key.\n\n```text\na\n```",
        ),
        // Left open, it is closed as it was opened.
        ("~~~~\na", "~~~~text\na\n~~~~"),
    ] {
        let want: String = want
            .lines()
            .map(|l| format!("/// {l}").trim_end().to_owned() + "\n")
            .collect();
        assert_eq!(doc(text), want, "{text:?}");
    }
}
