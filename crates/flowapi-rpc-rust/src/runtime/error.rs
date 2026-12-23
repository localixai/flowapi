//! The error a request is answered with, and the ways a request sent comes to nothing. JSON-RPC
//! 2.0's own codes are here (section 5.1); a protocol's are in `protocol.rs`.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// The text is not JSON.
pub const PARSE_ERROR: i64 = -32700;
/// The JSON is not a request.
pub const INVALID_REQUEST: i64 = -32600;
/// This side has no such method.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// The params are not what the method takes.
pub const INVALID_PARAMS: i64 = -32602;
/// The side that answers failed.
pub const INTERNAL_ERROR: i64 = -32603;

/// The error a request is answered with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Error {
    /// What went wrong, as a number both sides know.
    pub code: i64,
    /// The same in a short sentence.
    pub message: String,
    /// What else there is to say of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl Error {
    /// An error with no `data`.
    #[must_use]
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// The error with this `data`.
    ///
    /// # Errors
    ///
    /// When `data` cannot be written as JSON.
    pub fn with(self, data: &impl Serialize) -> Result<Self, serde_json::Error> {
        Ok(Self {
            data: Some(serde_json::to_value(data)?),
            ..self
        })
    }

    /// The error's `data` as a type; `None` when there is none.
    ///
    /// # Errors
    ///
    /// When it is not of that type.
    pub fn data<T: DeserializeOwned>(&self) -> Result<Option<T>, serde_json::Error> {
        self.data.as_ref().map(T::deserialize).transpose()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for Error {}

/// Why a request sent has no result.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// The other side answered with an error.
    Refused(Error),
    /// The other side answered with something the protocol does not allow; why.
    Unreadable(String),
    /// This side gave up on it.
    GivenUp,
    /// The connection is over.
    Closed,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(error) => error.fmt(f),
            Self::Unreadable(why) => write!(f, "the answer cannot be read: {why}"),
            Self::GivenUp => f.write_str("the request was given up on"),
            Self::Closed => f.write_str("the connection is over"),
        }
    }
}

impl std::error::Error for Failure {}
