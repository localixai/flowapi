//! A JSON-RPC protocol in no input's terms and no language's: its methods by the side that
//! handles them, each a request with a result or a notification; its error codes with the type of
//! their `data`; its `_meta` keys with the types they ride on; the tolerance rules a decoder
//! applies; and the named types all of these point at, which the core's pipeline builds. Every
//! input (the ACP convention here; OpenRPC, MCP and LSP's meta model later) is read into it, and
//! every output is printed from it.

use flowapi::graph::Origin;
use flowapi::schema::Resource;

/// A type the protocol names: an index into [`Protocol::types`]. Only a reader makes one, for a
/// type it has added, so nothing in the model names a type the protocol does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeRef(u32);

impl TypeRef {
    /// The type at `index`; `None` past `u32::MAX` types.
    pub(crate) fn new(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self)
    }

    /// Its index in [`Protocol::types`].
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A named type: a schema the core builds into a type declared under this name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// The name: a `$defs` key, or one a reader made from where the schema is used.
    pub name: String,
    /// The schema, with the base URI and dialect it is read in.
    pub schema: Resource,
    /// The schema's `description`.
    pub docs: Option<String>,
    /// How settled it is.
    pub stability: Stability,
    /// Whether the document names it in `$defs`; `false` for a schema a reader named itself.
    pub defined: bool,
    /// Whether the document keeps it out of its documentation (`x-docs-ignore`): a routing union
    /// a method map replaces, not a type a user writes.
    pub internal: bool,
}

/// How settled a method or a type is, from least to most likely to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Stability {
    /// Part of the protocol.
    #[default]
    Stable,
    /// Not part of the protocol yet; it may change or go (ACP: a description that opens with
    /// `**UNSTABLE**`).
    Unstable,
    /// On its way out (`deprecated: true`).
    Deprecated,
}

/// The side that handles a message: it answers a request, or takes a notification.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// One named side (ACP's `agent`, `client`, `proxy`).
    Named(String),
    /// Either side (ACP's `protocol`, as `$/cancel_request`).
    Either,
}

impl Side {
    /// Whether a message handled by `self` and one handled by `other` could reach the same peer.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Either, _) | (_, Self::Either) => true,
            (Self::Named(a), Self::Named(b)) => a == b,
        }
    }
}

/// A method: one message a side handles under a name. A name may be both a request and a
/// notification on one side (ACP's `proxy/successor`): those are two methods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    /// Its name, the message's `method`.
    pub name: String,
    /// The side that handles it.
    pub side: Side,
    /// What is sent and what comes back.
    pub message: Message,
    /// What it does.
    pub docs: Option<String>,
    /// How settled it is: the least settled of its types.
    pub stability: Stability,
    /// Where the document defines it.
    pub at: Origin,
}

/// What a method sends and what comes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A call: it has an `id`, and the handler answers with a result or an error. A request
    /// without a result type cannot be built.
    Request(Request),
    /// A notification: no `id`, no answer.
    Notification(Params),
}

/// A request's types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// What it sends.
    pub params: Params,
    /// What a successful answer holds.
    pub result: TypeRef,
    /// What each partial result sent before the answer holds (LSP's `partialResult`); `None`
    /// where the protocol streams nothing (ACP).
    pub partial: Option<TypeRef>,
}

/// What a message's `params` holds. OpenRPC's by-position parameters will be a variant here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Params {
    /// The method takes none: `params` is left out (LSP's `shutdown`).
    Absent,
    /// One schema for the whole `params` value.
    Schema {
        /// Its type.
        ty: TypeRef,
        /// Whether `params` must be sent; when not, a message without it is read as `{}`.
        required: bool,
    },
}

/// An error code the protocol defines, with the type of its `data`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorCode {
    /// The code.
    pub code: i64,
    /// The message the code is sent with.
    pub message: String,
    /// The type of `data`; `None` where the code names none.
    pub data: Option<TypeRef>,
    /// Where the document defines it.
    pub at: Origin,
}

/// How a request is cancelled, as the protocol's own convention says: a reader sets it from the
/// convention its input format documents, never from what a schema looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cancellation {
    /// The notification either side sends to cancel a request it made (ACP's `$/cancel_request`).
    pub method: String,
    /// The property of its params that holds the request's id (ACP's `requestId`).
    pub id: String,
    /// The error code a cancelled request is answered with; `None` where the protocol names none.
    pub code: Option<i64>,
    /// Where the notification is defined.
    pub at: Origin,
}

/// A key of `_meta`, with each place it rides on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaKey {
    /// The key (`ai.localix/daemon`).
    pub key: String,
    /// Where it is sent, each with its value's type.
    pub places: Vec<MetaPlace>,
}

/// One place a `_meta` key rides on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaPlace {
    /// Where, in prose.
    pub on: String,
    /// The value's type.
    pub value: TypeRef,
    /// The types whose own `_meta` carries the key there.
    pub carriers: Vec<TypeRef>,
    /// Where the document defines the place.
    pub at: Origin,
}

/// How a decoder reads a property that does not hold what its schema says (ACP's
/// `x-deserialize-*`): the message is read anyway, the property as the rule says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// A value its schema refuses is read as the property's default (absent, for an optional
    /// one): `x-deserialize-default-on-error`.
    DefaultOnError,
    /// An array's items its schema refuses are dropped, the others kept:
    /// `x-deserialize-skip-invalid-items`.
    SkipInvalidItems,
    /// `null` is read as the property's default: `x-deserialize-default-on-null`.
    DefaultOnNull,
}

/// A tolerance rule on the property it governs. The core's types carry the [`Origin`] of the
/// schema they were read from, so a decoder finds the object's type by `object` and the property
/// by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tolerance {
    /// The rule.
    pub rule: Rule,
    /// The named type whose schema holds the property.
    pub within: TypeRef,
    /// The object schema whose `properties` holds it.
    pub object: Origin,
    /// The property's key.
    pub property: String,
    /// The property's schema, where the rule is written.
    pub schema: Origin,
}

/// What a peer does with its own state when a message arrives, as the document states it; kept
/// where it is written and not read further: no output uses it yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HintKind {
    /// ACP's `x-state`: the entities a message upserts, appends to, replaces or removes.
    State,
    /// ACP's `x-scope`: the entity a message belongs to, by the paths of its ids.
    Scope,
}

/// A state hint on the schema it is written on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// Which hint.
    pub kind: HintKind,
    /// The named type whose schema holds it.
    pub within: TypeRef,
    /// The schema it is written on.
    pub schema: Origin,
    /// Its value, as written.
    pub value: Origin,
}
