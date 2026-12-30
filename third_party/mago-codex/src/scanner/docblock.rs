use mago_allocator::Arena;
use mago_phpdoc_syntax::PHPDocParser;
use mago_phpdoc_syntax::cst::AssertSubject;
use mago_phpdoc_syntax::cst::Document;
use mago_phpdoc_syntax::cst::Element;
use mago_phpdoc_syntax::cst::ParamTagValue;
use mago_phpdoc_syntax::cst::Tag;
use mago_phpdoc_syntax::cst::TagValue;
use mago_phpdoc_syntax::cst::TagVendor;
use mago_phpdoc_syntax::cst::TypelessParamTagValue;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Trivia;
use mago_syntax_core::cst::Sequence;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::metadata::flags::MetadataFlags;
use crate::scanner::Context;

const VENDORS_BY_ASCENDING_TRUST: [Option<TagVendor>; 5] =
    [None, Some(TagVendor::Phan), Some(TagVendor::PhpStan), Some(TagVendor::Psalm), Some(TagVendor::Mago)];

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum HookParamTag<'arena> {
    Typed(ParamTagValue<'arena>),
    Typeless(TypelessParamTagValue<'arena>),
}

impl<'arena> HookParamTag<'arena> {
    #[must_use]
    pub fn get_type(&self) -> Option<&'arena Type<'arena>> {
        match self {
            HookParamTag::Typed(value) => Some(value.r#type),
            HookParamTag::Typeless(_) => None,
        }
    }
}

impl HasSpan for HookParamTag<'_> {
    fn span(&self) -> Span {
        match self {
            HookParamTag::Typed(value) => value.span(),
            HookParamTag::Typeless(value) => value.span(),
        }
    }
}

pub fn parse_docblock<'arena, A>(context: &Context<'_, 'arena, A>, node: impl HasSpan) -> Option<Document<'arena>>
where
    A: Arena,
{
    let docblock = context.get_docblock(node)?;

    Some(parse_docblock_trivia(context, docblock))
}

pub fn parse_docblock_trivia<'arena, A>(
    context: &Context<'_, 'arena, A>,
    docblock: &'arena Trivia<'arena>,
) -> Document<'arena>
where
    A: Arena,
{
    parse_phpdoc(context.arena, docblock.value, docblock.span)
}

/// Parses a docblock without the tags phpdoc-parser rejects.
///
/// Pun: PHPStan reads an `InvalidTagValueNode` for a tag phpdoc-parser cannot parse, so a parameter, return or
/// variable keeps its native type. Mago's parser reads some of those, such as `A|B&C`, which phpdoc-parser rejects
/// because a union or an intersection holds only atomic types. The tags `pun_phpstan::phpdoc::tags()` (the port
/// the `phpDoc.parseError` rule reads) finds invalid are left out, matched by line and name.
pub fn parse_phpdoc<'arena, A>(arena: &'arena A, content: &'arena [u8], span: Span) -> Document<'arena>
where
    A: Arena,
{
    let document = PHPDocParser::parse_without_trivia(arena, content, span);
    if document.tags().next().is_none() {
        return document;
    }

    let Some(tags) = pun_phpstan::phpdoc::tags(content) else {
        return document;
    };
    let invalid: Vec<(usize, &[u8])> = tags
        .iter()
        .filter(|tag| matches!(tag.value, pun_phpstan::phpdoc::TagValue::Invalid(..)))
        .map(|tag| (tag.line, tag.name.as_bytes().strip_prefix(b"@").unwrap_or(tag.name.as_bytes())))
        .collect();
    if invalid.is_empty() {
        return document;
    }

    let is_invalid = |tag: &Tag<'_>| {
        let offset = (tag.at.start.offset.saturating_sub(span.start.offset) as usize).min(content.len());
        let line = memchr::memchr_iter(b'\n', &content[..offset]).count() + 1;

        invalid.contains(&(line, tag.name.value))
    };
    let elements = document.elements.iter().filter(|element| !matches!(element, Element::Tag(tag) if is_invalid(tag)));

    Document { elements: Sequence::from_slice(arena.alloc_slice_fill_iter(elements.copied())), ..document }
}

