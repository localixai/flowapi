//! JSON-RPC 2.0, the same for every protocol: a [`Peer`] and what it is given and gives.

mod direct;
mod error;
mod event;
mod known;
mod peer;
mod side;
mod wire;

pub use error::{
    Error, Failure, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
};
pub use event::{Event, Events, Issue};
pub use known::{Code, Key};
pub use peer::{Peer, Sent};
pub use side::{
    Call, Cancel, Handles, Notification, Reply, Request, Response, Side, Ticket, Unread,
};
pub use wire::Id;
