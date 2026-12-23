//! JSON-RPC 2.0's messages as they are on the wire: what a text holds, told apart without reading
//! `params` or `result`, which are kept as the text they are until their type is known; and the
//! texts of the messages sent.

use super::error::{Error, INTERNAL_ERROR};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The id of the other side's request: a string, a number or `null`, kept as it was written, so
/// that the answer carries the same.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Id(Box<RawValue>);

impl Id {
    /// The id in this JSON; `None` for a value no id may be.
    pub(super) fn of(raw: &RawValue) -> Option<Self> {
        match raw.get().as_bytes().first()? {
            // A string written with escapes is the string it stands for.
            b'"' if raw.get().contains('\\') => {
                let text: String = serde_json::from_str(raw.get()).ok()?;
                serde_json::value::to_raw_value(&text).ok().map(Self)
            }
            b'"' | b'-' | b'0'..=b'9' | b'n' => Some(Self(raw.to_owned())),
            _ => None,
        }
    }

    /// The id as JSON.
    #[must_use]
    pub fn as_json(&self) -> &str {
        self.0.get()
    }
}

impl PartialEq for Id {
    fn eq(&self, other: &Self) -> bool {
        self.as_json() == other.as_json()
    }
}

impl Eq for Id {}

impl PartialOrd for Id {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Id {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_json().cmp(other.as_json())
    }
}

impl std::hash::Hash for Id {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_json().hash(state);
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_json())
    }
}

/// A text received: one message, or a batch of them.
pub(super) enum Frame<'a> {
    One(Message<'a>),
    Many(Vec<Message<'a>>),
    /// It is not JSON.
    NotJson,
}

/// One message.
pub(super) enum Message<'a> {
    Request {
        id: Id,
        method: Cow<'a, str>,
        params: Option<&'a RawValue>,
    },
    Notification {
        method: Cow<'a, str>,
        params: Option<&'a RawValue>,
    },
    /// An answer to the request with this id.
    Answer {
        id: Option<&'a RawValue>,
        outcome: Outcome<'a>,
    },
    /// No message at all; the id of the request it was meant to be, where it has one.
    Invalid { id: Option<Id> },
    /// Neither a call nor an answer, but it names this id: a request without its method, or an
    /// answer without its result.
    Bare { id: &'a RawValue },
}

/// What a request came to.
pub(super) enum Outcome<'a> {
    Result(&'a RawValue),
    Error(Error),
    /// Neither, or both.
    Unclear(&'static str),
}

impl<'a> Frame<'a> {
    pub(super) fn read(text: &'a str) -> Self {
        if text.trim_start().starts_with('[') {
            return serde_json::from_str::<Vec<&RawValue>>(text).map_or(Self::NotJson, |all| {
                Self::Many(all.into_iter().map(|m| Message::read(m.get())).collect())
            });
        }
        match serde_json::from_str::<Parts<'a>>(text) {
            Ok(parts) => Self::One(parts.message()),
            // The parts of a message were not there; whether the text is JSON is told apart.
            Err(_) if serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok() => {
                Self::One(Message::Invalid { id: None })
            }
            Err(_) => Self::NotJson,
        }
    }
}

impl<'a> Message<'a> {
    fn read(text: &'a str) -> Self {
        // An array in a batch is no message, though serde would read its items as the members.
        if !text.starts_with('{') {
            return Self::Invalid { id: None };
        }
        serde_json::from_str::<Parts<'a>>(text).map_or(Self::Invalid { id: None }, Parts::message)
    }
}

/// A message's members, each the text it is. A member that is there and `null` is told from one
/// that is not there.
#[derive(Deserialize)]
#[serde(expecting = "a message")]
struct Parts<'a> {
    #[serde(borrow, default, deserialize_with = "there")]
    jsonrpc: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "there")]
    id: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "there")]
    method: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "there")]
    params: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "there")]
    result: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "there")]
    error: Option<&'a RawValue>,
}

fn there<'de: 'a, 'a, D: serde::Deserializer<'de>>(d: D) -> Result<Option<&'a RawValue>, D::Error> {
    <&RawValue>::deserialize(d).map(Some)
}

