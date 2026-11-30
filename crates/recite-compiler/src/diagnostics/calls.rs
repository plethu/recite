//! Diagnostics shared by schema-declared calls. Conditions and effects report
//! the same four call problems under their own codes and wording.
use recite_core::{Diagnostic, DiagnosticCode, SourceSpan, schema::SchemaTypeRef};

use super::{
    auxiliary_presentation, compiler_diagnostic, diagnostic_contract, display_schema_type_ref,
    integer_argument, string_argument,
};

/// One diagnostic's code, presentation ID and optional help presentation ID.
pub(super) struct CallContract {
    pub(super) code: DiagnosticCode,
    pub(super) presentation_id: &'static str,
    pub(super) help_id: Option<&'static str>,
}

/// The contracts one kind of schema call reports its call problems under.
pub(crate) struct CallDiagnostics {
    pub(super) noun: &'static str,
    pub(super) unknown_function: CallContract,
    pub(super) wrong_arity: CallContract,
    pub(super) wrong_argument_type: CallContract,
    pub(super) invalid_argument_value: CallContract,
}

impl CallDiagnostics {
    pub(crate) fn unknown_function(&self, function: &str, span: SourceSpan) -> Diagnostic {
        self.build(
            &self.unknown_function,
            format!("unknown {} function `{function}`", self.noun),
            span,
            vec![("function".to_owned(), string_argument(function))],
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
            vec![
                ("function".to_owned(), string_argument(function)),
                ("expected".to_owned(), integer_argument(expected)),
                ("actual".to_owned(), integer_argument(actual)),
            ],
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
            vec![
                ("function".to_owned(), string_argument(function)),
                ("index".to_owned(), integer_argument(index + 1)),
                ("expected".to_owned(), string_argument(expected)),
                ("actual".to_owned(), string_argument(actual)),
            ],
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
            vec![
                ("function".to_owned(), string_argument(function)),
                ("index".to_owned(), integer_argument(index + 1)),
                ("expected".to_owned(), string_argument(expected)),
                ("value".to_owned(), string_argument(value)),
            ],
        )
    }

    fn build(
        &self,
        contract: &CallContract,
        message: String,
        span: SourceSpan,
        arguments: Vec<(String, recite_core::DiagnosticArgumentValue)>,
    ) -> Diagnostic {
        let diagnostic = compiler_diagnostic(
            diagnostic_contract(&contract.code, contract.presentation_id),
            message,
            span,
            arguments,
        );
        match contract.help_id {
            Some(help_id) => diagnostic.with_help_presentation(auxiliary_presentation(help_id, [])),
            None => diagnostic,
        }
    }
}
