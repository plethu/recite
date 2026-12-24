use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use std::collections::BTreeSet;

use super::super::raw::{RawCallParameterDefinition, RawParameterDefinition};
use super::super::validate::{
    PendingTypeReference, validate_manifest_name, validate_non_empty_string,
};
use super::LoweringContext;
use crate::Diagnostic;
use crate::schema::{ParameterDefinition, SchemaTypeRef};

pub(super) fn lower_params_at(
    context: &mut LoweringContext<'_>,
    owner: &str,
    params: &[RawParameterDefinition],
    pending_type_refs: &mut Vec<PendingTypeReference>,
    parent_path: &[String],
) -> Vec<ParameterDefinition> {
    let mut seen = BTreeSet::new();
    params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let mut param_path = parent_path.to_vec();
            param_path.push("params".to_owned());
            param_path.push(format!("[{index}]"));
            let mut name_path = param_path.clone();
            name_path.push("name".to_owned());
            let name_span = context.value_span_at(&name_path, &param.name);
            if validate_non_empty_string(
                context.diagnostics,
                "parameter name",
                &param.name,
                name_span.clone(),
            ) {
                validate_manifest_name(
                    context.diagnostics,
                    "parameter name",
                    &param.name,
                    name_span.clone(),
                );
            }
            if !seen.insert(param.name.clone()) {
                context
                    .diagnostics
                    .push(manifest_contracts::PARAMETER_DUPLICATE.error(
                        format!("{owner} repeats parameter '{}'", param.name),
                        name_span,
                        arguments::OwnerParameter {
                            owner: owner.to_owned(),
                            parameter: param.name.clone(),
                        },
                    ));
            }

            let mut type_path = param_path;
            type_path.push("type".to_owned());
            let (mut type_ref, type_ref_span, type_ref_is_valid) =
                super::types::lower_type_reference_at_with_context(
                    context,
                    &param.type_ref,
                    &type_path,
                    format!(
                        "parameter '{}' has invalid type reference '{}'",
                        param.name, param.type_ref
                    ),
                    super::types::TypeReferenceContext::Parameter {
                        parameter: param.name.clone(),
                    },
                );
            let type_ref_is_valid = type_ref_is_valid
                && validate_parameter_type_ref(
                    context.diagnostics,
                    owner,
                    param,
                    &mut type_ref,
                    &type_ref_span,
                );
            if type_ref_is_valid {
                pending_type_refs.push(PendingTypeReference {
                    owner: format!("{owner} parameter '{}'", param.name),
                    type_ref: type_ref.clone(),
                    span: type_ref_span,
                });
            }

            ParameterDefinition {
                name: param.name.clone(),
                type_ref,
                code_name: None,
            }
        })
        .collect()
}

/// [`lower_params_at`] for a condition or effect.
pub(super) fn lower_call_params_at(
    context: &mut LoweringContext<'_>,
    owner: &str,
    params: Vec<RawCallParameterDefinition>,
    pending_type_refs: &mut Vec<PendingTypeReference>,
    parent_path: &[String],
) -> Vec<ParameterDefinition> {
    let (params, code_names): (Vec<_>, Vec<_>) = params
        .into_iter()
        .map(|param| {
            let RawCallParameterDefinition {
                name,
                type_ref,
                code_name,
            } = param;
            (RawParameterDefinition { name, type_ref }, code_name)
        })
        .unzip();
    let mut lowered = lower_params_at(context, owner, &params, pending_type_refs, parent_path);
    for (index, (param, code_name)) in lowered.iter_mut().zip(code_names).enumerate() {
        let mut path = parent_path.to_vec();
        path.extend(["params".to_owned(), format!("[{index}]")]);
        param.code_name = context.code_name_at(&path, code_name);
    }
    lowered
}

fn validate_parameter_type_ref(
    diagnostics: &mut Vec<Diagnostic>,
    owner: &str,
    param: &RawParameterDefinition,
    type_ref: &mut SchemaTypeRef,
    type_ref_span: &crate::SourceSpan,
) -> bool {
    if !contains_symbol_type_ref(type_ref)
        && (!matches!(type_ref, SchemaTypeRef::Array(_))
            || owner.starts_with("projection query function "))
    {
        return true;
    }

    diagnostics.push(manifest_contracts::PARAMETER_SPECIAL_TYPE.error(
        format!(
            "{owner} parameter '{}' uses projection-only or metadata-only type reference '{}'",
            param.name, type_ref
        ),
        type_ref_span.clone(),
        arguments::OwnerParameterTypeRef {
            owner: owner.to_owned(),
            parameter: param.name.clone(),
            type_ref: type_ref.to_string(),
        },
    ));
    *type_ref = SchemaTypeRef::String;
    false
}

fn contains_symbol_type_ref(type_ref: &SchemaTypeRef) -> bool {
    match type_ref {
        SchemaTypeRef::Symbol => true,
        SchemaTypeRef::Array(inner) => contains_symbol_type_ref(inner),
        _ => false,
    }
}
