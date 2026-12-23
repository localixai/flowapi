//! `Integer` read as a module's types are, printed after it (these lines left out), never compiled
//! here.

impl Read for Integer {
    fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
        match held {
            Held::Signed(v) => Ok(v.into()),
            Held::Unsigned(v) => Ok(v.into()),
            Held::Float(v) => Self::from_f64(v)
                .ok_or_else(|| serde::de::Error::custom("a number with a fraction")),
            other => Err(other.refused("an integer")),
        }
    }
}

impl<'de> Deserialize<'de> for Integer {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        read(d)
    }
}
