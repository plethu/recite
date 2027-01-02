use std::marker::PhantomData;

use super::{
    DiagnosticArgumentSpec, DiagnosticArgumentType, DiagnosticAuxiliaryPresentationContract,
    DiagnosticPresentationContract,
};
use crate::diagnostic_argument::DiagnosticArgumentValue;
use crate::diagnostic_presentation_record::{DiagnosticArguments, DiagnosticPresentation};
use crate::{
    Diagnostic, DiagnosticCode, DiagnosticRelatedPresentation, DiagnosticSeverity, SourceSpan,
};

/// A Rust value that fills one named diagnostic presentation argument.
pub(crate) trait DiagnosticArgumentField {
    /// The presentation argument type this value always produces.
    const TYPE: DiagnosticArgumentType;

    fn into_argument_value(self) -> DiagnosticArgumentValue;
}

impl DiagnosticArgumentField for String {
    const TYPE: DiagnosticArgumentType = DiagnosticArgumentType::String;

    fn into_argument_value(self) -> DiagnosticArgumentValue {
        DiagnosticArgumentValue::String(self)
    }
}

/// Counts, indices and limits. Values beyond `i64::MAX` saturate, which no
/// in-memory collection reaches.
impl DiagnosticArgumentField for usize {
    const TYPE: DiagnosticArgumentType = DiagnosticArgumentType::Integer;

    fn into_argument_value(self) -> DiagnosticArgumentValue {
        DiagnosticArgumentValue::Integer(i64::try_from(self).unwrap_or(i64::MAX))
    }
}

/// Format and compatibility versions.
impl DiagnosticArgumentField for u16 {
    const TYPE: DiagnosticArgumentType = DiagnosticArgumentType::Integer;

    fn into_argument_value(self) -> DiagnosticArgumentValue {
        DiagnosticArgumentValue::Integer(i64::from(self))
    }
}

/// Format and compatibility versions.
impl DiagnosticArgumentField for u32 {
    const TYPE: DiagnosticArgumentType = DiagnosticArgumentType::Integer;

    fn into_argument_value(self) -> DiagnosticArgumentValue {
        DiagnosticArgumentValue::Integer(i64::from(self))
    }
}

/// The complete named arguments of one presentation signature.
///
/// Implementations come from `diagnostic_arguments!`, which derives the
/// declared signature and the argument values from the same field list, so a
/// contract typed by these arguments cannot be given a missing, extra or
/// mistyped argument.
pub trait DiagnosticContractArguments {
    /// The signature declared to presentation resources, in field order.
    const SPECS: &'static [DiagnosticArgumentSpec];

    fn into_arguments(self) -> DiagnosticArguments;
}

/// The signature of presentations that take no arguments.
impl DiagnosticContractArguments for () {
    const SPECS: &'static [DiagnosticArgumentSpec] = &[];

    fn into_arguments(self) -> DiagnosticArguments {
        DiagnosticArguments::new()
    }
}

/// A first-party primary diagnostic contract whose arguments are checked at
/// compile time.
///
/// Producers name the contract value directly instead of looking it up by code
/// and presentation ID. [`Self::untyped`] exposes the registry record used to
/// decode recorded diagnostics and build presentation inventories.
///
/// Families whose records carry the registered explanation for their code
/// declare it once, and every diagnostic built from their contracts has it.
#[derive(Debug)]
pub struct DiagnosticContract<A> {
    contract: DiagnosticPresentationContract,
    explanation: ExplanationPolicy,
    arguments: PhantomData<fn(A)>,
}

/// Whether diagnostics built from a contract carry the registered explanation
/// for their code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExplanationPolicy {
    Attach,
    Omit,
}

impl<A: DiagnosticContractArguments> DiagnosticContract<A> {
    pub(crate) const fn new(
        code: &'static str,
        presentation_id: &'static str,
        explanation: ExplanationPolicy,
    ) -> Self {
        Self {
            contract: DiagnosticPresentationContract::new(code, presentation_id, A::SPECS),
            explanation,
            arguments: PhantomData,
        }
    }

    /// The locale-neutral presentation for these arguments.
    #[must_use]
    pub fn presentation(&self, arguments: A) -> DiagnosticPresentation {
        DiagnosticPresentation::from_validated(
            self.contract.presentation_id().clone(),
            arguments.into_arguments(),
        )
    }

    /// An error diagnostic carrying this contract's code and presentation.
    #[must_use]
    pub fn error(&self, message: impl Into<String>, span: SourceSpan, arguments: A) -> Diagnostic {
        self.diagnostic(DiagnosticSeverity::Error, message, span, arguments)
    }

    /// A diagnostic at `severity` carrying this contract's code and
    /// presentation, and its registered explanation where the family attaches
    /// one.
    #[must_use]
    pub fn diagnostic(
        &self,
        severity: DiagnosticSeverity,
        message: impl Into<String>,
        span: SourceSpan,
        arguments: A,
    ) -> Diagnostic {
        let diagnostic = Diagnostic::new(self.code().clone(), severity, message, span)
            .with_presentation(self.presentation(arguments));
        match self.explanation {
            ExplanationPolicy::Attach => diagnostic.with_registered_explanation(),
            ExplanationPolicy::Omit => diagnostic,
        }
    }
}

impl<A> DiagnosticContract<A> {
    #[must_use]
    pub fn code(&self) -> &DiagnosticCode {
        self.contract.code()
    }

    /// The registry record for this contract, without its argument type.
    #[must_use]
    pub const fn untyped(&self) -> &DiagnosticPresentationContract {
        &self.contract
    }
}

/// A first-party related-span or help contract whose arguments are checked at
/// compile time.
#[derive(Debug)]
pub struct DiagnosticAuxiliaryContract<A> {
    contract: DiagnosticAuxiliaryPresentationContract,
    arguments: PhantomData<fn(A)>,
}

impl<A: DiagnosticContractArguments> DiagnosticAuxiliaryContract<A> {
    pub(crate) const fn new(presentation_id: &'static str) -> Self {
        Self {
            contract: DiagnosticAuxiliaryPresentationContract::new(presentation_id, A::SPECS),
            arguments: PhantomData,
        }
    }

    /// The locale-neutral presentation for these arguments.
    #[must_use]
    pub fn presentation(&self, arguments: A) -> DiagnosticPresentation {
        DiagnosticPresentation::from_validated(
            self.contract.presentation_id().clone(),
            arguments.into_arguments(),
        )
    }

    /// This presentation attached to a related source span.
    #[must_use]
    pub fn related(&self, span: SourceSpan, arguments: A) -> DiagnosticRelatedPresentation {
        DiagnosticRelatedPresentation::new(span, self.presentation(arguments))
    }
}

impl<A> DiagnosticAuxiliaryContract<A> {
    /// The registry record for this contract, without its argument type.
    #[must_use]
    pub const fn untyped(&self) -> &DiagnosticAuxiliaryPresentationContract {
        &self.contract
    }
}

#[cfg(test)]
mod tests;
