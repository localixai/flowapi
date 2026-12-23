//! The JSON integer type, printed after the types that use it (these lines left out), never
//! compiled here: this crate has no serde.

/// A JSON integer: any number with no fraction, `1.0` and `1e20` among them. Exact from
/// `i64::MIN` to `u64::MAX`, the integers serde_json reads exactly; past those serde_json reads
/// a number as an `f64` (without its `arbitrary_precision` feature), so digits past 2^53 are lost
/// before the value gets here, and it is kept as that `f64`, a whole number still.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Integer(IntegerRepr);

/// Canonical: a value from `i64::MIN` to `u64::MAX` is always `Exact`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum IntegerRepr {
    Exact(i128),
    /// A whole `f64` below `i64::MIN` or above `u64::MAX`.
    Wide(f64),
}

impl Default for IntegerRepr {
    fn default() -> Self {
        Self::Exact(0)
    }
}

/// 2^64: the first number past `u64`.
const PAST_U64: f64 = f64::from_bits(0x43F0_0000_0000_0000);
/// -2^63, `i64::MIN`.
const LEAST_I64: f64 = f64::from_bits(0xC3E0_0000_0000_0000);
/// 2^127: the first number past `i128`.
const PAST_I128: f64 = f64::from_bits(0x47E0_0000_0000_0000);
/// -2^127, `i128::MIN`.
const LEAST_I128: f64 = f64::from_bits(0xC7E0_0000_0000_0000);

// A cast to `i128` is of a whole number its range was checked for; one to `f64` is the nearest.
#[allow(
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]
impl Integer {
    /// The value, when an `i64` holds it.
    #[must_use]
    pub fn as_i64(&self) -> Option<i64> {
        match self.0 {
            IntegerRepr::Exact(v) => i64::try_from(v).ok(),
            IntegerRepr::Wide(_) => None,
        }
    }

    /// The value, when a `u64` holds it.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        match self.0 {
            IntegerRepr::Exact(v) => u64::try_from(v).ok(),
            IntegerRepr::Wide(_) => None,
        }
    }

    /// The value, when an `i128` holds it (exact past `u64` only as far as the `f64` was).
    #[must_use]
    pub fn as_i128(&self) -> Option<i128> {
        match self.0 {
            IntegerRepr::Exact(v) => Some(v),
            IntegerRepr::Wide(v) if (LEAST_I128..PAST_I128).contains(&v) => Some(v as i128),
            IntegerRepr::Wide(_) => None,
        }
    }

    /// The nearest `f64`.
    #[must_use]
    pub fn as_f64(&self) -> f64 {
        match self.0 {
            IntegerRepr::Exact(v) => v as f64,
            IntegerRepr::Wide(v) => v,
        }
    }

    /// A whole, finite `f64` as an integer; `None` for a fraction, NaN or an infinity.
    #[must_use]
    pub fn from_f64(v: f64) -> Option<Self> {
        if !v.is_finite() || v.fract() != 0.0 {
            return None;
        }
        // What `i64` and `u64` hold together is exact.
        Some(Self(if (LEAST_I64..PAST_U64).contains(&v) {
            IntegerRepr::Exact(v as i128)
        } else {
            IntegerRepr::Wide(v)
        }))
    }
}

impl From<i64> for Integer {
    fn from(value: i64) -> Self {
        Self(IntegerRepr::Exact(i128::from(value)))
    }
}

impl From<u64> for Integer {
    fn from(value: u64) -> Self {
        Self(IntegerRepr::Exact(i128::from(value)))
    }
}

impl From<i32> for Integer {
    fn from(value: i32) -> Self {
        Self(IntegerRepr::Exact(i128::from(value)))
    }
}

impl From<u32> for Integer {
    fn from(value: u32) -> Self {
        Self(IntegerRepr::Exact(i128::from(value)))
    }
}

impl Eq for Integer {}

impl Ord for Integer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match (self.0, other.0) {
            (IntegerRepr::Exact(a), IntegerRepr::Exact(b)) => a.cmp(&b),
            (IntegerRepr::Wide(a), IntegerRepr::Wide(b)) => a.total_cmp(&b),
            // A wide value lies past every exact one, on its side of zero.
            (IntegerRepr::Exact(_), IntegerRepr::Wide(b)) => {
                if b > 0.0 {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (IntegerRepr::Wide(a), IntegerRepr::Exact(_)) => {
                if a > 0.0 {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
        }
    }
}

impl PartialOrd for Integer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::hash::Hash for Integer {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self.0 {
            IntegerRepr::Exact(v) => v.hash(state),
            IntegerRepr::Wide(v) => v.to_bits().hash(state),
        }
    }
}

impl std::fmt::Display for Integer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            IntegerRepr::Exact(v) => write!(f, "{v}"),
            IntegerRepr::Wide(v) => write!(f, "{v:.0}"),
        }
    }
}

impl Serialize for Integer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            IntegerRepr::Exact(v) => match i64::try_from(v) {
                Ok(i) => serializer.serialize_i64(i),
                Err(_) => serializer.serialize_u64(u64::try_from(v).unwrap_or(u64::MAX)),
            },
            IntegerRepr::Wide(v) => serializer.serialize_f64(v),
        }
    }
}
