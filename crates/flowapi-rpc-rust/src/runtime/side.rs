//! What a protocol tells the peer: its methods as types, what each side handles, and how a call
//! that arrived is read and answered.

use super::error::{Error, INTERNAL_ERROR};
use super::wire::{self, Id};
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};
use std::marker::PhantomData;

/// A method that is answered.
pub trait Request {
    /// Its name.
    const METHOD: &'static str;
    /// What it is sent with.
    type Params: Serialize + DeserializeOwned;
    /// What it is answered with.
    type Result: Serialize + DeserializeOwned;
}

/// A method that is not answered.
pub trait Notification {
    /// Its name.
    const METHOD: &'static str;
    /// What it is sent with.
    type Params: Serialize + DeserializeOwned;
}

/// A side that handles the method `M`.
pub trait Handles<M> {}

/// A side of the protocol, and what reaches it.
pub trait Side {
    /// The requests it answers, each with its params and its [`Reply`].
    type Request;
    /// The notifications it takes, each with its params.
    type Notification;

    /// Reads a request.
    ///
    /// # Errors
    ///
    /// When this side has no such method, or its params are of another type.
    fn request<'de, D: serde::Deserializer<'de>>(
        call: Call<'_, D>,
        to: Ticket,
    ) -> Result<Self::Request, Unread>;

    /// Reads a notification.
    ///
    /// # Errors
    ///
    /// As [`Side::request`].
    fn notification<'de, D: serde::Deserializer<'de>>(
        call: Call<'_, D>,
    ) -> Result<Self::Notification, Unread>;

    /// How a request is cancelled, where the protocol says.
    const CANCEL: Option<Cancel>;
}

/// How a protocol cancels a request: the notification, and the property of its params that names
/// the request.
#[derive(Clone, Copy, Debug)]
pub struct Cancel {
    /// The notification's method.
    pub method: &'static str,
    /// The property that holds the request's id.
    pub id: &'static str,
}

/// A call as it arrived, its params not read yet.
pub struct Call<'a, D> {
    /// The method.
    pub method: &'a str,
    pub(super) params: Option<D>,
}

impl<'de, D: serde::Deserializer<'de>> Call<'_, D> {
    /// The params as their type; params that were left out are read as `null`.
    ///
    /// # Errors
    ///
    /// When they are of another type.
    pub fn read<T: DeserializeOwned>(self) -> Result<T, Unread> {
        let Some(params) = self.params else {
            let none = serde::de::value::UnitDeserializer::<serde::de::value::Error>::new();
            return T::deserialize(none)
                .map_err(|e| Unread::Params(format!("they are left out: {e}")));
        };
        T::deserialize(params).map_err(|e| Unread::Params(e.to_string()))
    }

    /// Takes a call of a method that has no params, whatever it was sent with.
    ///
    /// # Errors
    ///
    /// When they cannot be read as JSON.
    pub fn none(self) -> Result<(), Unread> {
        self.params.map_or(Ok(()), |params| {
            IgnoredAny::deserialize(params)
                .map(|_| ())
                .map_err(|e| Unread::Params(e.to_string()))
        })
    }
}

/// Why a call was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The side has no such method.
    Method,
    /// The params are not the method's; why.
    Params(String),
}

/// Whose answer a [`Response`] is.
#[derive(Debug)]
pub struct Ticket {
    pub(super) id: Id,
    /// The batch the request came in, whose answers are sent together.
    pub(super) batch: Option<u64>,
}

impl Ticket {
    /// The reply to a request of the method `M`.
    pub const fn reply<M: Request>(self) -> Reply<M> {
        Reply {
            to: self,
            method: PhantomData,
        }
    }
}

/// The one answer a request waits for. It can be sent to another thread and answered there; what
/// it gives is handed to [`Peer::respond`].
#[must_use = "the other side waits for an answer"]
pub struct Reply<M> {
    to: Ticket,
    method: PhantomData<fn() -> M>,
}

impl<M: Request> Reply<M> {
    /// The request's id, which an [`Event::Cancelled`] names.
    pub const fn id(&self) -> &Id {
        &self.to.id
    }

    /// Answers with a result; one that cannot be written as JSON is answered as an internal error,
    /// so the other side never waits in vain.
    pub fn result(self, result: &M::Result) -> Response {
        let text = wire::result(&self.to.id, result).unwrap_or_else(|e| {
            let error = Error {
                data: Some(serde_json::Value::String(e.to_string())),
                ..Error::new(INTERNAL_ERROR, "Internal error")
            };
            wire::error(Some(&self.to.id), &error)
        });
        Response { to: self.to, text }
    }

    /// Answers with an error.
    pub fn error(self, error: &Error) -> Response {
        let text = wire::error(Some(&self.to.id), error);
        Response { to: self.to, text }
    }
}

impl<M> std::fmt::Debug for Reply<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Reply").field(&self.to.id).finish()
    }
}

/// An answer written, for [`Peer::respond`].
#[must_use = "an answer is sent by `Peer::respond`"]
#[derive(Debug)]
pub struct Response {
    pub(super) to: Ticket,
    pub(super) text: String,
}
