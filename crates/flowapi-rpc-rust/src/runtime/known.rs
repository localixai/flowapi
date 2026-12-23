//! What a protocol gives a type where JSON-RPC has none: the values under its `_meta` keys and the
//! `data` of its error codes.

use super::error::Error;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// A key of `_meta`, and the type of its value.
pub trait Key {
    /// The key.
    const NAME: &'static str;
    /// Its value.
    type Value: Serialize + DeserializeOwned;

    /// The value a `_meta` holds under the key; `None` when it is not there.
    ///
    /// # Errors
    ///
    /// When it is of another type.
    fn get(meta: &BTreeMap<String, Value>) -> Result<Option<Self::Value>, serde_json::Error> {
        meta.get(Self::NAME)
            .map(Self::Value::deserialize)
            .transpose()
    }

    /// Sets the value a `_meta` holds under the key.
    ///
    /// # Errors
    ///
    /// When it cannot be written as JSON; the `_meta` is as it was then.
    fn set(
        meta: &mut BTreeMap<String, Value>,
        value: &Self::Value,
    ) -> Result<(), serde_json::Error> {
        meta.insert(Self::NAME.to_owned(), serde_json::to_value(value)?);
        Ok(())
    }
}

/// An error code of the protocol, and the type of its `data`: `()` where it has none.
#[derive(Debug)]
pub struct Code<D> {
    /// The code.
    pub code: i64,
    /// The message it is sent with.
    pub message: &'static str,
    data: PhantomData<fn() -> D>,
}

impl<D: Serialize + DeserializeOwned> Code<D> {
    pub(in super::super) const fn new(code: i64, message: &'static str) -> Self {
        Self {
            code,
            message,
            data: PhantomData,
        }
    }

    /// The error with this `data`.
    ///
    /// # Errors
    ///
    /// When `data` cannot be written as JSON.
    pub fn error(&self, data: &D) -> Result<Error, serde_json::Error> {
        let data = Some(serde_json::to_value(data)?).filter(|d| !d.is_null());
        Ok(Error {
            data,
            ..Error::new(self.code, self.message)
        })
    }

    /// The `data` of an error of this code; `None` for one of another code.
    ///
    /// # Errors
    ///
    /// When it is of another type.
    pub fn read(&self, error: &Error) -> Result<Option<D>, serde_json::Error> {
        if error.code != self.code {
            return Ok(None);
        }
        D::deserialize(error.data.as_ref().unwrap_or(&Value::Null)).map(Some)
    }
}
