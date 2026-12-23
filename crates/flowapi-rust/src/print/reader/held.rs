//! How the types of a module are read when their `Read` is printed ([`crate::Rust::reader`]), printed
//! after them (these lines left out), never compiled here: this crate has no serde.
//!
//! serde compiles what reads a type once for every deserializer it is handed, and a value inside an
//! object without its tag, or inside one that may be refused, has another each time. `Held` is one
//! value for them all: what reads a type is there once, whoever has the value.

/// A type read from a value.
trait Read: Sized {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error>;
}

/// A value to be read, whoever has it.
enum Held<'a> {
    Null,
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    Text(&'a str),
    Owned(String),
    Array(&'a mut dyn HeldItems),
    Object(&'a mut dyn HeldEntries),
}

/// Who a value is handed to.
type HeldTo<'a> = &'a mut dyn FnMut(Held<'_>) -> Result<(), serde_json::Error>;

/// The items of an array.
trait HeldItems {
    /// Hands over the next item; `false` when there is none.
    fn item(&mut self, to: HeldTo<'_>) -> Result<bool, serde_json::Error>;
}

/// The entries of an object: a name, and then its value.
trait HeldEntries {
    /// The next name, by its place among `names`, or itself when it is none of them; `None` when
    /// there is none.
    fn name(&mut self, names: &[&str]) -> Result<Option<Result<usize, String>>, serde_json::Error>;
    /// Hands over the value of the name just read.
    fn value(&mut self, to: HeldTo<'_>) -> Result<(), serde_json::Error>;
}

/// Reads the value of the name just read.
fn value<T: Read>(entries: &mut dyn HeldEntries) -> Result<T, serde_json::Error> {
    let mut read = None;
    entries.value(&mut |held| {
        read = Some(T::read(held)?);
        Ok(())
    })?;
    read.ok_or_else(|| serde::de::Error::custom("no value"))
}

/// What a required property holds.
fn required<T>(value: Option<T>, name: &'static str) -> Result<T, serde_json::Error> {
    value.ok_or_else(|| serde::de::Error::missing_field(name))
}

/// Reads a type out of any deserializer.
fn read<'de, D: serde::Deserializer<'de>, T: Read>(d: D) -> Result<T, D::Error> {
    use serde::de::Error;
    let mut value = None;
    d.deserialize_any(Hand(&mut |held| {
        value = Some(T::read(held)?);
        Ok(())
    }))?;
    value.ok_or_else(|| Error::custom("no value"))
}

impl Held<'_> {
    /// Why it is not `what`.
    fn refused(&self, what: &str) -> serde_json::Error {
        use serde::de::Unexpected;
        let is = match self {
            Self::Null => Unexpected::Unit,
            Self::Bool(v) => Unexpected::Bool(*v),
            Self::Signed(v) => Unexpected::Signed(*v),
            Self::Unsigned(v) => Unexpected::Unsigned(*v),
            Self::Float(v) => Unexpected::Float(*v),
            Self::Text(v) => Unexpected::Str(v),
            Self::Owned(v) => Unexpected::Str(v),
            Self::Array(_) => Unexpected::Seq,
            Self::Object(_) => Unexpected::Map,
        };
        serde::de::Error::invalid_type(is, &what)
    }

    /// The place of a string among those a type takes.
    fn place(
        &self,
        names: &'static [&'static str],
        what: &str,
    ) -> Result<usize, serde_json::Error> {
        let text = match self {
            Self::Text(v) => v,
            Self::Owned(v) => v.as_str(),
            _ => return Err(self.refused(what)),
        };
        let at = names.iter().position(|n| *n == text);
        at.ok_or_else(|| serde::de::Error::unknown_variant(text, names))
    }
}

/// Reads a value to its end, for nobody.
fn skip(held: Held<'_>) -> Result<(), serde_json::Error> {
    match held {
        Held::Array(items) => while items.item(&mut skip)? {},
        Held::Object(entries) => {
            while entries.name(&[])?.is_some() {
                entries.value(&mut skip)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Has a deserializer hand over its value.
struct Hand<'a>(HeldTo<'a>);

impl Hand<'_> {
    fn hand<E: serde::de::Error>(self, held: Held<'_>) -> Result<(), E> {
        (self.0)(held).map_err(E::custom)
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Hand<'_> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for Hand<'_> {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a value")
    }
    fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<(), E> {
        self.hand(Held::Bool(v))
    }
    fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<(), E> {
        self.hand(Held::Signed(v))
    }
    fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<(), E> {
        self.hand(Held::Unsigned(v))
    }
    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<(), E> {
        self.hand(Held::Float(v))
    }
    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<(), E> {
        self.hand(Held::Text(v))
    }
    fn visit_string<E: serde::de::Error>(self, v: String) -> Result<(), E> {
        self.hand(Held::Owned(v))
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        self.hand(Held::Null)
    }
    fn visit_none<E: serde::de::Error>(self) -> Result<(), E> {
        self.hand(Held::Null)
    }
    fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
    fn visit_newtype_struct<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, seq: A) -> Result<(), A::Error> {
        self.hand(Held::Array(&mut Handed(seq, std::marker::PhantomData)))
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<(), A::Error> {
        self.hand(Held::Object(&mut Handed(map, std::marker::PhantomData)))
    }
}

/// An array or an object of a deserializer.
struct Handed<'de, A>(A, std::marker::PhantomData<&'de ()>);

impl<'de, A: serde::de::SeqAccess<'de>> HeldItems for Handed<'de, A> {
    fn item(&mut self, to: HeldTo<'_>) -> Result<bool, serde_json::Error> {
        let read = self.0.next_element_seed(Hand(to));
        read.map(|v| v.is_some()).map_err(serde::de::Error::custom)
    }
}

impl<'de, A: serde::de::MapAccess<'de>> HeldEntries for Handed<'de, A> {
    fn name(&mut self, names: &[&str]) -> Result<Option<Result<usize, String>>, serde_json::Error> {
        self.0
            .next_key_seed(Among(names))
            .map_err(serde::de::Error::custom)
    }
    fn value(&mut self, to: HeldTo<'_>) -> Result<(), serde_json::Error> {
        self.0
            .next_value_seed(Hand(to))
            .map_err(serde::de::Error::custom)
    }
}

/// The place of a string among these; the string itself when it is none of them.
struct Among<'a>(&'a [&'a str]);

impl Among<'_> {
    fn place(&self, name: &str) -> Result<usize, String> {
        let at = self.0.iter().position(|known| *known == name);
        at.ok_or_else(|| name.to_owned())
    }
}

impl<'de> serde::de::DeserializeSeed<'de> for Among<'_> {
    type Value = Result<usize, String>;
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_str(self)
    }
}

impl serde::de::Visitor<'_> for Among<'_> {
    type Value = Result<usize, String>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a string")
    }
    fn visit_str<E>(self, name: &str) -> Result<Self::Value, E> {
        Ok(self.place(name))
    }
}