impl<'a> Parts<'a> {
    fn message(self) -> Message<'a> {
        let id = self.id.and_then(Id::of);
        let versioned = self.jsonrpc.is_some_and(|v| v.get() == "\"2.0\"");
        let Some(method) = self.method else {
            // An answer to one of this side's requests is no request to be answered.
            return match (self.result, self.error, self.id) {
                (None, None, Some(id)) => Message::Bare { id },
                (None, None, None) => Message::Invalid { id: None },
                (result, error, _) => Message::Answer {
                    id: self.id,
                    outcome: outcome(versioned, result, error),
                },
            };
        };
        let params = self.params.filter(|p| p.get() != "null");
        let structured = params.is_none_or(|p| p.get().starts_with(['{', '[']));
        match (string(method), id, self.id) {
            (Some(method), Some(id), _) if versioned && structured => {
                Message::Request { id, method, params }
            }
            (Some(method), None, None) if versioned && structured => {
                Message::Notification { method, params }
            }
            (_, id, _) => Message::Invalid { id },
        }
    }
}

/// A string's text, borrowed where it has no escapes.
fn string(raw: &RawValue) -> Option<Cow<'_, str>> {
    let text = raw.get();
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    if inner.contains('\\') {
        serde_json::from_str(text).ok().map(Cow::Owned)
    } else {
        Some(Cow::Borrowed(inner))
    }
}

/// Why an answer that holds nothing is not read.
pub(super) const NEITHER: &str = "it holds neither a result nor an error";

fn outcome<'a>(
    versioned: bool,
    result: Option<&'a RawValue>,
    error: Option<&RawValue>,
) -> Outcome<'a> {
    match (result, error) {
        _ if !versioned => Outcome::Unclear("it is not a message of JSON-RPC 2.0"),
        (Some(result), None) => Outcome::Result(result),
        (None, Some(error)) => {
            let read = Some(error.get()).filter(|e| e.starts_with('{'));
            let read = serde_json::from_str(read.unwrap_or("null"));
            Outcome::Error(read.unwrap_or_else(|e: serde_json::Error| {
                let message = format!("an error that is no JSON-RPC error: {e}");
                Error {
                    data: serde_json::from_str(error.get()).ok(),
                    ..Error::new(INTERNAL_ERROR, message)
                }
            }))
        }
        (Some(_), Some(_)) => Outcome::Unclear("it holds both a result and an error"),
        (None, None) => Outcome::Unclear(NEITHER),
    }
}

/// What reads a value kept as text: the same that reads a whole text, so a type is read by one
/// piece of code.
pub(super) fn deserializer(
    raw: &RawValue,
) -> serde_json::Deserializer<serde_json::de::StrRead<'_>> {
    serde_json::Deserializer::from_str(raw.get())
}

/// The id at a property of a call's params.
pub(super) fn property(params: &RawValue, name: &str) -> Option<Id> {
    let all: BTreeMap<Cow<'_, str>, &RawValue> = serde_json::from_str(params.get()).ok()?;
    all.get(name).and_then(|raw| Id::of(raw))
}

/// A call as it is sent; with no id, a notification.
#[derive(Serialize)]
struct Call<'a, P> {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    method: &'a str,
    params: &'a P,
}

/// A call's text. Params that are not there (`None`, `()`) are left out: JSON-RPC has no `null`
/// params.
pub(super) fn call(
    id: Option<u64>,
    method: &str,
    params: &impl Serialize,
) -> Result<String, serde_json::Error> {
    let mut text = serde_json::to_string(&Call {
        jsonrpc: "2.0",
        id,
        method,
        params,
    })?;
    if let Some(end) = text.strip_suffix(",\"params\":null}").map(str::len) {
        text.truncate(end);
        text.push('}');
    }
    Ok(text)
}

/// An answer as it is sent; with no id, `null`: the request it answers could not be told.
#[derive(Serialize)]
struct Answered<'a, R> {
    jsonrpc: &'static str,
    id: Option<&'a Id>,
    #[serde(flatten)]
    outcome: Said<'a, R>,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Said<'a, R> {
    Result(&'a R),
    Error(&'a Error),
}

/// The text of a result.
pub(super) fn result(id: &Id, result: &impl Serialize) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Answered {
        jsonrpc: "2.0",
        id: Some(id),
        outcome: Said::Result(result),
    })
}

/// The text of an error.
pub(super) fn error(id: Option<&Id>, error: &Error) -> String {
    let said = Answered::<()> {
        jsonrpc: "2.0",
        id,
        outcome: Said::Error(error),
    };
    // A code, a text and a JSON value are always written.
    serde_json::to_string(&said).unwrap_or_default()
}
