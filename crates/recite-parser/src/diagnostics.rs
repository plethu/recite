use recite_core::diagnostic_contracts::{arguments, parser as parser_contracts};
use recite_core::{Diagnostic, SourceSpan};

use crate::condition::{MAX_CONDITION_SYNTAX_NESTING, ParseError, ParseErrorKind};

pub(crate) fn expected_statement_or_prose(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE001.error(
        "expected a Recite statement header or indented prose",
        span,
        (),
    )
}

pub(crate) fn statement_before_block(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE002.error("statement appears before a block header", span, ())
}

pub(crate) fn missing_block_id(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE003.error("block header must include a block id", span, ())
}

pub(crate) fn empty_block_id(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE005.error("block id must not be empty", span, ())
}

pub(crate) fn mixed_indent(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE007.error("mixed indentation inside statement body", span, ())
}

pub(crate) fn malformed_header(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE008.error("malformed statement header field", span, ())
}

pub(crate) fn missing_divert_target(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE010.error("divert header must include a target", span, ())
}

pub(crate) fn malformed_divert_target(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE011.error("malformed divert target", span, ())
}

pub(crate) fn malformed_effect_missing_mode(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE012.error(
        "malformed effect statement: missing effect mode",
        span,
        arguments::Reason {
            reason: "missing_mode".to_owned(),
        },
    )
}

pub(crate) fn malformed_effect_invalid_mode(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE012.error(
        "malformed effect statement: expected deferred, immediate, or blocking",
        span,
        arguments::Reason {
            reason: "invalid_mode".to_owned(),
        },
    )
}

pub(crate) fn malformed_effect(error: ParseError) -> Diagnostic {
    let message = format!(
        "malformed effect statement: {}",
        error.compatibility_message()
    );
    match error.kind {
        ParseErrorKind::UnexpectedCharacter(character) => {
            parser_contracts::PARSE012_UNEXPECTED_CHARACTER.error(
                message,
                error.span,
                arguments::Character {
                    character: escaped_character(character),
                },
            )
        }
        kind => parser_contracts::PARSE012.error(
            message,
            error.span,
            arguments::Reason {
                reason: parse_reason(kind).to_owned(),
            },
        ),
    }
}

pub(crate) fn malformed_condition(error: ParseError) -> Diagnostic {
    let message = format!(
        "malformed condition expression: {}",
        error.compatibility_message()
    );
    match error.kind {
        ParseErrorKind::UnexpectedCharacter(character) => {
            parser_contracts::PARSE013_UNEXPECTED_CHARACTER.error(
                message,
                error.span,
                arguments::Character {
                    character: escaped_character(character),
                },
            )
        }
        ParseErrorKind::NestingLimitExceeded => parser_contracts::PARSE013_NESTING_LIMIT.error(
            message,
            error.span,
            arguments::Limit {
                limit: usize::from(MAX_CONDITION_SYNTAX_NESTING),
            },
        ),
        kind => parser_contracts::PARSE013.error(
            message,
            error.span,
            arguments::Reason {
                reason: parse_reason(kind).to_owned(),
            },
        ),
    }
}

pub(crate) fn trailing_choice_if(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE018
        .error(
            "old trailing choice if syntax is not valid Recite v1 syntax",
            span,
            (),
        )
        .with_registered_remediation_help()
}

pub(crate) fn header_prose(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE019
        .error("dialogue text is on the header line", span, ())
        .with_registered_remediation_help()
}

pub(crate) fn malformed_case(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE014.error("case header must include a variant or _", span, ())
}

pub(crate) fn misplaced_else(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE015.error(":else must immediately follow a sibling :if body", span, ())
}

pub(crate) fn misplaced_case(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE016.error(":case must appear inside a :match body", span, ())
}

pub(crate) fn prose_after_nested_statement(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE017.error(
        "prose cannot follow nested statements in the same body",
        span,
        (),
    )
}

pub(crate) fn plural_with_bind(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE021_WITH_BIND.error(
        "`plural=` names an input, so it can't share a line with `bind=`",
        span,
        (),
    )
}

pub(crate) fn plural_on_choice(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE021_ON_CHOICE.error(
        "`plural=` picks between a line's two forms, and a choice has one",
        span,
        (),
    )
}

pub(crate) fn misplaced_plural_form(span: SourceSpan) -> Diagnostic {
    parser_contracts::PARSE020.error(
        "a plural line has one body line followed directly by one `|` line",
        span,
        (),
    )
}

/// The `reason` selector for syntax errors without a dedicated presentation.
///
/// Both callers route unexpected characters to their own presentation, and
/// conditions route the nesting limit to theirs. Effect arguments do not nest,
/// so effects never report the nesting limit. Those arms keep the match total
/// rather than panicking, and resolve to the generic `*[other]` text.
fn parse_reason(kind: ParseErrorKind) -> &'static str {
    match kind {
        ParseErrorKind::UnexpectedCharacter(_) => "unexpected_character",
        ParseErrorKind::UnterminatedString => "unterminated_string",
        ParseErrorKind::InvalidFloat => "invalid_float",
        ParseErrorKind::InvalidInteger => "invalid_integer",
        ParseErrorKind::ExpectedFunctionCall => "expected_function_call",
        ParseErrorKind::ExpectedFunctionNameParen => "expected_function_name_paren",
        ParseErrorKind::ExpectedRightParen => "expected_right_paren",
        ParseErrorKind::ExpectedScalarArgument => "expected_scalar_argument",
        ParseErrorKind::PositionalAfterNamed => "positional_after_named",
        ParseErrorKind::UnexpectedTrailingTokens => "unexpected_trailing_tokens",
        ParseErrorKind::NestingLimitExceeded => "nesting_limit_exceeded",
    }
}

fn escaped_character(character: char) -> String {
    character.escape_debug().to_string()
}
