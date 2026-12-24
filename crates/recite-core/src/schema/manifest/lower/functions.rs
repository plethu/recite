use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use std::collections::BTreeSet;

use super::super::raw::{
    Named, RawConditionAvailabilityReasonMapping, RawConditionDefinition, RawEffectDefinition,
};
use super::super::spans::ManifestSpans;
use super::super::validate::{PendingTypeReference, duplicate_definition, validate_manifest_name};
use super::LoweringContext;
use super::parameters::lower_call_params_at;
pub(super) use super::parameters::lower_params_at;
use crate::Diagnostic;
use crate::ast::EffectMode;
use crate::schema::{
    ConditionDefinition, ConditionReturnType, EffectDefinition, ProjectSchema, SchemaTypeRef,
};

pub(super) struct PendingConditionAvailabilityReasonMapping {
    pub(super) condition: String,
    pub(super) raw: RawConditionAvailabilityReasonMapping,
    pub(super) path: Vec<String>,
}

pub(super) struct FunctionPendingReferences<'a> {
    pub(super) type_refs: &'a mut Vec<PendingTypeReference>,
    pub(super) availability_reason_mappings: &'a mut Vec<PendingConditionAvailabilityReasonMapping>,
}

pub(super) fn lower_conditions(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawConditionDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
    pending_refs: &mut FunctionPendingReferences<'_>,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["conditions".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        if !validate_manifest_name(
            diagnostics,
            "condition name",
            &entry.name,
            name_span.clone(),
        ) {
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "condition", &entry.name, name_span);
            continue;
        }

        let mut context = LoweringContext::new(file, source, spans, diagnostics);
        let code_name = context.code_name_at(&entry_path, entry.value.code_name);
        let params = lower_call_params_at(
            &mut context,
            &format!("condition '{}'", entry.name),
            entry.value.params,
            pending_refs.type_refs,
            &entry_path,
        );
        let returns = match entry.value.returns.as_deref() {
            None => ConditionReturnType::Bool,
            Some(value) => {
                let mut return_path = entry_path.clone();
                return_path.push("returns".to_owned());
                let return_span = spans.value_span_at(file, source, &return_path, value);
                match value.parse::<ConditionReturnType>() {
                    Ok(ConditionReturnType::Bool) => ConditionReturnType::Bool,
                    Ok(ConditionReturnType::Enum(name)) => {
                        pending_refs.type_refs.push(PendingTypeReference {
                            owner: format!("condition '{}' return type", entry.name),
                            type_ref: SchemaTypeRef::Enum(name.clone()),
                            span: return_span,
                        });
                        ConditionReturnType::Enum(name)
                    }
                    Err(_) => {
                        diagnostics.push(manifest_contracts::CONDITION_RETURN.error(
                            format!(
                                "condition '{}' has invalid return type '{}'",
                                entry.name, value
                            ),
                            return_span,
                            arguments::ConditionReturnType {
                                condition: entry.name.clone(),
                                return_type: value.to_owned(),
                            },
                        ));
                        ConditionReturnType::Bool
                    }
                }
            }
        };

        if let Some(mapping) = entry.value.availability_reason {
            pending_refs.availability_reason_mappings.push(
                PendingConditionAvailabilityReasonMapping {
                    condition: entry.name.clone(),
                    raw: mapping,
                    path: entry_path.clone(),
                },
            );
        }

        schema.conditions.insert(
            entry.name,
            ConditionDefinition {
                params,
                returns,
                availability_reason: None,
                code_name,
            },
        );
    }
}

pub(super) fn lower_effects(
    file: &str,
    source: &str,
    spans: &mut ManifestSpans,
    entries: Vec<Named<RawEffectDefinition>>,
    schema: &mut ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
    pending_type_refs: &mut Vec<PendingTypeReference>,
) {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let entry_path = vec!["effects".to_owned(), entry.name.clone()];
        let name_span = spans.key_span_at(file, source, &entry_path, &entry.name);
        if !validate_manifest_name(diagnostics, "effect name", &entry.name, name_span.clone()) {
            continue;
        }
        if !seen.insert(entry.name.clone()) {
            duplicate_definition(diagnostics, "effect", &entry.name, name_span);
            continue;
        }

        let mut modes = BTreeSet::new();
        for (index, mode) in entry.value.modes.iter().enumerate() {
            let mut mode_path = entry_path.clone();
            mode_path.extend(["modes".to_owned(), format!("[{index}]")]);
            let mode_span = spans.value_span_at(file, source, &mode_path, mode);
            let Ok(effect_mode) = mode.parse::<EffectMode>() else {
                diagnostics.push(manifest_contracts::EFFECT_MODE.error(
                    format!("effect '{}' uses unsupported mode '{}'", entry.name, mode),
                    mode_span,
                    arguments::EffectMode {
                        effect: entry.name.clone(),
                        mode: mode.clone(),
                    },
                ));
                continue;
            };

            if !modes.insert(effect_mode) {
                diagnostics.push(manifest_contracts::EFFECT_MODE_DUPLICATE.error(
                    format!("effect '{}' repeats mode '{}'", entry.name, mode),
                    mode_span,
                    arguments::EffectMode {
                        effect: entry.name.clone(),
                        mode: mode.clone(),
                    },
                ));
            }
        }

        let mut context = LoweringContext::new(file, source, spans, diagnostics);
        let code_name = context.code_name_at(&entry_path, entry.value.code_name);
        let params = lower_call_params_at(
            &mut context,
            &format!("effect '{}'", entry.name),
            entry.value.params,
            pending_type_refs,
            &entry_path,
        );
        schema.effects.insert(
            entry.name,
            EffectDefinition {
                modes,
                params,
                code_name,
            },
        );
    }
}
