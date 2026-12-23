//! What reads the types a printed one is made of, printed after `held.rs` (these lines left out),
//! never compiled here.

impl Read for () {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Null => Ok(()),
            other => Err(other.refused("null")),
        }
    }
}

impl Read for bool {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Bool(v) => Ok(v),
            other => Err(other.refused("a boolean")),
        }
    }
}

impl Read for f64 {
    // An integer past 2^53 is the nearest `f64`, as one read from the text is.
    #[allow(clippy::cast_precision_loss)]
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Signed(v) => Ok(v as Self),
            Held::Unsigned(v) => Ok(v as Self),
            Held::Float(v) => Ok(v),
            other => Err(other.refused("a number")),
        }
    }
}

impl Read for String {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Text(v) => Ok(v.to_owned()),
            Held::Owned(v) => Ok(v),
            other => Err(other.refused("a string")),
        }
    }
}

impl Read for serde_json::Value {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        Ok(match held {
            Held::Null => Self::Null,
            Held::Bool(v) => v.into(),
            Held::Signed(v) => v.into(),
            Held::Unsigned(v) => v.into(),
            Held::Float(v) => v.into(),
            Held::Text(v) => v.into(),
            Held::Owned(v) => v.into(),
            array @ Held::Array(_) => Self::Array(Read::read(array)?),
            Held::Object(entries) => {
                let mut all = serde_json::Map::new();
                while let Some(name) = entries.name(&[])? {
                    let value = value(entries)?;
                    all.extend(name.err().map(|name| (name, value)));
                }
                Self::Object(all)
            }
        })
    }
}

impl<T: Read> Read for Option<T> {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Null => Ok(None),
            other => T::read(other).map(Some),
        }
    }
}

impl<T: Read> Read for Box<T> {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        T::read(held).map(Self::new)
    }
}

impl<T: Read> Read for Vec<T> {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        let Held::Array(items) = held else {
            return Err(held.refused("an array"));
        };
        let mut all = Self::new();
        while items.item(&mut |held| {
            all.push(T::read(held)?);
            Ok(())
        })? {}
        Ok(all)
    }
}

impl<T: Read> Read for BTreeMap<String, T> {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        let Held::Object(entries) = held else {
            return Err(held.refused("an object"));
        };
        let mut all = Self::new();
        while let Some(name) = entries.name(&[])? {
            let value = value(entries)?;
            all.extend(name.err().map(|name| (name, value)));
        }
        Ok(all)
    }
}
