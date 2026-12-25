use std::io;

use super::{CliError, FixtureSupplyError};

impl From<io::Error> for CliError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<super::ImportInputError> for CliError {
    fn from(error: super::ImportInputError) -> Self {
        Self::ImportInput(error)
    }
}

impl<T> From<recite_config::Incomplete<T>> for CliError {
    fn from(incomplete: recite_config::Incomplete<T>) -> Self {
        Self::IncompleteProject(incomplete.diagnostics())
    }
}

impl From<recite_core::CoreValueError> for CliError {
    fn from(error: recite_core::CoreValueError) -> Self {
        Self::Core(error)
    }
}

impl From<recite_core::compiled::CompiledValueError> for CliError {
    fn from(error: recite_core::compiled::CompiledValueError) -> Self {
        Self::CompiledValue(error)
    }
}

impl From<recite_compiler::compile::CompileError> for CliError {
    fn from(error: recite_compiler::compile::CompileError) -> Self {
        Self::Compile(error)
    }
}

impl From<recite_runtime::DialogueError> for CliError {
    fn from(error: recite_runtime::DialogueError) -> Self {
        Self::Runtime(error)
    }
}

impl From<recite_runtime::snapshot::DialogueSessionSnapshotError> for CliError {
    fn from(error: recite_runtime::snapshot::DialogueSessionSnapshotError) -> Self {
        Self::SessionSnapshot(error)
    }
}

#[cfg(feature = "bench")]
impl From<recite_benchmarks::BenchmarkError> for CliError {
    fn from(error: recite_benchmarks::BenchmarkError) -> Self {
        Self::Benchmark(error)
    }
}

impl From<recite_config::ConfigError> for CliError {
    fn from(source: recite_config::ConfigError) -> Self {
        Self::UserConfig { source }
    }
}

impl From<recite_fixture::FixtureLoadError> for CliError {
    fn from(error: recite_fixture::FixtureLoadError) -> Self {
        match error {
            recite_fixture::FixtureLoadError::Read { path, source } => Self::Read { path, source },
            recite_fixture::FixtureLoadError::Toml { path, source } => {
                Self::FixtureToml { path, source }
            }
        }
    }
}

impl From<recite_fixture::FixtureError> for CliError {
    fn from(error: recite_fixture::FixtureError) -> Self {
        use recite_fixture::FixtureError;

        use recite_runtime::preview::PreviewError;
        use recite_runtime::{ConditionEvaluationErrorKind, DialogueError};

        match error {
            FixtureError::MissingCondition { function, query } => {
                Self::Runtime(DialogueError::ConditionEvaluationFailed {
                    function,
                    reason: format!("fixture is missing condition `{query}`"),
                    kind: ConditionEvaluationErrorKind::EvaluationFailed,
                })
            }
            FixtureError::ConditionValuesUsedUp { query, listed } => {
                Self::FixtureSupply(FixtureSupplyError::ConditionValuesUsedUp { query, listed })
            }
            FixtureError::Reply(failure) => Self::FixtureSupply(FixtureSupplyError::Reply(failure)),
            FixtureError::MissingChoice { prompt_keys } => {
                Self::FixtureSupply(FixtureSupplyError::MissingChoice { prompt_keys })
            }
            FixtureError::ChoicesUsedUp { key, listed } => {
                Self::FixtureSupply(FixtureSupplyError::ChoicesUsedUp { key, listed })
            }
            FixtureError::AmbiguousChoice {
                block,
                prompt_count,
            } => Self::FixtureSupply(FixtureSupplyError::AmbiguousChoice {
                block,
                prompt_count,
            }),
            FixtureError::ChoiceNotInPrompt {
                choice,
                prompt_keys,
            } => Self::FixtureSupply(FixtureSupplyError::ChoiceNotInPrompt {
                choice,
                prompt_keys,
            }),
            FixtureError::ChoiceIndexOutOfRange {
                index,
                choice_count,
                prompt_keys,
            } => Self::FixtureSupply(FixtureSupplyError::ChoiceIndexOutOfRange {
                index,
                choice_count,
                prompt_keys,
            }),
            FixtureError::InvalidChoiceId(error) => Self::Core(error),
            FixtureError::UnacknowledgedEffect { effect } => {
                Self::BlockingEffectNeedsAcknowledgement { effect }
            }
            FixtureError::MalformedAsset { reason }
            | FixtureError::Preview(
                PreviewError::Runtime(DialogueError::MalformedCompiledAsset { reason })
                | PreviewError::AssetRevisionFailed { reason },
            ) => Self::MalformedCompiledAsset { reason },
            FixtureError::Runtime(error) | FixtureError::Preview(PreviewError::Runtime(error)) => {
                Self::Runtime(error)
            }
            FixtureError::Preview(PreviewError::ConditionResultTypeMismatch {
                function,
                expected,
                actual,
            }) => Self::Runtime(DialogueError::ConditionResultTypeMismatch {
                function,
                expected,
                actual,
            }),
            FixtureError::Preview(error) => Self::Preview(error),
        }
    }
}

impl From<super::ProjectExportError> for CliError {
    fn from(error: super::ProjectExportError) -> Self {
        Self::ProjectExport(error)
    }
}
