//! What a text that arrived held, as the host is given it.

use super::error::Error;
use super::side::Unread;
use super::wire::Id;

/// What a text that arrived held.
#[derive(Debug)]
pub enum Event<R, N, T> {
    /// A request, which waits for its [`Reply`].
    Request(R),
    /// A notification.
    Notification(N),
    /// An answer to a request of this side, as [`Peer::request`]'s `then` made it.
    Answer(T),
    /// The other side no longer wants the answer to this request of its own; it is still to be
    /// given one.
    Cancelled(Id),
    /// A text to send back.
    Send(String),
    /// Something the other side sent that nothing could be done with.
    Issue(Issue),
}

/// What nothing could be done with.
#[derive(Clone, Debug, PartialEq)]
pub enum Issue {
    /// A notification this side does not have, or with other params.
    Notification {
        /// Its method.
        method: String,
        /// What was wrong.
        why: Unread,
    },
    /// An answer to no request in flight, by the id it names.
    Answer(String),
    /// An error that names no request: the other side could not read what it was sent.
    Error(Error),
}

/// The events of one text, oldest first.
#[derive(Debug)]
pub struct Events<E> {
    pub(super) one: Option<E>,
    /// Those of a batch.
    pub(super) more: std::vec::IntoIter<E>,
}

impl<E> Iterator for Events<E> {
    type Item = E;
    fn next(&mut self) -> Option<E> {
        self.one.take().or_else(|| self.more.next())
    }
}
