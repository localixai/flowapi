//! Kept outputs, built here under this workspace's own lints, as strict as a user's may be: types
//! named as the traits the output uses, names rustc wants otherwise, names in other
//! alphabets, and unions that a `discriminator` alone tells apart, read as it says.

// As they were printed: `print.rs` and `sdk.rs` hold them to their bytes.
#[rustfmt::skip]
#[path = "cases/pitfall-names.rs"]
#[expect(
    dead_code,
    unreachable_pub,
    clippy::upper_case_acronyms,
    reason = "the types are a program's to use and to show, and a name is the description's"
)]
mod names;

#[rustfmt::skip]
#[path = "cases/pitfall-reserved-words.rs"]
#[expect(
    dead_code,
    unreachable_pub,
    reason = "the types are a program's to use and to show"
)]
mod reserved_words;

#[rustfmt::skip]
#[path = "cases/pitfall-alphabets.rs"]
#[expect(
    dead_code,
    unreachable_pub,
    reason = "the types are a program's to use and to show"
)]
mod alphabets;

#[rustfmt::skip]
#[path = "cases/pitfall-discriminator.rs"]
#[expect(
    dead_code,
    unreachable_pub,
    reason = "the types are a program's to use and to show"
)]
mod pets;

/// `1.0` is an integer, and the description's own `from` is a string beside it.
#[test]
fn the_types_read_what_they_are_named_for() {
    let promise: Result<reserved_words::Promise, _> = serde_json::from_str("1.0");
    assert_eq!(promise.ok(), Some(reserved_words::Integer::from(1_i64)));
}

/// The `petType` names the member, by `mapping` first, then by the schema's name.
#[test]
fn a_discriminator_picks_the_member() {
    let read = |text: &str| serde_json::from_str::<pets::Pet>(text).ok();
    for (tag, want) in [
        ("cat", "Cat"),
        ("dog", "Dog"),
        ("puppy", "Dog"),
        // The mapping's word stands over the schema's own name.
        ("Cat", "Dog"),
        ("Dog", "Dog"),
        ("Lizard", "Lizard"),
        // No member's: tried in turn, as a type that accepts all its schema does (G3).
        ("gone", "Cat"),
        ("bird", "Cat"),
        ("fish", "Cat"),
    ] {
        let got = match read(&format!(r#"{{"name":"Rex","petType":"{tag}"}}"#)) {
            Some(pets::Pet::Cat(_)) => "Cat",
            Some(pets::Pet::Dog(_)) => "Dog",
            Some(pets::Pet::Lizard(_)) => "Lizard",
            None => "none",
        };
        assert_eq!(got, want, "{tag}");
    }
}

/// The discriminator does not change what the schema accepts, so a value that is not of the member
/// named is read as one it is of; the member named says what is wrong with a value of none.
#[test]
fn a_discriminator_refuses_nothing() {
    let read = serde_json::from_str::<pets::Pet>;
    let odd = read(r#"{"petType":"dog","barks":"loud"}"#);
    assert!(matches!(odd, Ok(pets::Pet::Cat(_))), "{odd:?}");
    let none = read(r#"{"petType":"dog","name":1}"#).map_err(|e| e.to_string());
    assert!(
        none.as_ref()
            .is_err_and(|e| e.contains("expected a string")),
        "{none:?}"
    );
    assert!(read("1").is_err());
}

/// Beside `null`, in a property with 3.2's `defaultMapping`, and beside properties of its own.
#[test]
fn a_discriminator_is_read_wherever_the_union_is() {
    let maybe = serde_json::from_str::<pets::MaybePet>;
    assert!(matches!(
        maybe(r#"{"petType":"Dog"}"#),
        Ok(pets::MaybePet::Dog(_))
    ));
    assert!(matches!(maybe("null"), Ok(pets::MaybePet::Null)));
    let guest = |tag: &str| {
        serde_json::from_str::<pets::Kennel>(&format!(r#"{{"guest":{{"petType":"{tag}"}}}}"#))
            .map(|k| k.guest)
    };
    assert!(matches!(guest("cat"), Ok(pets::KennelGuest::Cat(_))));
    assert!(matches!(guest("newt"), Ok(pets::KennelGuest::Dog(_))));
    assert!(matches!(
        serde_json::from_str(r#"{"petType":"Dog","tag":1}"#),
        Ok(pets::Boarder::Dog(_))
    ));
}

/// Rust takes an identifier by its normal form, and serde with it; the key is the description's own
/// characters all the same (here a Bengali vowel sign written as two).
#[test]
fn a_key_of_any_alphabet_is_read_and_written_as_it_is() {
    let text = "{\"\u{438}\u{43c}\u{44f}\":\"a\",\"\u{995}\u{9c7}\u{9be}\":\"b\"}";
    let read = serde_json::from_str::<alphabets::ПолучитьПитомцевResponses200Content>(
        &format!("{{\"application/json\":{text}}}"),
    );
    let pet = read.map(|r| r.application_json);
    assert!(pet.as_ref().is_ok_and(|p| p.extra.is_empty()), "{pet:?}");
    assert_eq!(
        pet.ok()
            .and_then(|p| serde_json::to_string(&p).ok())
            .as_deref(),
        Some(text)
    );
}
