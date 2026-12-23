//! Naming the arguments of calls that would change meaning if the schema reordered its parameters.

use recite_core::DocumentKey;
use recite_core::ast::{CallArgument, ConditionCall, Statement};
use recite_core::schema::{ParameterDefinition, ProjectSchema, first_ambiguous_argument};

use super::helpers::make_plan;
use super::{
    AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, SourceEdit, SourceRange,
};
use crate::authoring::AuthoringQuery;

/// The planned names, and how many calls they are in.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ArgumentNamesUpgrade {
    /// The source edits, or `None` when no call needs names.
    pub plan: Option<AuthoringEditPlan>,
    /// Calls the plan adds names to.
    pub upgraded: usize,
}

pub(super) fn plan_argument_names(
    snapshot: &AuthoringQuery<'_>,
) -> Result<ArgumentNamesUpgrade, AuthoringEditError> {
    let Some(schema) = snapshot.schema.as_deref() else {
        return Ok(ArgumentNamesUpgrade {
            plan: None,
            upgraded: 0,
        });
    };
    let mut edits = Vec::new();
    let mut documents = Vec::new();
    let mut upgraded = 0;
    for document in snapshot.documents() {
        snapshot.checkpoint()?;
        let key = document.key();
        let source =
            snapshot
                .edit_source(key)
                .ok_or_else(|| AuthoringEditError::StaleDocument {
                    document: key.clone(),
                })?;
        let file = recite_parser::lower_source_file(key.as_str(), source.source_text()).source_file;
        let before = edits.len();
        let mut unmappable = false;
        file.visit_statements_depth_first(&mut |statement| {
            visit_calls(statement, schema, &mut |params, args| {
                let Some(first) = first_ambiguous_argument(params, args) else {
                    return;
                };
                match names(key, &params[first..], &args[first..]) {
                    Some(names) => {
                        edits.extend(names);
                        upgraded += 1;
                    }
                    None => unmappable = true,
                }
            });
        });
        if unmappable {
            return Err(AuthoringEditError::UnmappableRange {
                document: key.clone(),
            });
        }
        if edits.len() > before {
            documents.push(key.clone());
        }
    }
    let plan = if edits.is_empty() {
        None
    } else {
        Some(make_plan(
            snapshot,
            documents,
            edits,
            AuthoringEditOperation::NameArguments,
        )?)
    };
    Ok(ArgumentNamesUpgrade { plan, upgraded })
}

/// The name each argument still given by position needs. Names must run to the end of the call.
fn names(
    document: &DocumentKey,
    params: &[ParameterDefinition],
    args: &[CallArgument],
) -> Option<Vec<SourceEdit>> {
    args.iter()
        .zip(params)
        .take_while(|(argument, _)| argument.name.is_none())
        .map(|(argument, parameter)| {
            let start = argument.value_span.as_ref()?.start;
            Some(SourceEdit::new(
                document.clone(),
                SourceRange::new(start, start),
                format!("{}=", parameter.name),
            ))
        })
        .collect()
}

/// Calls `visit` with the parameters and arguments of each call the schema declares.
fn visit_calls(
    statement: &Statement,
    schema: &ProjectSchema,
    visit: &mut impl FnMut(&[ParameterDefinition], &[CallArgument]),
) {
    let mut condition = |call: &ConditionCall| {
        if let Some(definition) = schema.conditions.get(&call.function) {
            visit(&definition.params, &call.args);
        }
    };
    match statement {
        Statement::If(branch) => branch.condition.visit_calls(&mut condition),
        Statement::Match(branch) => condition(&branch.scrutinee),
        Statement::Choice(choice) => {
            if let Some(requirement) = &choice.availability_requirement {
                requirement.condition.visit_calls(&mut condition);
            }
        }
        Statement::Effect(effect) => {
            if let Some(definition) = schema.effects.get(&effect.function) {
                visit(&definition.params, &effect.args);
            }
        }
        Statement::Line(_) | Statement::Divert(_) | Statement::Comment(_) => {}
    }
}
