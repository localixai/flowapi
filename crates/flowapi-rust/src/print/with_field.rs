//! What gives a member that has a field for the tag its tag again, printed after `tagged.rs` when
//! a union has such a member (these lines left out), never compiled here.

impl<'de, A: serde::de::MapAccess<'de>> Tagged<A> {
    /// Reads a member that has a field for the tag.
    fn with<T: Deserialize<'de>>(
        mut self,
        key: &'static str,
        tag: impl Into<std::borrow::Cow<'static, str>>,
    ) -> Result<T, A::Error> {
        self.tag = Some((key, tag.into()));
        self.without()
    }
}
