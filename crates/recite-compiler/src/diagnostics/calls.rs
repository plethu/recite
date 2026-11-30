//! Diagnostics shared by schema-declared calls. Conditions and effects report
//! the same four call problems under their own codes and wording.
use recite_core::diagnostic_contracts::arguments;
use recite_core::{
    Diagnostic, DiagnosticAuxiliaryContract, DiagnosticContract, DiagnosticContractArguments,
    SourceSpan, schema::SchemaTypeRef,
};

use super::display_schema_type_ref;

/// One diagnostic's contract and optional help presentation.
pub(super) struct CallContract<A: 'static> {
    pub(super) contract: &'static DiagnosticContract<A>,
    pub(super) help: Option<&'static DiagnosticAuxiliaryContract<()>>,
}

/// The contracts one kind of schema call reports its call problems under.
pub(crate) struct CallDiagnostics {
    pub(super) noun: &'static str,
    pub(super) unknown_function: CallContract<arguments::Function>,
    pub(super) wrong_arity: CallContract<arguments::FunctionExpectedActual>,
    pub(super) wrong_argument_type: CallContract<arguments::FunctionIndexExpectedActual>,
    pub(super) invalid_argument_value: CallContract<arguments::FunctionIndexExpectedValue>,
}

impl CallDiagnostics {
    pub(crate) fn unknown_function(&self, function: &str, span: SourceSpan) -> Diagnostic {
        self.build(
            &self.unknown_function,
            format!("unknown {} function `{function}`", self.noun),
            span,
            arguments::Function {
                function: function.to_owned(),
            },
        )
    }

    pub(crate) fn wrong_arity(
        &self,
        function: &str,
        expected: usize,
        actual: usize,
        span: SourceSpan,
    ) -> Diagnostic {
        self.build(
            &self.wrong_arity,
            format!(
                "{} `{function}` expects {expected} argument{}, but got {actual}",
                self.noun,
                if expected == 1 { "" } else { "s" }
            ),
            span,
            arguments::FunctionExpectedActual {
                function: function.to_owned(),
                expected,
                actual,
            },
        )
    }

    pub(crate) fn wrong_argument_type(
        &self,
        function: &str,
        index: usize,
        expected: &SchemaTypeRef,
        actual: &str,
        span: SourceSpan,
    ) -> Diagnostic {
        let expected = display_schema_type_ref(expected);
        self.build(
            &self.wrong_argument_type,
            format!(
                "argument {} for {} `{function}` expects {expected}, but got {actual}",
                index + 1,
                self.noun,
            ),
            span,
            arguments::FunctionIndexExpectedActual {
                function: function.to_owned(),
                index: index + 1,
                expected,
                actual: actual.to_owned(),
            },
        )
    }

    pub(crate) fn invalid_argument_value(
        &self,
        function: &str,
        index: usize,
        expected: &SchemaTypeRef,
        value: &str,
        span: SourceSpan,
    ) -> Diagnostic {
        let expected = display_schema_type_ref(expected);
        self.build(
            &self.invalid_argument_value,
            format!(
                "argument {} for {} `{function}` uses unknown {expected} value `{value}`",
                index + 1,
                self.noun,
            ),
            span,
            arguments::FunctionIndexExpectedValue {
                function: function.to_owned(),
                index: index + 1,
                expected,
                value: value.to_owned(),
            },
        )
    }

    fn build<A: DiagnosticContractArguments>(
        &self,
        contract: &CallContract<A>,
        message: String,
        span: SourceSpan,
        arguments: A,
    ) -> Diagnostic {
        let diagnostic = contract.contract.error(message, span, arguments);
        match contract.help {
            Some(help) => diagnostic.with_help_presentation(help.presentation(())),
            None => diagnostic,
        }
    }
}
