//! What reads an array without the items its type refuses: printed after `soft.rs` when a field is
//! read so (these lines left out), never compiled here.

/// An array of `T`'s items, those their type refuses left out; `None` for a value that is no array
/// (`null` is one where `T` is an `Option`).
fn soft_items<T: Items>(entries: &mut dyn HeldEntries) -> Result<Option<T>, serde_json::Error> {
    let mut all = Vec::new();
    let mut read = None;
    entries.value(&mut |held| {
        match held {
            Held::Array(items) => {
                while items
                    .item(&mut |held| softly(held, &mut |held| all.extend(T::Item::read(held))))?
                {
                }
                read = Some(T::array(std::mem::take(&mut all)));
            }
            Held::Null => read = T::null(),
            other => skip(other)?,
        }
        Ok(())
    })?;
    Ok(read)
}

/// An array's type, `null` allowed or not.
trait Items: Sized {
    type Item: Read;
    fn array(items: Vec<Self::Item>) -> Self;
    fn null() -> Option<Self>;
}

impl<T: Read> Items for Vec<T> {
    type Item = T;
    fn array(items: Self) -> Self {
        items
    }
    fn null() -> Option<Self> {
        None
    }
}

impl<T: Read> Items for Option<Vec<T>> {
    type Item = T;
    fn array(items: Vec<T>) -> Self {
        Some(items)
    }
    fn null() -> Option<Self> {
        Some(None)
    }
}
