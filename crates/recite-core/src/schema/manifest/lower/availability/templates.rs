use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::availability as availability_contracts;
use std::collections::BTreeSet;

use crate::schema::ParameterDefinition;
use crate::{Diagnostic, PlaceholderSyntaxKind, SourceSpan, extract_placeholder_names};

pub(super) fn validate_template_placeholders(
    diagnostics: &mut Vec<Diagnostic>,
    reason: &str,
    template: &str,
    params: &[ParameterDefinition],
    span: SourceSpan,
) {
    let placeholders = match extract_placeholder_names(template) {
        Ok(placeholders) => placeholders,
        Err(error) => {
            let message = format!(
                "availability reason '{reason}' template has invalid placeholder syntax: {}",
                error.message()
            );
            diagnostics.push(match error.kind() {
                PlaceholderSyntaxKind::Unterminated => {
                    availability_contracts::TEMPLATE_UNTERMINATED.error(
                        message,
                        span,
                        arguments::Reason {
                            reason: reason.to_owned(),
                        },
                    )
                }
                PlaceholderSyntaxKind::InvalidName(name) => {
                    availability_contracts::TEMPLATE_INVALID_NAME.error(
                        message,
                        span,
                        arguments::ReasonName {
                            reason: reason.to_owned(),
                            name: name.clone(),
                        },
                    )
                }
                PlaceholderSyntaxKind::UnescapedClosingBrace => {
                    availability_contracts::TEMPLATE_UNESCAPED_CLOSING_BRACE.error(
                        message,
                        span,
                        arguments::Reason {
                            reason: reason.to_owned(),
                        },
                    )
                }
            });
            return;
        }
    };
    let param_names = params
        .iter()
        .map(|param| param.name.as_str())
        .collect::<BTreeSet<_>>();

    for placeholder in &placeholders {
        if !param_names.contains(placeholder.as_str()) {
            diagnostics.push(
                availability_contracts::TEMPLATE_UNKNOWN_PARAM.error(
                    format!(
                        "availability reason '{reason}' template references unknown parameter '{placeholder}'",
                    ),
                    span.clone(),
                    arguments::ReasonPlaceholder {
                        reason: reason.to_owned(),
                        placeholder: placeholder.clone(),
                    },
                ),
            );
        }
    }
    for param in params {
        if !placeholders.contains(&param.name) {
            diagnostics.push(availability_contracts::TEMPLATE_UNUSED_PARAM.error(
                format!(
                    "availability reason '{reason}' parameter '{}' is not used in its template",
                    param.name
                ),
                span.clone(),
                arguments::ReasonParameter {
                    reason: reason.to_owned(),
                    parameter: param.name.clone(),
                },
            ));
        }
    }
}
