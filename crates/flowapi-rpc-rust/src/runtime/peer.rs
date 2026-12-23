//! One side of a JSON-RPC 2.0 connection, with no I/O, no clock and no thread of its own. The host
//! hands it each text that arrives ([`Peer::receive`]) and sends the texts it gives back; which
//! transport, which runtime and how long to wait are the host's.
//!
//! What a side is sent is an enum of what its protocol names, each with its params read into their
//! type, so a `match` that leaves a method out does not compile; what a side may send is what the
//! other one handles, so a method of the wrong side does not compile either. What the protocol
//! answers by itself (a text that is not JSON, a method this side has not, params of another type)
//! comes back as a text to send.

use super::direct::{self, Read};
use super::error::{
    Error, Failure, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
};
use super::event::{Event, Events, Issue};
use super::side::{Call, Handles, Notification, Request, Response, Side, Ticket, Unread};
use super::wire::{self, Frame, Id, Message, NEITHER, Outcome};
use serde_json::value::RawValue;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

/// How many requests given up on are remembered, so that a late answer to one is no surprise.
const REMEMBERED: usize = 1024;

/// The events a side is given.
type Of<As, T> = Event<<As as Side>::Request, <As as Side>::Notification, T>;

/// What an answer is made into for the host.
type Then<T> = Box<dyn FnOnce(Result<&RawValue, Failure>) -> T + Send>;

/// A request sent: its text, and its number for [`Peer::give_up`].
#[must_use = "a request is sent by the host"]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The request's id.
    pub id: u64,
    /// The text to send.
    pub text: String,
}

/// The answers a batch waits for.
struct Batch {
    left: usize,
    texts: Vec<String>,
}

/// The side `As` of a connection to the side `To`. `T` is what the host makes of the answers.
pub struct Peer<As, To, T> {
    next: u64,
    pending: BTreeMap<u64, Then<T>>,
    given_up: BTreeSet<u64>,
    /// The other side's requests not answered yet.
    working: BTreeSet<Id>,
    batches: BTreeMap<u64, Batch>,
    sides: PhantomData<fn(As) -> To>,
}

