use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::asset as asset_contracts;
use recite_core::{
    Diagnostic, LineId, SourceSpan,
    ast::{Choice, Line, Statement},
};

use super::span::SourceSpanOwner;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceSpanError {
    FileMismatch,
    EndPrecedesStart,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum NonFiniteFloatOwner {
    ConditionArgument,
    EffectArgument,
    MetadataValue(String),
}

pub(crate) fn invalid_source_span(
    span: SourceSpan,
    owner: SourceSpanOwner,
    error: SourceSpanError,
) -> Diagnostic {
    let contract = match error {
        SourceSpanError::FileMismatch => &asset_contracts::INVALID_SOURCE_SPAN_FILE,
        SourceSpanError::EndPrecedesStart => &asset_contracts::INVALID_SOURCE_SPAN_ORDER,
    };
    contract.error(
        format!(
            "invalid source span for {}: {}",
            owner.compatibility_label(),
            display_source_span_error(error)
        ),
        span,
        arguments::Owner {
            owner: owner.presentation_token().to_owned(),
        },
    )
}

pub(crate) fn missing_choice_target(choice: &Choice) -> Diagnostic {
    asset_contracts::MISSING_CHOICE_TARGET
        .error(
            "choice must target a block or END before it can be compiled",
            choice.span.clone(),
            (),
        )
        .with_help_presentation(asset_contracts::MISSING_CHOICE_TARGET_HELP.presentation(()))
}

pub(crate) fn unsupported_line_child_statement(line: &Line, statement: &Statement) -> Diagnostic {
    let statement_kind = StatementKindToken::from_statement(statement);
    asset_contracts::UNSUPPORTED_LINE_CHILD.error(
        format!(
            "line `{}` contains a nested {} statement that v0 compiled prompts cannot represent",
            display_optional_line_id(line),
            statement_kind.as_str(),
        ),
        statement_span(statement).clone(),
        arguments::LineIdStatementKind {
            line_id: display_optional_line_id(line),
            statement_kind: statement_kind.as_str().to_owned(),
        },
    ).with_related_presentations(
        [asset_contracts::UNSUPPORTED_LINE_CHILD_RELATED.related(line.span.clone(), ())],
    ).with_help_presentation(asset_contracts::UNSUPPORTED_LINE_CHILD_HELP.presentation(()))
}

pub(crate) fn unsupported_choice_child_statement(
    choice: &Choice,
    statement: &Statement,
) -> Diagnostic {
    let statement_kind = StatementKindToken::from_statement(statement);
    asset_contracts::UNSUPPORTED_CHOICE_CHILD.error(
        format!(
            "choice `{}` contains a nested {} statement that v0 compiled choices cannot represent",
            display_optional_choice_id(choice),
            statement_kind.as_str(),
        ),
        statement_span(statement).clone(),
        arguments::ChoiceIdStatementKind {
            choice_id: display_optional_choice_id(choice),
            statement_kind: statement_kind.as_str().to_owned(),
        },
    ).with_related_presentations(
        [asset_contracts::UNSUPPORTED_CHOICE_CHILD_RELATED.related(choice.span.clone(), ())],
    ).with_help_presentation(asset_contracts::UNSUPPORTED_CHOICE_CHILD_HELP.presentation(()))
}

pub(crate) fn unknown_choice_echo_line(span: SourceSpan, line_id: &LineId) -> Diagnostic {
    asset_contracts::UNKNOWN_CHOICE_ECHO
        .error(
            format!("choice echo references unknown line id `{line_id}`"),
            span,
            arguments::LineId {
                line_id: line_id.to_string(),
            },
        )
        .with_help_presentation(asset_contracts::UNKNOWN_CHOICE_ECHO_HELP.presentation(()))
}

pub(crate) fn non_finite_float_value(span: SourceSpan, owner: NonFiniteFloatOwner) -> Diagnostic {
    match owner {
        NonFiniteFloatOwner::ConditionArgument => asset_contracts::NON_FINITE_FLOAT
            .error(
                "condition argument contains a non-finite float value",
                span,
                (),
            )
            .with_help_presentation(asset_contracts::NON_FINITE_FLOAT_HELP.presentation(())),
        NonFiniteFloatOwner::EffectArgument => asset_contracts::NON_FINITE_EFFECT_FLOAT
            .error(
                "effect argument contains a non-finite float value",
                span,
                (),
            )
            .with_help_presentation(asset_contracts::NON_FINITE_FLOAT_HELP.presentation(())),
        NonFiniteFloatOwner::MetadataValue(key) => asset_contracts::NON_FINITE_METADATA_FLOAT
            .error(
                format!("metadata value `{key}` contains a non-finite float value"),
                span,
                arguments::Key { key },
            )
            .with_help_presentation(asset_contracts::NON_FINITE_FLOAT_HELP.presentation(())),
    }
}

fn display_source_span_error(error: SourceSpanError) -> &'static str {
    match error {
        SourceSpanError::FileMismatch => "span file does not match source file",
        SourceSpanError::EndPrecedesStart => "span end precedes span start",
    }
}

fn display_optional_line_id(line: &Line) -> String {
    line.id
        .as_ref()
        .map_or_else(|| "<missing>".to_owned(), ToString::to_string)
}

fn display_optional_choice_id(choice: &Choice) -> String {
    choice
        .id
        .as_ref()
        .map_or_else(|| "<missing>".to_owned(), ToString::to_string)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StatementKindToken {
    Line,
    Choice,
    Divert,
    If,
    Match,
    Effect,
    Comment,
}

impl StatementKindToken {
    fn from_statement(statement: &Statement) -> Self {
        match statement {
            Statement::Line(_) => Self::Line,
            Statement::Choice(_) => Self::Choice,
            Statement::Divert(_) => Self::Divert,
            Statement::If(_) => Self::If,
            Statement::Match(_) => Self::Match,
            Statement::Effect(_) => Self::Effect,
            Statement::Comment(_) => Self::Comment,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Choice => "choice",
            Self::Divert => "divert",
            Self::If => "if",
            Self::Match => "match",
            Self::Effect => "effect",
            Self::Comment => "comment",
        }
    }
}

fn statement_span(statement: &Statement) -> &SourceSpan {
    match statement {
        Statement::Line(line) => &line.span,
        Statement::Choice(choice) => &choice.span,
        Statement::Divert(divert) => &divert.span,
        Statement::If(branch) => &branch.span,
        Statement::Match(branch) => &branch.span,
        Statement::Effect(effect) => &effect.span,
        Statement::Comment(comment) => &comment.span,
    }
}
