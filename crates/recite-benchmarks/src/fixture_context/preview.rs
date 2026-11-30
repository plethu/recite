use recite_runtime::DialogueArgument;
use recite_runtime::{ConditionValue, preview::PreviewConditionQuery};

use crate::{BenchmarkResult, error};

use super::RuntimeFixture;

impl RuntimeFixture {
    pub fn preview_condition_answer(
        &self,
        query: &PreviewConditionQuery,
    ) -> BenchmarkResult<ConditionValue> {
        let key = preview_condition_key(query);
        let Some(value) = self.conditions.get(&key).cloned() else {
            return Err(error(format!(
                "benchmark fixture has no preview condition value for `{key}`"
            )));
        };
        if value.kind() != query.expected_type() {
            return Err(error(format!(
                "preview condition `{key}` returned {:?}, expected {:?}",
                value.kind(),
                query.expected_type()
            )));
        }
        Ok(value)
    }
}

fn preview_condition_key(query: &PreviewConditionQuery) -> String {
    let args = query
        .arguments()
        .iter()
        .map(format_preview_argument)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{}({args})", query.function())
}

fn format_preview_argument(argument: &DialogueArgument) -> String {
    match argument {
        DialogueArgument::Identifier(value) => value.clone(),
        DialogueArgument::String(value) => format!("\"{value}\""),
        DialogueArgument::Integer(value) => value.to_string(),
        DialogueArgument::Float(value) => value.to_string(),
        DialogueArgument::Boolean(value) => value.to_string(),
    }
}
