use recite_core::{Diagnostic, DiagnosticCode, SourceSpan, schema::ConditionReturnType};

use super::calls::{CallContract, CallDiagnostics};
use super::{compiler_diagnostic, diagnostic_contract, integer_argument, string_argument};

const WRONG_CONDITION_RETURN_TYPE: DiagnosticCode =
    DiagnosticCode::new_static("RECITE_VALIDATE038");
const UNKNOWN_AVAILABILITY_REASON_OVERRIDE: DiagnosticCode =
    DiagnosticCode::new_static("RECITE_VALIDATE039");
const PARAMETERIZED_AVAILABILITY_REASON_OVERRIDE: DiagnosticCode =
    DiagnosticCode::new_static("RECITE_VALIDATE040");
const AVAILABILITY_REASON_WITHOUT_REQUIREMENT: DiagnosticCode =
    DiagnosticCode::new_static("RECITE_VALIDATE041");

const CONDITION_DEPTH_EXCEEDED: DiagnosticCode = DiagnosticCode::new_static("RECITE_VALIDATE050");

pub(crate) const CONDITION_CALLS: CallDiagnostics = CallDiagnostics {
    noun: "condition",
    unknown_function: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE034"),
        presentation_id: "diagnostic-validate-034",
        help_id: Some("diagnostic-validate-034-help"),
    },
    wrong_arity: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE035"),
        presentation_id: "diagnostic-validate-035",
        help_id: Some("diagnostic-validate-035-help"),
    },
    wrong_argument_type: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE036"),
        presentation_id: "diagnostic-validate-036",
        help_id: None,
    },
    invalid_argument_value: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE037"),
        presentation_id: "diagnostic-validate-037",
        help_id: Some("diagnostic-validate-037-help"),
    },
};

pub(crate) fn condition_depth_exceeded(span: SourceSpan) -> Diagnostic {
    let limit = recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH;
    compiler_diagnostic(
        diagnostic_contract(&CONDITION_DEPTH_EXCEEDED, "diagnostic-validate-050"),
        format!("condition exceeds the boolean nesting limit of {limit}"),
        span,
        [("limit".to_owned(), integer_argument(limit))],
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConditionReturnRequirement {
    Bool,
    Enum,
}

impl ConditionReturnRequirement {
    const fn presentation_id(self) -> &'static str {
        match self {
            Self::Bool => "diagnostic-validate-038-bool",
            Self::Enum => "diagnostic-validate-038-enum",
        }
    }

    const fn compatibility_label(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Enum => "enum",
        }
    }
}

pub(crate) fn wrong_condition_return_type(
    function: &str,
    expected: ConditionReturnRequirement,
    actual: &ConditionReturnType,
    span: SourceSpan,
) -> Diagnostic {
    compiler_diagnostic(
        diagnostic_contract(&WRONG_CONDITION_RETURN_TYPE, expected.presentation_id()),
        format!(
            "condition `{function}` returns {}, but {} is required",
            display_condition_return_type(actual),
            expected.compatibility_label(),
        ),
        span,
        vec![
            ("function".to_owned(), string_argument(function)),
            (
                "actual".to_owned(),
                string_argument(display_condition_return_type(actual)),
            ),
        ],
    )
}

pub(crate) fn unknown_availability_reason_override(reason: &str, span: SourceSpan) -> Diagnostic {
    compiler_diagnostic(
        diagnostic_contract(
            &UNKNOWN_AVAILABILITY_REASON_OVERRIDE,
            "diagnostic-validate-039",
        ),
        format!("unknown availability reason `{reason}`"),
        span,
        vec![("reason".to_owned(), string_argument(reason))],
    )
    .with_help_presentation(super::auxiliary_presentation(
        "diagnostic-validate-039-help",
        [],
    ))
}

pub(crate) fn parameterized_availability_reason_override(
    reason: &str,
    span: SourceSpan,
) -> Diagnostic {
    compiler_diagnostic(
        diagnostic_contract(
            &PARAMETERIZED_AVAILABILITY_REASON_OVERRIDE,
            "diagnostic-validate-040",
        ),
        format!("availability reason override `{reason}` must be parameterless"),
        span,
        vec![("reason".to_owned(), string_argument(reason))],
    )
    .with_help_presentation(super::auxiliary_presentation(
        "diagnostic-validate-040-help",
        [],
    ))
}

pub(crate) fn availability_reason_without_requirement(
    reason: &str,
    span: SourceSpan,
) -> Diagnostic {
    compiler_diagnostic(
        diagnostic_contract(
            &AVAILABILITY_REASON_WITHOUT_REQUIREMENT,
            "diagnostic-validate-041",
        ),
        format!("availability reason `{reason}` requires a choice requires=(...) clause"),
        span,
        vec![("reason".to_owned(), string_argument(reason))],
    )
}

fn display_condition_return_type(return_type: &ConditionReturnType) -> String {
    match return_type {
        ConditionReturnType::Bool => "bool".to_owned(),
        ConditionReturnType::Enum(name) => format!("enum:{name}"),
    }
}
