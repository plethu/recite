//! `coverage`: which dialogue a set of runtime fixtures reached.

mod report;

use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{ArmKey, CoverageUnit, coverage_report};
use recite_config::{ProjectDiscoveryError, discover_project};
use recite_core::{BlockId, ChoiceId, LineId};
use serde::Deserialize;

use crate::args::{CoverageArgs, ReportFormat};
use crate::dialogue_locale::LoadedDialoguePreview;
use crate::error::{CliError, ProjectDefaultError};
use crate::i18n::Messages;
use crate::runtime_fixture::{dialogue_preview_from_fixture, load_compiled_asset};

pub(super) fn run(
    args: &CoverageArgs,
    stdout: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let asset = load_compiled_asset(&args.asset)?;
    let block = crate::fs::start_block(&args.asset, args.block.as_deref())?;
    let required = args.require.as_deref().map(load_requirements).transpose()?;
    let fixtures = fixture_paths(&args.asset, &args.fixture)?;
    let runs = fixtures
        .iter()
        .map(|path| {
            let (fixture, identity) = recite_fixture::load_identified_fixture(path)?;
            let preview = dialogue_preview_from_fixture(&fixture)?
                .map(LoadedDialoguePreview::load)
                .transpose()?;
            Ok(recite_fixture::observe_coverage(
                &asset,
                &block,
                &fixture,
                identity,
                preview
                    .as_ref()
                    .map(LoadedDialoguePreview::traversal_preview),
                args.max_steps as usize,
            )?)
        })
        .collect::<Result<Vec<_>, CliError>>()?;
    let report = coverage_report(&asset, &BlockId::new(block)?, &runs).map_err(|error| {
        CliError::MalformedCompiledAsset {
            reason: error.to_string(),
        }
    })?;
    let unmet = required.map(|required| report.unmet(&required));

    match args.format {
        ReportFormat::Text => {
            report::write_text(stdout, messages, &args.asset, &report, unmet.as_deref())?;
        }
        ReportFormat::Json => {
            serde_json::to_writer_pretty(&mut *stdout, &report::json(&report, unmet.as_deref()))
                .map_err(|error| CliError::Io(error.into()))?;
            writeln!(stdout)?;
        }
    }
    if unmet.is_some_and(|unmet| !unmet.is_empty()) {
        return Err(CliError::Diagnostics);
    }
    Ok(())
}

/// The units a project requires its fixtures to visit. There is deliberately no percentage gate.
/// The fixtures to run: those passed, else the project's `[discovery].fixtures`, named relative
/// to the working directory when they are under it.
fn fixture_paths(asset: &Path, explicit: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    if !explicit.is_empty() {
        return Ok(explicit.to_vec());
    }
    let start = asset
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let project = match discover_project(start) {
        Ok(project) => project,
        Err(ProjectDiscoveryError::NotFound { .. }) => {
            return Err(ProjectDefaultError::FixturesRequired.into());
        }
        Err(source) => return Err(CliError::ProjectDiscovery { source }),
    };
    let (fixtures, _) = project.manifest().discover_fixtures();
    if fixtures.is_empty() {
        return Err(ProjectDefaultError::FixturesRequired.into());
    }
    let here = std::env::current_dir().and_then(std::fs::canonicalize).ok();
    Ok(fixtures
        .iter()
        .map(|fixture| {
            here.as_deref()
                .and_then(|here| fixture.path().strip_prefix(here).ok())
                .unwrap_or(fixture.path())
                .to_owned()
        })
        .collect())
}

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

fn load_requirements(path: &Path) -> Result<Vec<CoverageUnit>, CliError> {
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
