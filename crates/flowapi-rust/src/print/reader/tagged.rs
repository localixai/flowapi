//! What reads a union told apart by a property, printed after `held.rs` when there is one (these
//! lines left out), never compiled here.

/// The entries of an object whose tag was read first: those before it, then the rest as they come.
/// An object written with its tag first is read in one pass, nothing kept.
struct Tagged<'a> {
    /// The tag, given again as the first entry to a type that has a field for it.
    tag: Option<(&'static str, String)>,
    before: std::vec::IntoIter<(String, serde_json::Value)>,
    value: Option<serde_json::Value>,
    rest: &'a mut dyn HeldEntries,
}

impl<'a> Tagged<'a> {
    /// Reads up to the string at `key`, and gives its place among `tags`, or itself when it is none
    /// of them, with the entries left.
    fn read(
        key: &'static str,
        tags: &[&str],
        rest: &'a mut dyn HeldEntries,
    ) -> Result<(Result<usize, String>, Self), serde_json::Error> {
        let mut before = Vec::new();
        while let Some(name) = rest.name(&[key])? {
            if let Err(other) = name {
                before.push((other, value(rest)?));
                continue;
            }
            let mut tag = Ok(0);
            rest.value(&mut |held| {
                tag = match held {
                    Held::Text(text) => Among(tags).place(text),
                    Held::Owned(text) => Among(tags).place(&text),
                    other => return Err(other.refused("a string")),
                };
                Ok(())
            })?;
            let entries = Self {
                tag: None,
                before: before.into_iter(),
                value: None,
                rest,
            };
            return Ok((tag, entries));
        }
        Err(serde::de::Error::missing_field(key))
    }

    /// Reads a member that has no field for the tag.
    fn without<T: Read>(mut self) -> Result<T, serde_json::Error> {
        T::read(Held::Object(&mut self))
    }

    /// Reads a member that has a field for the tag.
    fn with<T: Read>(
        mut self,
        key: &'static str,
        tag: impl Into<String>,
    ) -> Result<T, serde_json::Error> {
        self.tag = Some((key, tag.into()));
        self.without()
    }
}

impl HeldEntries for Tagged<'_> {
    fn name(&mut self, names: &[&str]) -> Result<Option<Result<usize, String>>, serde_json::Error> {
        if let Some((key, _)) = &self.tag {
            return Ok(Some(Among(names).place(key)));
        }
        if let Some((name, value)) = self.before.next() {
            self.value = Some(value);
            return Ok(Some(Among(names).place(&name)));
        }
        self.rest.name(names)
    }

    fn value(&mut self, to: HeldTo<'_>) -> Result<(), serde_json::Error> {
        if let Some((_, tag)) = self.tag.take() {
            return to(Held::Owned(tag));
        }
        match self.value.take() {
            Some(value) => serde::Deserializer::deserialize_any(value, Hand(to)),
            None => self.rest.value(to),
        }
    }
}
