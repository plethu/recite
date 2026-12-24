//! Shared inline-markup parsing and validation policy.
//!
//! The compiler and catalogue boundary use the same tag parser.  The compiler
//! validates a source value against the schema; translated values validate the
//! contract authored by their `msgid` (tag names, balance, and attributes).

use std::ops::Range;

use crate::{schema::MarkupDefinition, schema::ProjectSchema};

mod tags;
mod translation;

pub use tags::{DeclaredTags, closing_bracket, is_tag, is_tag_name_char};
pub use translation::{
    MarkupTranslationError, validate_declared_markup_translation, validate_markup_translation,
};

use tags::{ParsedTag, all_tags, parse_tags};

/// Whether a parsed markup tag opens or closes a tagged span.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MarkupTagKind {
    Open,
    Close,
}

/// The structural reason an inline-markup tag is unbalanced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarkupUnbalancedKind {
    MissingClosingBracket,
    Standalone,
    NoOpening,
    Mismatch { expected: String },
}

/// A source markup validation issue with byte ranges relative to the value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarkupValidationIssue {
    UnknownTag {
        tag: String,
        span: Range<usize>,
    },
    UnbalancedTag {
        tag: String,
        span: Range<usize>,
        kind: MarkupUnbalancedKind,
        related_opening: Option<Range<usize>>,
    },
    MissingClosingTag {
        tag: String,
        span: Range<usize>,
    },
    InvalidNesting {
        parent: String,
        child: String,
        child_span: Range<usize>,
        parent_span: Range<usize>,
    },
}

/// Validate source inline markup against the schema's declared tag policy.
pub fn validate_markup(source: &str, schema: &ProjectSchema) -> Vec<MarkupValidationIssue> {
    let parsed = parse_tags(source, |name| schema.markup.contains_key(name));
    let mut issues = parsed.issue.into_iter().collect::<Vec<_>>();
    let mut open_tags = Vec::<(&ParsedTag, &MarkupDefinition)>::new();

    for tag in &parsed.tags {
        let Some(definition) = schema.markup.get(&tag.name) else {
            issues.push(MarkupValidationIssue::UnknownTag {
                tag: tag.name.clone(),
                span: tag.span.clone(),
            });
            continue;
        };

        match tag.kind {
            MarkupTagKind::Open => {
                if let Some((parent, _)) = open_tags
                    .iter()
                    .rev()
                    .find(|(_, definition)| !definition.allows_nesting)
                {
                    issues.push(MarkupValidationIssue::InvalidNesting {
                        parent: parent.name.clone(),
                        child: tag.name.clone(),
                        child_span: tag.span.clone(),
                        parent_span: parent.span.clone(),
                    });
                }

                if definition.requires_closing {
                    open_tags.push((tag, definition));
                }
            }
            MarkupTagKind::Close => {
                if !definition.requires_closing {
                    issues.push(MarkupValidationIssue::UnbalancedTag {
                        tag: tag.name.clone(),
                        span: tag.span.clone(),
                        kind: MarkupUnbalancedKind::Standalone,
                        related_opening: None,
                    });
                    continue;
                }

                let Some((opening, _)) = open_tags.last() else {
                    issues.push(MarkupValidationIssue::UnbalancedTag {
                        tag: tag.name.clone(),
                        span: tag.span.clone(),
                        kind: MarkupUnbalancedKind::NoOpening,
                        related_opening: None,
                    });
                    continue;
                };

                if opening.name == tag.name {
                    open_tags.pop();
                } else {
                    issues.push(MarkupValidationIssue::UnbalancedTag {
                        tag: tag.name.clone(),
                        span: tag.span.clone(),
                        kind: MarkupUnbalancedKind::Mismatch {
                            expected: opening.name.clone(),
                        },
                        related_opening: Some(opening.span.clone()),
                    });
                }
            }
        }
    }

    issues.extend(
        open_tags
            .into_iter()
            .map(|(tag, _)| MarkupValidationIssue::MissingClosingTag {
                tag: tag.name.clone(),
                span: tag.span.clone(),
            }),
    );
    issues
}

/// Brackets around a name that isn't ASCII and that the schema doesn't declare. They're plain text,
/// though they may have been meant as a tag.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct UndeclaredMarkup {
    pub name: String,
    pub span: Range<usize>,
    /// Whether these brackets open a span that others with the same name close.
    pub opens_pair: bool,
}

/// Finds the brackets in `source` that [`validate_markup`] reads as plain text because of their
/// name.
#[must_use]
pub fn undeclared_markup(source: &str, schema: &ProjectSchema) -> Vec<UndeclaredMarkup> {
    let declared = |name: &str| schema.markup.contains_key(name);
    let tags = all_tags(source).tags;
    tags.iter()
        .enumerate()
        .filter(|(_, tag)| !is_tag(&tag.name, declared))
        .map(|(index, tag)| UndeclaredMarkup {
            name: tag.name.clone(),
            span: tag.span.clone(),
            opens_pair: tag.kind == MarkupTagKind::Open
                && tags[index + 1..]
                    .iter()
                    .any(|later| later.kind == MarkupTagKind::Close && later.name == tag.name),
        })
        .collect()
}
