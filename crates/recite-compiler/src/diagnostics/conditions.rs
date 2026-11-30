use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::conditions as conditions_contracts;
use recite_core::{Diagnostic, DiagnosticContract, SourceSpan, schema::ConditionReturnType};

use super::calls::{CallContract, CallDiagnostics};

pub(crate) static CONDITION_CALLS: CallDiagnostics = CallDiagnostics {
    noun: "condition",
    unknown_function: CallContract {
        contract: &conditions_contracts::UNKNOWN_FUNCTION,
        help: Some(&conditions_contracts::UNKNOWN_FUNCTION_HELP),
    },
    wrong_arity: CallContract {
        contract: &conditions_contracts::WRONG_ARITY,
        help: Some(&conditions_contracts::WRONG_ARITY_HELP),
    },
    wrong_argument_type: CallContract {
        contract: &conditions_contracts::WRONG_ARGUMENT_TYPE,
        help: None,
    },
    invalid_argument_value: CallContract {
        contract: &conditions_contracts::INVALID_ARGUMENT_VALUE,
        help: Some(&conditions_contracts::INVALID_ARGUMENT_VALUE_HELP),
    },
};

pub(crate) fn condition_depth_exceeded(span: SourceSpan) -> Diagnostic {
    let limit = recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH;
    conditions_contracts::CONDITION_DEPTH_EXCEEDED.error(
        format!("condition exceeds the boolean nesting limit of {limit}"),
        span,
        arguments::Limit { limit },
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConditionReturnRequirement {
    Bool,
    Enum,
}

impl ConditionReturnRequirement {
    fn contract(self) -> &'static DiagnosticContract<arguments::FunctionActual> {
        match self {
            Self::Bool => &conditions_contracts::WRONG_RETURN_BOOL,
            Self::Enum => &conditions_contracts::WRONG_RETURN_ENUM,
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
    expected.contract().error(
        format!(
            "condition `{function}` returns {}, but {} is required",
            display_condition_return_type(actual),
            expected.compatibility_label(),
        ),
        span,
        arguments::FunctionActual {
            function: function.to_owned(),
            actual: display_condition_return_type(actual),
        },
    )
}

pub(crate) fn unknown_availability_reason_override(reason: &str, span: SourceSpan) -> Diagnostic {
    conditions_contracts::UNKNOWN_REASON
        .error(
            format!("unknown availability reason `{reason}`"),
            span,
            arguments::Reason {
                reason: reason.into(),
            },
        )
        .with_help_presentation(conditions_contracts::UNKNOWN_REASON_HELP.presentation(()))
}

pub(crate) fn parameterized_availability_reason_override(
    reason: &str,
    span: SourceSpan,
) -> Diagnostic {
    conditions_contracts::PARAMETERIZED_REASON
        .error(
            format!("availability reason override `{reason}` must be parameterless"),
            span,
            arguments::Reason {
                reason: reason.into(),
            },
        )
        .with_help_presentation(conditions_contracts::PARAMETERIZED_REASON_HELP.presentation(()))
}

pub(crate) fn availability_reason_without_requirement(
    reason: &str,
    span: SourceSpan,
) -> Diagnostic {
    conditions_contracts::REASON_WITHOUT_REQUIREMENT.error(
        format!("availability reason `{reason}` requires a choice requires=(...) clause"),
        span,
        arguments::Reason {
            reason: reason.into(),
        },
    )
}

fn display_condition_return_type(return_type: &ConditionReturnType) -> String {
    match return_type {
        ConditionReturnType::Bool => "bool".to_owned(),
        ConditionReturnType::Enum(name) => format!("enum:{name}"),
    }
}
