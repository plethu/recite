//! `coverage --require`: the units a project's fixtures must visit.

use std::path::Path;

use recite_compiler::authoring::{ArmKey, CoverageUnit};
use recite_core::{BlockId, ChoiceId, LineId};
use serde::Deserialize;

use crate::error::CliError;

/// The units a project requires its fixtures to visit. There is deliberately no percentage gate.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirements {
    #[serde(default)]
    blocks: Vec<String>,
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    choices: Vec<String>,
    #[serde(default)]
    arms: Vec<String>,
}

pub(super) fn load(path: &Path) -> Result<Vec<CoverageUnit>, CliError> {
    let source = std::fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    let requirements: Requirements =
        toml::from_str(&source).map_err(|source| CliError::CoverageRequirements {
            path: path.to_owned(),
            source,
        })?;
    let mut units = Vec::new();
    for block in requirements.blocks {
        units.push(CoverageUnit::Block(BlockId::new(block)?));
    }
    for line in requirements.lines {
        units.push(CoverageUnit::Line(LineId::new(line)?));
    }
    for choice in requirements.choices {
        units.push(CoverageUnit::Choice(ChoiceId::new(choice)?));
    }
    units.extend(
        requirements
            .arms
            .iter()
            .map(|arm| CoverageUnit::Arm(ArmKey::parse(arm))),
    );
    Ok(units)
}
