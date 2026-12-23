//! A message read in one pass over its text. A call: when `jsonrpc`, the `id` of a request and `method` come
//! before `params`, as peers write them, `params` are read into the method's type where they stand.
//! A result: the text it is, for the request it answers to read. Any other text is left to `wire.rs`, which reads the message first and `params` after it, and
//! says what is wrong with one that is no call of this side.

use super::side::{Call, Side, Ticket, Unread};
use super::wire::Id;
use serde::de::{
    DeserializeSeed, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use serde_json::value::RawValue;
use std::marker::PhantomData;

/// A message read.
pub(super) enum Read<'a, As: Side> {
    Request(Id, As::Request),
    Notification(As::Notification),
    /// A result, and the id of the request it answers.
    Result(&'a RawValue, &'a RawValue),
}

/// The message in this text; `None` when it is not one that can be read so.
pub(super) fn read<As: Side>(text: &str) -> Option<Read<'_, As>> {
    let mut text = serde_json::Deserializer::from_str(text);
    let call = text.deserialize_map(Message(PhantomData::<As>)).ok()?;
    text.end().ok()?;
    Some(call)
}

struct Message<As>(PhantomData<As>);

impl<'de, As: Side> Visitor<'de> for Message<As> {
    type Value = Read<'de, As>;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a message")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Read<'de, As>, A::Error> {
        let other = || A::Error::custom("not a message to be read in one pass");
        let (mut version, mut id, mut method, mut read) = (None, None, None, None);
        while let Some(key) = map.next_key::<&str>()? {
            let again = match key {
                "jsonrpc" => version.replace(map.next_value::<&str>()?).is_some(),
                "id" if read.is_none() => id.replace(map.next_value::<&RawValue>()?).is_some(),
                "method" if read.is_none() => method.replace(map.next_value::<&str>()?).is_some(),
                "params" => {
                    let method = method.ok_or_else(other)?;
                    let params = map.next_value_seed(Params::<As> {
                        method,
                        id,
                        side: PhantomData,
                    })?;
                    read.replace(params).is_some()
                }
                "result" if method.is_none() => {
                    let id = id.ok_or_else(other)?;
                    read.replace(Read::Result(id, map.next_value()?)).is_some()
                }
                "id" | "method" | "result" | "error" => return Err(other()),
                _ => {
                    map.next_value::<IgnoredAny>()?;
                    false
                }
            };
            if again {
                return Err(other());
            }
        }
        read.filter(|_| version == Some("2.0")).ok_or_else(other)
    }
}

/// The params of a method: of a request, when an id came before them.
struct Params<'a, As> {
    method: &'a str,
    id: Option<&'a RawValue>,
    side: PhantomData<As>,
}

impl<'de, As: Side> DeserializeSeed<'de> for Params<'_, As> {
    type Value = Read<'de, As>;

    fn deserialize<D: Deserializer<'de>>(self, params: D) -> Result<Read<'de, As>, D::Error> {
        let call = Call {
            method: self.method,
            params: Some(Structured(params)),
        };
        let read = match self.id {
            Some(id) => {
                let id = Id::of(id).ok_or_else(|| D::Error::custom("no id"))?;
                let to = Ticket {
                    id: id.clone(),
                    batch: None,
                };
                As::request(call, to).map(|request| Read::Request(id, request))
            }
            None => As::notification(call).map(Read::Notification),
        };
        read.map_err(|why| match why {
            Unread::Method => D::Error::custom("no such method"),
            Unread::Params(why) => D::Error::custom(why),
        })
    }
}

/// `params` as JSON-RPC has them, an object or an array (`null` stands for none): any other value
/// is refused whatever the method's type takes, and the text left to `wire.rs` to answer.
struct Structured<D>(D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Structured<D> {
    type Error = D::Error;
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_any(Structured(v))
    }
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_option(Structured(v))
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
        unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Structured<V> {
    type Value = V::Value;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.expecting(f)
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.0.visit_map(map)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.0.visit_seq(seq)
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_unit()
    }
    fn visit_none<E: serde::de::Error>(self) -> Result<V::Value, E> {
        self.0.visit_none()
    }
    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<V::Value, D::Error> {
        self.0.visit_some(Structured(d))
    }
}