pub fn find_most_trusted_tag<'arena, T>(
    document: &Document<'arena>,
    mut extract: impl FnMut(&'arena Tag<'arena>) -> Option<T>,
) -> Option<T> {
    let mut selected: Option<(Option<TagVendor>, T)> = None;
    for tag in document.tags() {
        if selected.as_ref().is_some_and(|(vendor, _)| tag.vendor < *vendor) {
            continue;
        }

        if let Some(value) = extract(tag) {
            selected = Some((tag.vendor, value));
        }
    }

    selected.map(|(_, value)| value)
}

/// Applies a docblock tag shared by every declaration metadata kind.
///
/// Returns whether the tag was handled.
#[inline]
pub fn apply_docblock_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    flag: MetadataFlags,
    value: bool,
) {
    flags.set(flag, value);
    explicit_docblock_flags.insert(flag);
}

#[inline]
pub fn apply_common_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    let (flag, enabled) = match value {
        TagValue::Deprecated(_) => (MetadataFlags::DEPRECATED, true),
        TagValue::NotDeprecated(_) => (MetadataFlags::DEPRECATED, false),
        TagValue::Internal(_) => (MetadataFlags::INTERNAL, true),
        TagValue::Experimental(_) => (MetadataFlags::EXPERIMENTAL, true),
        TagValue::Api(_) => (MetadataFlags::API, true),
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, enabled);

    true
}

#[inline]
pub fn apply_function_like_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    if apply_common_metadata_flag(flags, explicit_docblock_flags, value) {
        return true;
    }

    let (flag, enabled) = match value {
        TagValue::Pure(_) => (MetadataFlags::PURE, true),
        TagValue::Impure(_) => (MetadataFlags::PURE, false),
        TagValue::ExternalMutationFree(_) => (MetadataFlags::EXTERNAL_MUTATION_FREE, true),
        TagValue::MustUse(_) => (MetadataFlags::MUST_USE, true),
        TagValue::NoNamedArguments(_) => (MetadataFlags::NO_NAMED_ARGUMENTS, true),
        TagValue::SuspendsFiber(_) => (MetadataFlags::SUSPENDS_FIBER, true),
        TagValue::MutationFree(_) => {
            apply_docblock_flag(flags, explicit_docblock_flags, MetadataFlags::MUTATION_FREE, true);
            apply_docblock_flag(flags, explicit_docblock_flags, MetadataFlags::EXTERNAL_MUTATION_FREE, true);

            return true;
        }
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, enabled);

    true
}

#[inline]
pub fn apply_class_like_metadata_flag(
    flags: &mut MetadataFlags,
    explicit_docblock_flags: &mut MetadataFlags,
    value: &TagValue<'_>,
) -> bool {
    if apply_common_metadata_flag(flags, explicit_docblock_flags, value) {
        return true;
    }

    let flag = match value {
        TagValue::ConsistentConstructor(_) => MetadataFlags::CONSISTENT_CONSTRUCTOR,
        TagValue::ConsistentTemplates(_) => MetadataFlags::CONSISTENT_TEMPLATES,
        TagValue::NoNamedArguments(_) => MetadataFlags::NO_NAMED_ARGUMENTS,
        _ => return false,
    };

    apply_docblock_flag(flags, explicit_docblock_flags, flag, true);

    true
}

pub fn for_each_tag_by_ascending_trust<'arena>(
    document: &Document<'arena>,
    mut apply: impl FnMut(&'arena Tag<'arena>),
) {
    for vendor in VENDORS_BY_ASCENDING_TRUST {
        for tag in document.tags() {
            if tag.vendor == vendor {
                apply(tag);
            }
        }
    }
}

pub fn assertion_subject_word(subject: &AssertSubject<'_>) -> Word {
    match subject {
        AssertSubject::Parameter { variable } => word(variable.value),
        AssertSubject::Method { object, method, .. } => {
            concat_word!(assertion_subject_word(object).as_bytes(), b"->", method.value, b"()")
        }
        AssertSubject::Property { object, property, .. } => {
            concat_word!(assertion_subject_word(object).as_bytes(), b"->", property.value)
        }
    }
}
