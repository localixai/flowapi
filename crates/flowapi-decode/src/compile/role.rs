//! What each keyword is to a decoder, matched without `_` (G2): a check it compiles, or an
//! annotation it reads past. Every keyword of 2020-12 that asserts is checked.

use crate::ir::Bound;
use flowapi::schema::Keyword;

/// A keyword's part in a decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// Says nothing about which values are valid (2020-12 meta-data, content and format
    /// annotations, the core's identifiers, an unknown keyword).
    Annotation,
    /// `$dynamicRef`.
    DynamicRef,
    /// Read with the keyword it belongs to (`then`, `else`, `minContains`, `maxContains`);
    /// alone it means nothing.
    Partner,
    Type,
    Enum,
    Const,
    Pattern,
    UniqueItems,
    Required,
    DependentRequired,
    Bound(Bound),
    Size(Size),
    Ref,
    /// A list of schemas.
    List(List),
    /// One schema.
    One(One),
    /// An object of schemas by name or pattern.
    Map(Map),
}

/// A count a keyword bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Size {
    MinLength,
    MaxLength,
    MinItems,
    MaxItems,
    MinProperties,
    MaxProperties,
}

/// A keyword whose value is a list of schemas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum List {
    AllOf,
    AnyOf,
    OneOf,
    PrefixItems,
}

/// A keyword whose value is one schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum One {
    Not,
    If,
    Items,
    Contains,
    AdditionalProperties,
    PropertyNames,
    UnevaluatedProperties,
    UnevaluatedItems,
}

/// A keyword whose value maps names to schemas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Map {
    Properties,
    PatternProperties,
    DependentSchemas,
}

/// The role of a keyword of JSON Schema 2020-12, the one dialect decoders read. A word an
/// earlier draft defined and 2020-12 does not (`dependencies`, `additionalItems`,
/// `$recursiveRef`) is an unknown keyword there, so an annotation.
pub(super) fn role(keyword: Keyword) -> Role {
    match keyword {
        Keyword::Schema
        | Keyword::Id
        | Keyword::Anchor
        | Keyword::DynamicAnchor
        | Keyword::Vocabulary
        | Keyword::Comment
        | Keyword::Defs
        | Keyword::Dependencies
        | Keyword::AdditionalItems
        | Keyword::RecursiveRef
        | Keyword::RecursiveAnchor
        | Keyword::Format
        | Keyword::ContentEncoding
        | Keyword::ContentMediaType
        | Keyword::ContentSchema
        | Keyword::Title
        | Keyword::Description
        | Keyword::Default
        | Keyword::Deprecated
        | Keyword::ReadOnly
        | Keyword::WriteOnly
        | Keyword::Examples
        | Keyword::Discriminator
        | Keyword::Xml
        | Keyword::ExternalDocs
        | Keyword::Example
        | Keyword::Nullable
        | Keyword::Extension
        | Keyword::Unknown => Role::Annotation,
        Keyword::DynamicRef => Role::DynamicRef,
        Keyword::UnevaluatedItems => Role::One(One::UnevaluatedItems),
        Keyword::UnevaluatedProperties => Role::One(One::UnevaluatedProperties),
        Keyword::Then | Keyword::Else | Keyword::MinContains | Keyword::MaxContains => {
            Role::Partner
        }
        Keyword::Type => Role::Type,
        Keyword::Enum => Role::Enum,
        Keyword::Const => Role::Const,
        Keyword::Pattern => Role::Pattern,
        Keyword::UniqueItems => Role::UniqueItems,
        Keyword::Required => Role::Required,
        Keyword::DependentRequired => Role::DependentRequired,
        Keyword::Minimum => Role::Bound(Bound::Minimum),
        Keyword::ExclusiveMinimum => Role::Bound(Bound::ExclusiveMinimum),
        Keyword::Maximum => Role::Bound(Bound::Maximum),
        Keyword::ExclusiveMaximum => Role::Bound(Bound::ExclusiveMaximum),
        Keyword::MultipleOf => Role::Bound(Bound::MultipleOf),
        Keyword::MinLength => Role::Size(Size::MinLength),
        Keyword::MaxLength => Role::Size(Size::MaxLength),
        Keyword::MinItems => Role::Size(Size::MinItems),
        Keyword::MaxItems => Role::Size(Size::MaxItems),
        Keyword::MinProperties => Role::Size(Size::MinProperties),
        Keyword::MaxProperties => Role::Size(Size::MaxProperties),
        Keyword::Ref => Role::Ref,
        Keyword::AllOf => Role::List(List::AllOf),
        Keyword::AnyOf => Role::List(List::AnyOf),
        Keyword::OneOf => Role::List(List::OneOf),
        Keyword::PrefixItems => Role::List(List::PrefixItems),
        Keyword::Not => Role::One(One::Not),
        Keyword::If => Role::One(One::If),
        Keyword::Items => Role::One(One::Items),
        Keyword::Contains => Role::One(One::Contains),
        Keyword::AdditionalProperties => Role::One(One::AdditionalProperties),
        Keyword::PropertyNames => Role::One(One::PropertyNames),
        Keyword::Properties => Role::Map(Map::Properties),
        Keyword::PatternProperties => Role::Map(Map::PatternProperties),
        Keyword::DependentSchemas => Role::Map(Map::DependentSchemas),
    }
}
