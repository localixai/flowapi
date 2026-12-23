//! What reads a value its type may refuse, and reads on: printed after `held.rs` when a field is
//! read so (these lines left out), never compiled here.

/// A value of `T`, or `None` when it is of another type. It is an error only when the text itself
/// cannot be read, or holds what serde_json cannot (`1e400`, `"\ud83d"`). The value is read in one
/// pass; only what an object or an array holds inside another is kept meanwhile.
fn soft<T: Read>(entries: &mut dyn HeldEntries) -> Result<Option<T>, serde_json::Error> {
    let mut value = None;
    entries.value(&mut |held| softly(held, &mut |held| value = T::read(held).ok()))?;
    Ok(value)
}

/// Shows a value to whoever may refuse it, and leaves the input after it.
fn softly(held: Held<'_>, show: &mut dyn FnMut(Held<'_>)) -> Result<(), serde_json::Error> {
    match held {
        Held::Array(from) => {
            let mut parts = Parts::of(from);
            show(Held::Array(&mut parts));
            parts.hard.map_or(Ok(()), Err)?;
            skip(Held::Array(parts.from))
        }
        Held::Object(from) => {
            let mut parts = Parts::of(from);
            show(Held::Object(&mut parts));
            parts.hard.map_or(Ok(()), Err)?;
            if parts.owed {
                parts.from.value(&mut skip)?;
            }
            skip(Held::Object(parts.from))
        }
        other => {
            show(other);
            Ok(())
        }
    }
}

/// An array's items or an object's entries, each taken whole before its type reads it, so that
/// a refused one leaves the input at the next.
struct Parts<'a, A: ?Sized> {
    from: &'a mut A,
    /// Why the text itself could not be read: no refusal of a type.
    hard: Option<serde_json::Error>,
    /// A name was read, its value not yet.
    owed: bool,
}

impl<'a, A: ?Sized> Parts<'a, A> {
    fn of(from: &'a mut A) -> Self {
        Self {
            from,
            hard: None,
            owed: false,
        }
    }

    /// What was read of the text; why not, when it could not be, is kept.
    fn read<T>(&mut self, part: Result<T, serde_json::Error>) -> Result<T, serde_json::Error> {
        part.map_err(|e| {
            self.hard = Some(e);
            serde::de::Error::custom("the text ends or is not JSON")
        })
    }
}

impl HeldItems for Parts<'_, dyn HeldItems + '_> {
    fn item(&mut self, to: HeldTo<'_>) -> Result<bool, serde_json::Error> {
        let mut item = None;
        let next = self.from.item(&mut |held| {
            item = Some(serde_json::Value::read(held)?);
            Ok(())
        });
        self.read(next)?;
        match item {
            Some(item) => serde::Deserializer::deserialize_any(item, Hand(to)).map(|()| true),
            None => Ok(false),
        }
    }
}

impl HeldEntries for Parts<'_, dyn HeldEntries + '_> {
    fn name(&mut self, names: &[&str]) -> Result<Option<Result<usize, String>>, serde_json::Error> {
        let next = self.from.name(names);
        let name = self.read(next)?;
        self.owed = name.is_some();
        Ok(name)
    }
    fn value(&mut self, to: HeldTo<'_>) -> Result<(), serde_json::Error> {
        self.owed = false;
        let next = value::<serde_json::Value>(self.from);
        let value = self.read(next)?;
        serde::Deserializer::deserialize_any(value, Hand(to))
    }
}
