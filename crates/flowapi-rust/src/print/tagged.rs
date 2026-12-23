//! What reads and writes a union told apart by a property, printed after the types that use it
//! (these lines left out), never compiled here: this crate has no serde.

/// The entries of an object whose `key` was read first: those before it, then the rest as they
/// come. An object written with its tag first is read in one pass, nothing kept.
struct Tagged<A> {
    /// The tag, given again as the first entry to a type that has a field for it.
    tag: Option<(&'static str, std::borrow::Cow<'static, str>)>,
    before: std::vec::IntoIter<(String, serde_json::Value)>,
    value: Option<serde_json::Value>,
    rest: A,
}

/// Whether a key is the tag's.
struct IsTag(&'static str);

impl<'de> serde::de::DeserializeSeed<'de> for IsTag {
    /// `None` for the tag's key, any other as it is.
    type Value = Option<String>;
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_str(self)
    }
}

impl serde::de::Visitor<'_> for IsTag {
    type Value = Option<String>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a key")
    }
    fn visit_str<E>(self, key: &str) -> Result<Self::Value, E> {
        Ok((key != self.0).then(|| key.to_owned()))
    }
}

/// The place of a string among the tags; the string itself when it is none of them.
struct TagAmong(&'static [&'static str]);

impl<'de> serde::de::DeserializeSeed<'de> for TagAmong {
    type Value = Result<usize, String>;
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_str(self)
    }
}

impl serde::de::Visitor<'_> for TagAmong {
    type Value = Result<usize, String>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a string")
    }
    fn visit_str<E>(self, tag: &str) -> Result<Self::Value, E> {
        Ok((self.0.iter().position(|t| *t == tag)).ok_or_else(|| tag.to_owned()))
    }
}

impl<'de, A: serde::de::MapAccess<'de>> Tagged<A> {
    /// Reads up to the string at `key`, and gives its place among `tags`, or itself when it is
    /// none of them, with the entries left.
    fn read(
        key: &'static str,
        tags: &'static [&'static str],
        mut rest: A,
    ) -> Result<(Result<usize, String>, Self), A::Error> {
        let mut before = Vec::new();
        loop {
            match rest.next_key_seed(IsTag(key))? {
                None => return Err(serde::de::Error::missing_field(key)),
                Some(Some(other)) => before.push((other, rest.next_value()?)),
                Some(None) => {
                    let tag = rest.next_value_seed(TagAmong(tags))?;
                    let entries = Self {
                        tag: None,
                        before: before.into_iter(),
                        value: None,
                        rest,
                    };
                    return Ok((tag, entries));
                }
            }
        }
    }

    /// Reads a member that has no field for the tag.
    fn without<T: Deserialize<'de>>(self) -> Result<T, A::Error> {
        T::deserialize(serde::de::value::MapAccessDeserializer::new(self))
    }
}

impl<'de, A: serde::de::MapAccess<'de>> serde::de::MapAccess<'de> for Tagged<A> {
    type Error = A::Error;

    fn next_key_seed<K: serde::de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        use serde::de::value::StrDeserializer;
        if let Some((key, _)) = &self.tag {
            return seed.deserialize(StrDeserializer::new(key)).map(Some);
        }
        if let Some((key, value)) = self.before.next() {
            self.value = Some(value);
            return seed.deserialize(StrDeserializer::new(&key)).map(Some);
        }
        self.rest.next_key_seed(seed)
    }

    fn next_value_seed<V: serde::de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, A::Error> {
        if let Some((_, tag)) = self.tag.take() {
            return seed.deserialize(serde::de::value::CowStrDeserializer::new(tag));
        }
        match self.value.take() {
            Some(value) => seed.deserialize(value).map_err(serde::de::Error::custom),
            None => self.rest.next_value_seed(seed),
        }
    }
}
