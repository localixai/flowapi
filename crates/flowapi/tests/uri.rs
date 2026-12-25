//! RFC 3986 §5.4's examples, against the base it gives.

use flowapi::uri::{decoded, name, resolve};

const BASE: &str = "http://a/b/c/d;p?q";

#[test]
fn normal_examples() {
    for (reference, expected) in [
        ("g:h", "g:h"),
        ("g", "http://a/b/c/g"),
        ("./g", "http://a/b/c/g"),
        ("g/", "http://a/b/c/g/"),
        ("/g", "http://a/g"),
        ("//g", "http://g"),
        ("?y", "http://a/b/c/d;p?y"),
        ("g?y", "http://a/b/c/g?y"),
        ("#s", "http://a/b/c/d;p?q#s"),
        ("g#s", "http://a/b/c/g#s"),
        ("g?y#s", "http://a/b/c/g?y#s"),
        (";x", "http://a/b/c/;x"),
        ("g;x", "http://a/b/c/g;x"),
        ("", "http://a/b/c/d;p?q"),
        (".", "http://a/b/c/"),
        ("./", "http://a/b/c/"),
        ("..", "http://a/b/"),
        ("../", "http://a/b/"),
        ("../g", "http://a/b/g"),
        ("../..", "http://a/"),
        ("../../", "http://a/"),
        ("../../g", "http://a/g"),
    ] {
        assert_eq!(resolve(BASE, reference), expected, "{reference}");
    }
}

#[test]
fn abnormal_examples() {
    for (reference, expected) in [
        ("../../../g", "http://a/g"),
        ("/./g", "http://a/g"),
        ("/../g", "http://a/g"),
        ("g.", "http://a/b/c/g."),
        ("..g", "http://a/b/c/..g"),
        ("./../g", "http://a/b/g"),
        ("g/./h", "http://a/b/c/g/h"),
        ("g/../h", "http://a/b/c/h"),
        ("g;x=1/../y", "http://a/b/c/y"),
    ] {
        assert_eq!(resolve(BASE, reference), expected, "{reference}");
    }
}

#[test]
fn urns_and_bare_names() {
    assert_eq!(resolve("urn:example:root", "#foo"), "urn:example:root#foo");
    assert_eq!(resolve("schema.json", "other.json#/a"), "other.json#/a");
    assert_eq!(resolve("dir/schema.json", "other.json"), "dir/other.json");
}

/// RFC 3986's algorithm is for an absolute base: against a relative one, a `..` with no name to
/// cancel is kept, as in the path of a file above the current folder.
#[test]
fn a_relative_path_climbs() {
    for (base, reference, expected) in [
        ("../specs/a.yaml", "b.yaml", "../specs/b.yaml"),
        ("../specs/a.yaml", "../c/b.yaml#/x", "../c/b.yaml#/x"),
        ("../a.yaml", "../../b.yaml", "../../../b.yaml"),
        ("a.yaml", "../c/b.yaml", "../c/b.yaml"),
        ("a.yaml", "..", "../"),
        ("dir/a.yaml", "../b.yaml", "b.yaml"),
        ("/a.yaml", "../b.yaml", "/b.yaml"),
    ] {
        assert_eq!(resolve(base, reference), expected, "{base} {reference}");
    }
}

/// An empty segment of a path is no folder, so a `..` cancels the name before it; in a URI with a
/// scheme it is a segment like any other (RFC 3986 §3.3).
#[test]
fn a_doubled_slash_in_a_path_is_one() {
    for (base, reference, expected) in [
        ("specs//a.yaml", "b.yaml", "specs/b.yaml"),
        ("specs//a.yaml", "../c/b.yaml#/x", "c/b.yaml#/x"),
        (".//a.yaml", "b.yaml", "b.yaml"),
        ("..//a.yaml", "../b.yaml", "../../b.yaml"),
        ("//specs/a.yaml", "../b.yaml", "/b.yaml"),
        ("a.yaml", "c//", "c/"),
        ("http://a/b//c", "d", "http://a/b//d"),
        ("http://a/b//c", "../d", "http://a/b/d"),
    ] {
        assert_eq!(resolve(base, reference), expected, "{base} {reference}");
    }
}

#[test]
fn a_document_has_one_name_however_it_is_written() {
    for (uri, expected) in [
        ("./api.yaml", "api.yaml"),
        ("specs/../api.yaml#/a", "api.yaml"),
        (".././specs/a%20b.yaml", "../specs/a b.yaml"),
        ("a/%2E%2E/b.yaml", "b.yaml"),
        ("http://a/b/../c", "http://a/c"),
        ("a..yaml", "a..yaml"),
        ("specs//api.yaml", "specs/api.yaml"),
        (".//api.yaml", "api.yaml"),
        ("specs/..//api.yaml", "api.yaml"),
        ("//specs//api.yaml", "/specs/api.yaml"),
        ("http://a//b", "http://a//b"),
        ("urn:example:root", "urn:example:root"),
    ] {
        assert_eq!(name(uri), expected, "{uri}");
    }
}

#[test]
fn an_escape_that_is_not_two_hex_digits_is_kept() {
    for (uri, expected) in [
        ("a%20b", "a b"),
        ("100%", "100%"),
        ("a%zz%20b", "a%zz b"),
        ("a%+f", "a%+f"),
        ("a%20%ff", "a%20%ff"),
    ] {
        assert_eq!(decoded(uri), expected, "{uri}");
    }
}
