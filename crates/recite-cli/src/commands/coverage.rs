//! `coverage`: which dialogue a set of runtime fixtures reached.

mod report;

use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    ArmKey, CoverageUnit, FixtureIdentity, FixtureRun, coverage_report,
};
use recite_core::compiled::CompiledDialogue;
use recite_core::{BlockId, ChoiceId, LineId};
use serde::Deserialize;

use crate::args::{CoverageArgs, ReportFormat};
use crate::dialogue_locale::LoadedDialoguePreview;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{Scene, fixture_scene, project_here_or, warn_keyed_choices, warn_unnamed_scene};
use crate::i18n::Messages;
use crate::runtime_fixture::{dialogue_preview_from_fixture, load_compiled_asset};
use recite_core::project::ProjectScene;
use recite_fixture::{PlayedReplies, RuntimeFixture};

pub(super) fn run(
    args: &CoverageArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let (scenes, project_scenes) = match &args.asset {
        Some(asset) => {
            let scene = Scene {
                asset: asset.clone(),
                block: crate::fs::start_block(asset, args.block.as_deref())?,
                ids: Vec::new(),
            };
            (vec![scene], Vec::new())
        }
        None => project_scenes(args)?,
    };
    let fixtures = fixture_paths(&scenes[0].asset, &args.fixture)?
        .iter()
        .map(|path| SceneFixture::load(path, &project_scenes, stderr, messages))
        .collect::<Result<Vec<_>, _>>()?;
    let required = args.require.as_deref().map(load_requirements).transpose()?;
    let mut unmet = false;
    for (index, scene) in scenes.iter().enumerate() {
        if index > 0 {
            writeln!(stdout)?;
        }
        let fixtures = fixtures
            .iter()
            .filter(|fixture| fixture.runs(scene))
            .map(|fixture| &fixture.loaded)
            .collect::<Vec<_>>();
        unmet |= report_scene(args, scene, &fixtures, required.as_ref(), stdout, messages)?;
    }
    if unmet {
        return Err(CliError::Diagnostics);
    }
    Ok(())
}

/// The scenes of the project here, each from its own start block, with the project's scene
/// declarations. `--block` and the single JSON report each need one scene.
fn project_scenes(args: &CoverageArgs) -> Result<(Vec<Scene>, Vec<ProjectScene>), CliError> {
    let project = project_here_or(ProjectDefaultError::AssetRequired)?;
    let scenes = crate::fs::scenes_of(&project);
    if scenes.is_empty() {
        return Err(ProjectDefaultError::AssetRequired.into());
    }
    if scenes.len() > 1 && (args.block.is_some() || args.format == ReportFormat::Json) {
        return Err(ProjectDefaultError::CoverageSceneRequired.into());
    }
    let scenes = scenes
        .into_iter()
        .map(|scene| Scene {
            block: args.block.clone().unwrap_or(scene.block),
            ..scene
        })
        .collect();
    Ok((
        scenes,
        project.manifest().source().manifest().scenes.clone(),
    ))
}

/// A fixture with the project scene it names, if any.
struct SceneFixture {
    loaded: LoadedFixture,
    scene: Option<String>,
}

impl SceneFixture {
    /// Reads the fixture at `path` and checks the scene it names is one of `scenes`. A fixture
    /// for an asset given directly runs from that asset's block, whatever scene it names.
    fn load(
        path: &Path,
        scenes: &[ProjectScene],
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        let loaded = LoadedFixture::load(path)?;
        warn_keyed_choices(path, loaded.fixture(), stderr, messages)?;
        let scene = if scenes.is_empty() {
            None
        } else {
            let scene = fixture_scene(scenes, path, loaded.fixture())?;
            if scene.is_none() {
                warn_unnamed_scene(scenes, path, stderr, messages)?;
            }
            scene.map(|scene| scene.id.clone())
        };
        Ok(Self { loaded, scene })
    }

    /// Whether the fixture runs from `scene`: the scene it names, or any when it names none.
    fn runs(&self, scene: &Scene) -> bool {
        self.scene.as_ref().is_none_or(|id| scene.ids.contains(id))
    }
}

/// Reports one scene's coverage; whether it left a required unit unmet.
fn report_scene(
    args: &CoverageArgs,
    scene: &Scene,
    fixtures: &[&LoadedFixture],
    required: Option<&Vec<CoverageUnit>>,
    stdout: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    let asset = load_compiled_asset(&scene.asset)?;
    let runs = fixtures
        .iter()
        .map(|fixture| fixture.observe(&asset, &scene.block, args.max_steps))
        .collect::<Result<Vec<_>, _>>()?;
    let report = coverage_report(&asset, &BlockId::new(&scene.block)?, &runs).map_err(|error| {
        CliError::MalformedCompiledAsset {
            reason: error.to_string(),
        }
    })?;
    let unmet = required.map(|required| report.unmet(required));

    match args.format {
        ReportFormat::Text => {
            report::write_text(stdout, messages, &scene.asset, &report, unmet.as_deref())?;
        }
        ReportFormat::Json => {
            serde_json::to_writer_pretty(&mut *stdout, &report::json(&report, unmet.as_deref()))
                .map_err(|error| CliError::Io(error.into()))?;
            writeln!(stdout)?;
        }
    }
    Ok(unmet.is_some_and(|unmet| !unmet.is_empty()))
}

/// A fixture read once, to run from as many blocks as it needs.
pub(in crate::commands) struct LoadedFixture {
    fixture: RuntimeFixture,
    identity: FixtureIdentity,
    preview: Option<LoadedDialoguePreview>,
}

impl LoadedFixture {
    pub(in crate::commands) fn load(path: &Path) -> Result<Self, CliError> {
        let (fixture, identity) = recite_fixture::load_identified_fixture(path)?;
        let preview = dialogue_preview_from_fixture(&fixture)?
            .map(LoadedDialoguePreview::load)
            .transpose()?;
        Ok(Self {
            fixture,
            identity,
            preview,
        })
    }

    pub(in crate::commands) fn fixture(&self) -> &RuntimeFixture {
        &self.fixture
    }

    /// The replies the fixture gives running from `block`; none when it never reaches END.
    pub(in crate::commands) fn played_replies(
        &self,
        asset: &CompiledDialogue,
        block: &str,
        max_steps: u32,
    ) -> Result<Option<PlayedReplies>, CliError> {
        Ok(recite_fixture::played_replies(
            asset,
            block,
            &self.fixture,
            self.preview
                .as_ref()
                .map(LoadedDialoguePreview::traversal_preview),
            max_steps as usize,
        )?)
    }

    /// What the fixture reaches running from `block`, stopping after `max_steps`.
    pub(in crate::commands) fn observe(
        &self,
        asset: &CompiledDialogue,
        block: &str,
        max_steps: u32,
    ) -> Result<FixtureRun, CliError> {
        Ok(recite_fixture::observe_coverage(
            asset,
            block,
            &self.fixture,
            self.identity.clone(),
            self.preview
                .as_ref()
                .map(LoadedDialoguePreview::traversal_preview),
            max_steps as usize,
        )?)
    }
}

fn fixture_paths(asset: &Path, explicit: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    if explicit.is_empty() {
        crate::fs::project_fixtures(asset)
    } else {
        Ok(explicit.to_vec())
    }
}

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
