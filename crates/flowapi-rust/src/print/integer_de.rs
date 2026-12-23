//! `Integer` read by serde, printed after it (these lines left out), never compiled here.

impl<'de> Deserialize<'de> for Integer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;
        // Past `u64` it is the nearest `f64`, as one read from the text is.
        #[allow(
            clippy::allow_attributes,
            clippy::allow_attributes_without_reason,
            clippy::cast_precision_loss
        )]
        impl serde::de::Visitor<'_> for Reader {
            type Value = Integer;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an integer")
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Integer, E> {
                Ok(Integer::from(v))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Integer, E> {
                Ok(Integer::from(v))
            }
            fn visit_i128<E: serde::de::Error>(self, v: i128) -> Result<Integer, E> {
                match (i64::try_from(v), u64::try_from(v)) {
                    (Ok(i), _) => Ok(Integer::from(i)),
                    (_, Ok(u)) => Ok(Integer::from(u)),
                    _ => Ok(Integer(IntegerRepr::Wide(v as f64))),
                }
            }
            fn visit_u128<E: serde::de::Error>(self, v: u128) -> Result<Integer, E> {
                match u64::try_from(v) {
                    Ok(u) => Ok(Integer::from(u)),
                    Err(_) => Ok(Integer(IntegerRepr::Wide(v as f64))),
                }
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Integer, E> {
                Integer::from_f64(v).ok_or_else(|| E::custom("a number with a fraction"))
            }
        }
        deserializer.deserialize_any(Reader)
    }
}
