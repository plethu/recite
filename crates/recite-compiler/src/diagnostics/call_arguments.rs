use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::call_arguments as contracts;
use recite_core::schema::{ParameterDefinition, SchemaTypeRef};
use recite_core::{Diagnostic, DiagnosticSeverity, SourceSpan, ast::ArgumentName};

pub(crate) fn unknown_argument_name(
    function: &str,
    name: &ArgumentName,
    params: &[ParameterDefinition],
) -> Diagnostic {
    let parameters = params
        .iter()
        .map(|parameter| format!("`{}`", parameter.name))
        .collect::<Vec<_>>()
        .join(", ");
    contracts::UNKNOWN_NAME.error(
        format!(
            "`{function}` has no parameter `{}`; it takes {parameters}",
            name.text
        ),
        name.span.clone(),
        arguments::FunctionNameParameters {
            function: function.to_owned(),
            name: name.text.clone(),
            parameters,
        },
    )
}

pub(crate) fn repeated_argument(function: &str, name: &ArgumentName) -> Diagnostic {
    contracts::REPEATED.error(
        format!("`{function}` is given `{}` more than once", name.text),
        name.span.clone(),
        arguments::FunctionName {
            function: function.to_owned(),
            name: name.text.clone(),
        },
    )
}

pub(crate) fn missing_argument(function: &str, parameter: &str, span: SourceSpan) -> Diagnostic {
    contracts::MISSING.error(
        format!("`{function}` needs a value for `{parameter}`"),
        span,
        arguments::FunctionName {
            function: function.to_owned(),
            name: parameter.to_owned(),
        },
    )
}

pub(crate) fn named_argument_without_schema(function: &str, name: &ArgumentName) -> Diagnostic {
    contracts::NAMED_WITHOUT_SCHEMA
        .error(
            format!("`{function}` can't use named arguments without a schema"),
            name.span.clone(),
            arguments::Function {
                function: function.to_owned(),
            },
        )
        .with_help_presentation(contracts::NAMED_WITHOUT_SCHEMA_HELP.presentation(()))
}

pub(crate) fn same_type_by_position(
    function: &str,
    type_ref: &SchemaTypeRef,
    parameter: &str,
    span: SourceSpan,
) -> Diagnostic {
    let type_ref = type_ref.to_string();
    contracts::SAME_TYPE_BY_POSITION
        .diagnostic(
            DiagnosticSeverity::Warning,
            format!(
                "`{function}` takes more than one {type_ref}, and this call relies on their order"
            ),
            span,
            arguments::FunctionTypeRef {
                function: function.to_owned(),
                type_ref,
            },
        )
        .with_help_presentation(contracts::SAME_TYPE_BY_POSITION_HELP.presentation(
            arguments::Name {
                name: parameter.to_owned(),
            },
        ))
}
