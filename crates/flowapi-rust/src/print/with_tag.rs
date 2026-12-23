//! What writes a member that has no field for its tag, printed after `tagged.rs` when a union has
//! such a member (these lines left out), never compiled here.

/// A member with no field for its tag, written with it: one object, the tag first.
#[derive(Serialize)]
struct WithTag<'a, T> {
    #[serde(flatten)]
    tag: Tag,
    #[serde(flatten)]
    member: &'a T,
}

/// A property and the string at it.
struct Tag(&'static str, &'static str);

impl Serialize for Tag {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map([(self.0, self.1)])
    }
}
