//! With a schema, a `:match` must name only variants its scrutinee's enum
//! declares, and must cover every declared variant unless it has `:case _`.

use std::collections::BTreeSet;

use recite_core::SourceSpan;
use recite_core::ast::{MatchArm, MatchBranch, MatchPattern};
use recite_core::schema::{
    ConditionReturnType, EnumTypeDefinition, ProjectSchema, SchemaTypeDefinition,
};

use super::super::participation::ValidationCompleteness;
use super::super::state::Validator;
use crate::diagnostics;

impl Validator<'_> {
    pub(super) fn validate_match_arm_variants(&mut self, branch: &MatchBranch) {
        if self.participation.ast_structure() != ValidationCompleteness::Complete
            || self.participation.condition_functions() != ValidationCompleteness::Complete
        {
            return;
        }
        // An unknown scrutinee or a non-enum return is reported by the
        // scrutinee's own checks; there is no enum to compare arms with.
        let Some((enum_name, definition)) = self
            .schema
            .loaded()
            .and_then(|schema| scrutinee_enum(schema, branch))
        else {
            for arm in &branch.arms {
                if let MatchPattern::Variant(variant) = &arm.pattern {
                    self.warn_if_refused_later(variant, || pattern_span(arm).clone());
                }
            }
            return;
        };
        let mut covered = BTreeSet::new();
        let mut wildcard = false;
        for arm in &branch.arms {
            match &arm.pattern {
                MatchPattern::Wildcard => wildcard = true,
                MatchPattern::Variant(variant) if definition.values.contains(variant) => {
                    self.warn_if_refused_later(variant, || pattern_span(arm).clone());
                    covered.insert(variant.as_str());
                }
                MatchPattern::Variant(variant) => {
                    let suggestion = super::super::suggest::suggest(
                        variant,
                        definition.values.iter().map(String::as_str),
                    );
                    // The variant's own span lets an editor replace it with
                    // the suggestion.
                    self.diagnostics.push(diagnostics::unknown_match_variant(
                        variant,
                        enum_name,
                        pattern_span(arm).clone(),
                        suggestion,
                    ));
                }
            }
        }
        if wildcard {
            return;
        }
        let missing = definition
            .values
            .iter()
            .map(String::as_str)
            .filter(|variant| !covered.contains(variant))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.diagnostics.push(diagnostics::non_exhaustive_match(
                enum_name,
                &missing,
                branch.span.clone(),
            ));
        }
    }
}

fn scrutinee_enum<'a>(
    schema: &'a ProjectSchema,
    branch: &MatchBranch,
) -> Option<(&'a str, &'a EnumTypeDefinition)> {
    let condition = schema.conditions.get(branch.scrutinee.function.as_str())?;
    let ConditionReturnType::Enum(name) = &condition.returns else {
        return None;
    };
    let SchemaTypeDefinition::Enum(definition) = schema.types.get(name)?;
    Some((name, definition))
}

fn pattern_span(arm: &MatchArm) -> &SourceSpan {
    arm.pattern_span.as_ref().unwrap_or(&arm.span)
}
