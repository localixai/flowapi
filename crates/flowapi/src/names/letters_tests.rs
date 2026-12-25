//! The tables against what the standard library knows of letters, and the words made of them.

use super::{camel, continues, lower, silent, starts, upper};

#[test]
fn every_letter_is_one_to_the_standard_library() {
    // Two Mongolian marks are letters to `XID_Start` alone.
    let odd: Vec<char> = (char::MIN..=char::MAX)
        .filter(|&c| starts(c) && !c.is_alphabetic() || starts(c) && !continues(c))
        .collect();
    assert_eq!(odd, []);
    assert!((char::MIN..=char::MAX).all(|c| !(silent(c) && continues(c))));
}

#[test]
fn ascii_is_as_it_was() {
    for c in char::MIN..='\u{7F}' {
        assert_eq!(starts(c), c.is_ascii_alphabetic());
        assert_eq!(continues(c), c.is_ascii_alphanumeric());
    }
}

#[test]
fn signs_and_connectors_are_no_letters() {
    for c in
        "\u{A0}\u{B2}\u{B7}\u{387}\u{203F}\u{2116}\u{2460}\u{24B6}\u{3000}\u{FF3F}\u{1F600}".chars()
    {
        assert!(!continues(c), "{c:?}");
    }
}

#[test]
fn words_of_any_alphabet() {
    for (text, want) in [
        ("pet owner", "PetOwner"),
        // Cyrillic: "pet's owner".
        (
            "\u{434}\u{43E}\u{43C} \u{43A}\u{43E}\u{442}\u{430}",
            "\u{414}\u{43E}\u{43C}\u{41A}\u{43E}\u{442}\u{430}",
        ),
        // An accent apart is dropped and parts no word.
        ("cafe\u{301}s", "Cafes"),
        ("caf\u{E9}s", "Caf\u{E9}s"),
        // Devanagari: the sign that joins two letters stays in the word.
        ("\u{915}\u{94D}\u{937}", "\u{915}\u{94D}\u{937}"),
        ("\u{FF29}\u{FF24}", "ID"),
        ("\u{1F600}", ""),
    ] {
        assert_eq!(camel(text), want);
    }
}

/// Each capital is the standard library's; what is left as it is has none of one letter, or is of
/// an alphabet or a use outside the common ones.
#[test]
fn capitals_are_the_standard_librarys() {
    for c in (char::MIN..=char::MAX).filter(|&c| upper(c) != c) {
        assert_eq!(c.to_uppercase().collect::<Vec<_>>(), [upper(c)], "{c:?}");
        assert!(starts(upper(c)), "{c:?}");
    }
    let missed: String = ('\u{E0}'..='\u{17E}')
        .chain('\u{3AC}'..='\u{3CE}')
        .chain('\u{430}'..='\u{52F}')
        .chain('\u{561}'..='\u{586}')
        .chain('\u{1E00}'..='\u{1EFF}')
        .filter(|&c| upper(c) == c && c.to_uppercase().next() != Some(c))
        .collect();
    assert_eq!(
        missed,
        "\u{FF}\u{131}\u{149}\u{3B0}\u{3C2}\u{4CF}\u{1E96}\u{1E97}\u{1E98}\u{1E99}\u{1E9A}\u{1E9B}"
    );
}

#[test]
fn a_letter_with_no_capital_of_its_own_stays() {
    for c in ['\u{DF}', '\u{10D0}', '\u{5BA0}'] {
        assert_eq!(upper(c), c);
    }
    assert_eq!(lower('\u{130}'), 'i');
    assert_eq!(lower('\u{416}'), '\u{436}');
}