impl<As: Side, To, T> Default for Peer<As, To, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<As: Side, To, T> Peer<As, To, T> {
    /// A side that has sent and received nothing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next: 0,
            pending: BTreeMap::new(),
            given_up: BTreeSet::new(),
            working: BTreeSet::new(),
            batches: BTreeMap::new(),
            sides: PhantomData,
        }
    }

    /// Makes a request of a method the other side handles. Its answer, or why there will be none,
    /// is handed to `then`, and what `then` makes of it is the [`Event::Answer`].
    ///
    /// # Errors
    ///
    /// When the params cannot be written as JSON; nothing is waited for then.
    pub fn request<M: Request>(
        &mut self,
        params: &M::Params,
        then: impl FnOnce(Result<M::Result, Failure>) -> T + Send + 'static,
    ) -> Result<Sent, serde_json::Error>
    where
        To: Handles<M>,
    {
        let id = self.next + 1;
        let text = wire::call(Some(id), M::METHOD, params)?;
        self.next = id;
        self.pending.insert(
            id,
            Box::new(|answer| {
                then(answer.and_then(|result| {
                    serde_json::from_str(result.get())
                        .map_err(|e| Failure::Unreadable(e.to_string()))
                }))
            }),
        );
        Ok(Sent { id, text })
    }

    /// The text of a notification of a method the other side takes.
    ///
    /// # Errors
    ///
    /// When the params cannot be written as JSON.
    pub fn notify<M: Notification>(&self, params: &M::Params) -> Result<String, serde_json::Error>
    where
        To: Handles<M>,
    {
        wire::call(None, M::METHOD, params)
    }

    /// Takes a text that arrived: a message, or a batch of them.
    pub fn receive(&mut self, text: &str) -> Events<Of<As, T>> {
        let mut more = Vec::new();
        if let Some(read) = direct::read::<As>(text) {
            let one = match read {
                Read::Request(id, request) => {
                    self.working.insert(id);
                    Some(Event::Request(request))
                }
                Read::Notification(notification) => Some(Event::Notification(notification)),
                Read::Result(id, result) => self.answer(Some(id), Outcome::Result(result)),
            };
            return Events {
                one,
                more: more.into_iter(),
            };
        }
        let one = match Frame::read(text) {
            Frame::One(message) => self.message(message, None),
            Frame::NotJson => Some(refuse(PARSE_ERROR, "Parse error")),
            Frame::Many(all) if all.is_empty() => Some(refuse(INVALID_REQUEST, "Invalid Request")),
            Frame::Many(all) => {
                self.next += 1;
                let batch = self.next;
                self.batches.insert(
                    batch,
                    Batch {
                        left: 0,
                        texts: Vec::new(),
                    },
                );
                more.reserve(all.len());
                for message in all {
                    more.extend(self.message(message, Some(batch)));
                }
                more.extend(self.batched(batch).map(Event::Send));
                None
            }
        };
        Events {
            one,
            more: more.into_iter(),
        }
    }

    /// Takes the answer to a request of the other side and gives the text to send: the answer, or
    /// for a request that came in a batch, once the last one is there, all of them.
    pub fn respond(&mut self, response: Response) -> Option<String> {
        let Response { to, text } = response;
        self.working.remove(&to.id);
        let Some(at) = to.batch else {
            return Some(text);
        };
        let batch = self.batches.get_mut(&at)?;
        batch.left = batch.left.saturating_sub(1);
        batch.texts.push(text);
        self.batched(at)
    }

    /// Gives up on a request: what `then` made of [`Failure::GivenUp`], and the text that tells the
    /// other side, where the protocol has one. `None` when it is answered already.
    pub fn give_up(&mut self, id: u64) -> Option<(T, Option<String>)> {
        let then = self.pending.remove(&id)?;
        self.given_up.insert(id);
        if self.given_up.len() > REMEMBERED {
            self.given_up.pop_first();
        }
        let tell =
            As::CANCEL.and_then(|c| wire::call(None, c.method, &BTreeMap::from([(c.id, id)])).ok());
        Some((then(Err(Failure::GivenUp)), tell))
    }

    /// Ends the connection: what `then` made of [`Failure::Closed`] for each request in flight, in
    /// the order they were made.
    pub fn close(self) -> impl Iterator<Item = T> {
        self.pending
            .into_values()
            .map(|then| then(Err(Failure::Closed)))
    }

    /// How many requests of this side wait for an answer.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.pending.len()
    }

    fn message(&mut self, message: Message<'_>, batch: Option<u64>) -> Option<Of<As, T>> {
        match message {
            Message::Request { id, method, params } => {
                let to = Ticket {
                    id: id.clone(),
                    batch,
                };
                let mut params = params.map(wire::deserializer);
                let call = Call {
                    method: &method,
                    params: params.as_mut(),
                };
                let why = match As::request(call, to) {
                    Ok(request) => {
                        self.working.insert(id);
                        if let Some(batch) = batch.and_then(|b| self.batches.get_mut(&b)) {
                            batch.left += 1;
                        }
                        return Some(Event::Request(request));
                    }
                    Err(why) => why,
                };
                self.refused(Some(&id), &unread(why), batch)
            }
            Message::Notification { method, params } => self.notification(&method, params),
            Message::Answer { id, outcome } => self.answer(id, outcome),
            // Under the id of a request in flight it is that one's answer, and ends the wait.
            Message::Bare { id } if number(id).is_some_and(|n| self.pending.contains_key(&n)) => {
                self.answer(Some(id), Outcome::Unclear(NEITHER))
            }
            Message::Bare { id } => self.invalid(Id::of(id), batch),
            Message::Invalid { id } => self.invalid(id, batch),
        }
    }

    fn notification(&self, method: &str, params: Option<&RawValue>) -> Option<Of<As, T>> {
        if let Some(cancel) = As::CANCEL.filter(|c| c.method == method) {
            let Some(id) = params.and_then(|p| wire::property(p, cancel.id)) else {
                let why = Unread::Params(format!("`{}` names no request", cancel.id));
                return Some(Event::Issue(Issue::Notification {
                    method: method.to_owned(),
                    why,
                }));
            };
            // The one it names may be answered already: there is nothing to cancel then.
            return self.working.contains(&id).then_some(Event::Cancelled(id));
        }
        let mut params = params.map(wire::deserializer);
        let call = Call {
            method,
            params: params.as_mut(),
        };
        Some(As::notification(call).map_or_else(
            |why| {
                Event::Issue(Issue::Notification {
                    method: method.to_owned(),
                    why,
                })
            },
            Event::Notification,
        ))
    }

    fn answer(&mut self, id: Option<&RawValue>, outcome: Outcome<'_>) -> Option<Of<As, T>> {
        let number = id.and_then(number);
        let Some(then) = number.and_then(|n| self.pending.remove(&n)) else {
            if number.is_some_and(|n| self.given_up.remove(&n)) {
                return None;
            }
            return Some(Event::Issue(
                match (outcome, id.map_or("null", RawValue::get)) {
                    (Outcome::Error(error), "null") => Issue::Error(error),
                    (_, id) => Issue::Answer(id.to_owned()),
                },
            ));
        };
        Some(Event::Answer(then(match outcome {
            Outcome::Result(result) => Ok(result),
            Outcome::Error(error) => Err(Failure::Refused(error)),
            Outcome::Unclear(why) => Err(Failure::Unreadable(why.to_owned())),
        })))
    }

    /// Answers what is no message.
    fn invalid(&mut self, id: Option<Id>, batch: Option<u64>) -> Option<Of<As, T>> {
        let error = Error::new(INVALID_REQUEST, "Invalid Request");
        self.refused(id.as_ref(), &error, batch)
    }

    /// Answers with an error: at once, or with the batch.
    fn refused(&mut self, id: Option<&Id>, error: &Error, batch: Option<u64>) -> Option<Of<As, T>> {
        let text = wire::error(id, error);
        match batch.and_then(|b| self.batches.get_mut(&b)) {
            None => Some(Event::Send(text)),
            Some(batch) => {
                batch.texts.push(text);
                None
            }
        }
    }

    /// The text of a batch whose requests are all answered; none for one that asked nothing.
    fn batched(&mut self, at: u64) -> Option<String> {
        if self.batches.get(&at)?.left > 0 {
            return None;
        }
        let texts = self.batches.remove(&at)?.texts;
        (!texts.is_empty()).then(|| format!("[{}]", texts.join(",")))
    }
}

impl<As, To, T> std::fmt::Debug for Peer<As, To, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Peer")
            .field("in_flight", &self.pending.len())
            .field("working", &self.working)
            .finish_non_exhaustive()
    }
}

/// The number of this side's request an id is.
fn number(id: &RawValue) -> Option<u64> {
    id.get().parse().ok()
}

/// An answer to what is no request.
fn refuse<R, N, T>(code: i64, message: &str) -> Event<R, N, T> {
    Event::Send(wire::error(None, &Error::new(code, message)))
}

/// The error a call that was not read is answered with, its `data` what was wrong.
fn unread(why: Unread) -> Error {
    match why {
        Unread::Method => Error::new(METHOD_NOT_FOUND, "Method not found"),
        Unread::Params(why) => Error {
            data: Some(serde_json::Value::String(why)),
            ..Error::new(INVALID_PARAMS, "Invalid params")
        },
    }
}
