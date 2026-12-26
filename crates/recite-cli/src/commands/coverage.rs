//! `coverage`: which dialogue a set of runtime fixtures reached.

mod asset;
mod generate;
mod json;
mod overall;
mod report;
mod requirements;

use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    CoverageError, CoverageScope, CoverageUnit, DialoguePaths, FixtureIdentity, FixtureRun,
};
use recite_core::BlockId;
use recite_core::compiled::CompiledDialogue;

use asset::SharedAsset;
use generate::Missing;
use overall::{Overall, Unmet};

use crate::args::{CoverageArgs, ReportFormat};
use crate::diagnostics::{diagnostic_records, report_diagnostics_in};
use crate::dialogue_locale::LoadedDialoguePreview;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{
    Scene, fixture_scene, load_schema, project_here_or, warn_keyed_choices, warn_unnamed_scene,
};
use crate::i18n::Messages;
use crate::runtime_fixture::dialogue_preview_from_fixture;
use recite_config::{ProjectDiscoveryReport, discover_project};
use recite_core::project::ProjectScene;
use recite_core::schema::ProjectSchema;
use recite_fixture::{PlayedReplies, RuntimeFixture, starter_fixtures};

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
    let project = project_around(&scenes[0].asset);
    let context = Context {
        args,
        schema: project.as_ref().map_or(Ok(None), declared_schema)?,
        project,
        required: args
            .require
            .as_deref()
            .map(requirements::load)
            .transpose()?,
        scope: if scenes.len() > 1 {
            CoverageScope::Scene
        } else {
            CoverageScope::Dialogue
        },
        messages,
    };
    let fixtures = fixture_paths(&scenes[0].asset, args)?
        .iter()
        .map(|path| SceneFixture::load(path, &project_scenes, stderr, messages))
        .collect::<Result<Vec<_>, _>>()?;
    let mut overall = Overall::new(context.required.clone().unwrap_or_default());
    let mut missing = Vec::new();
    let mut upcoming = scenes.iter().enumerate().peekable();
    while let Some(first) = upcoming.next() {
        let asset = SharedAsset::load(&first.1.asset)?;
        let paths = DialoguePaths::new(asset.dialogue(), context.schema.as_ref());
        overall.add_dialogue(&paths);
        let mut next = Some(first);
        while let Some((index, scene)) = next {
            if index > 0 {
                writeln!(stdout)?;
            }
            let fixtures = fixtures
                .iter()
                .filter(|fixture| fixture.runs(scene))
                .map(|fixture| &fixture.loaded)
                .collect::<Vec<_>>();
            let starters = context.report(
                scene,
                asset.dialogue(),
                &paths,
                &fixtures,
                &mut overall,
                stdout,
            )?;
            missing.extend(starters);
            next = upcoming.next_if(|(_, scene)| asset.matches(&scene.asset));
        }
    }
    let unmet = overall.unmet();
    if args.format == ReportFormat::Text {
        context.conclude(&overall, &unmet, stdout, stderr)?;
    }
    if let (true, Some(project)) = (args.generate_missing, &context.project) {
        generate::write(project.manifest(), &missing, stderr, messages)?;
    }
    if unmet.is_empty() {
        Ok(())
    } else {
        Err(CliError::Diagnostics)
    }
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

struct Context<'a> {
    args: &'a CoverageArgs,
    project: Option<ProjectDiscoveryReport>,
    schema: Option<ProjectSchema>,
    required: Option<Vec<CoverageUnit>>,
    scope: CoverageScope,
    messages: &'a Messages,
}

impl Context<'_> {
    /// Reports one scene's coverage, and what its fixtures miss when that was asked for.
    fn report(
        &self,
        scene: &Scene,
        dialogue: &CompiledDialogue,
        paths: &DialoguePaths<'_>,
        fixtures: &[&LoadedFixture],
        overall: &mut Overall,
        stdout: &mut dyn Write,
    ) -> Result<Option<Missing>, CliError> {
        let runs = fixtures
            .iter()
            .map(|fixture| fixture.observe(dialogue, &scene.block, self.args.max_steps))
            .collect::<Result<Vec<_>, _>>()?;
        let entry = BlockId::new(&scene.block)?;
        let malformed = |error: CoverageError| CliError::MalformedCompiledAsset {
            reason: error.to_string(),
        };
        let paths = paths.scene(&entry).map_err(malformed)?;
        let report = paths.report(&runs, self.scope).map_err(malformed)?;
        let findings = paths.findings(&report);

        match self.args.format {
            ReportFormat::Text => {
                report::write_text(stdout, self.messages, &scene.asset, &report, &paths)?;
            }
            ReportFormat::Json => {
                let unmet = self.required.as_ref().map(|units| report.unmet(units));
                let findings = diagnostic_records(findings.iter().map(|found| &found.diagnostic))?;
                let document = json::json(&report, &paths, &findings, unmet.as_deref());
                serde_json::to_writer_pretty(&mut *stdout, &document)
                    .map_err(|error| CliError::Io(error.into()))?;
                writeln!(stdout)?;
            }
        }
        overall.add_scene(&paths, &report, findings);
        if !self.args.generate_missing {
            return Ok(None);
        }
        let starters = starter_fixtures(
            dialogue,
            &entry,
            scene.ids.first().map(String::as_str),
            &paths,
            &report,
        )?;
        Ok(Some(Missing::new(scene, starters, &paths, &report)))
    }

    fn conclude(
        &self,
        overall: &Overall,
        unmet: &[(&CoverageUnit, &Unmet)],
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> Result<(), CliError> {
        if self.scope == CoverageScope::Scene {
            report::write_unentered(stdout, self.messages, &overall.unentered())?;
        }
        report::write_unmet(stdout, self.messages, unmet)?;
        let findings = overall.findings();
        if !findings.is_empty() {
            let root = self
                .project
                .as_ref()
                .map(|project| project.manifest().project_root());
            writeln!(stderr)?;
            report_diagnostics_in(stderr, self.messages, findings.iter(), root)?;
        }
        Ok(())
    }
}

/// The project `asset` belongs to. Without one, or its schema, coverage only proves less.
fn project_around(asset: &Path) -> Option<ProjectDiscoveryReport> {
    let folder = asset
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    discover_project(folder).ok()
}

fn declared_schema(project: &ProjectDiscoveryReport) -> Result<Option<ProjectSchema>, CliError> {
    let path = project
        .manifest()
        .schema_path()
        .map_err(|source| CliError::ProjectSchema { source })?;
    Ok(path.and_then(|path| load_schema(&path).ok()?.schema))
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

fn fixture_paths(asset: &Path, args: &CoverageArgs) -> Result<Vec<PathBuf>, CliError> {
    if !args.fixture.is_empty() {
        return Ok(args.fixture.clone());
    }
    match crate::fs::project_fixtures(asset) {
        Err(CliError::ProjectDefault(ProjectDefaultError::FixturesRequired))
            if args.asset.is_none() =>
        {
            if args.generate_missing {
                Ok(Vec::new())
            } else {
                Err(ProjectDefaultError::CoverageFixturesRequired.into())
            }
        }
        paths => paths,
    }
}
