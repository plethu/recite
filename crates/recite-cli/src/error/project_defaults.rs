use crate::i18n::{Messages, MsgId};

/// Something a command takes from the project when it is not passed, and could not.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum ProjectDefaultError {
    /// A command that defaults to the project's sources ran where no project manifest exists.
    NoInputsOutsideProject,
    /// `compile` got no `--output` outside a project, or with sources or a schema of its own.
    OutputRequired,
    /// `compile --format structured` got no `--output`; its record describes one asset.
    StructuredOutputRequired,
    /// `--only metadata` found neither `--schema` nor a project schema.
    SchemaRequired,
    /// No `--fixture`, and the project selects no fixtures.
    FixturesRequired,
    /// No `--fixture` for `run` or `trace`, and the project selects several.
    FixtureAmbiguous {
        fixtures: Vec<String>,
    },
    /// No compiled asset, and there is no project here or it declares no scenes.
    AssetRequired,
    /// No compiled asset for `run` or `trace`, and the project's scenes use several.
    SceneAmbiguous {
        assets: Vec<String>,
    },
    /// `coverage` got no asset but `--block` or `--format json`, which need one of several scenes.
    CoverageSceneRequired,
    /// `coverage --generate-missing` would write a fixture that the project never runs.
    CoverageFixturePattern {
        fixture: String,
    },
    CoverageFixturesRequired,
    /// No `--block` and no single project scene that uses the asset.
    BlockRequired {
        asset: String,
    },
    /// No `--block`, and the project's scenes all use other assets.
    BlockUnused {
        asset: String,
        used: Vec<String>,
    },
    /// No `--block`, and several project scenes start the asset at different blocks.
    BlockAmbiguous {
        asset: String,
        blocks: Vec<String>,
    },
    /// `--scene` named no scene of the project.
    SceneUnknown {
        scene: String,
        scenes: Vec<String>,
    },
    /// `--block` named no block of the project.
    BlockUnknown {
        block: String,
    },
    /// A fixture's `[dialogue] scene` named no scene of the project.
    FixtureSceneUnknown {
        fixture: String,
        scene: String,
        scenes: Vec<String>,
    },
    /// `play --record` would give a fixture's scene the replies of a play from another block.
    RecordOtherScene {
        fixture: String,
        scene: String,
        block: String,
    },
    /// A project to play declares no scenes to start from.
    NoScenes,
    /// `play` was given a dialogue source file rather than a project or compiled asset.
    PlaySource {
        path: String,
    },
    /// `--scene` was given with a compiled asset rather than a project.
    SceneNeedsProject,
    /// `schema check` was given only one of `--expected` and `--actual`.
    SchemaFreshPair,
    /// `schema check` in a project whose manifest declares no schema.
    SchemaFreshNoSchema,
    /// `schema check` in a project with no registered producer.
    SchemaFreshNoProducer,
    /// The registered producer failed to export a schema to compare.
    SchemaProducer {
        detail: String,
    },
}

impl From<ProjectDefaultError> for super::CliError {
    fn from(error: ProjectDefaultError) -> Self {
        Self::ProjectDefault(error)
    }
}

impl std::fmt::Display for ProjectDefaultError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoInputsOutsideProject => formatter.write_str(
                "no paths given and no recite.project.toml found here or above; pass the .recite files or directories to read",
            ),
            Self::OutputRequired => formatter.write_str(
                "pass --output: compiling outside a project, or given sources or --schema, writes one asset where you say",
            ),
            Self::StructuredOutputRequired => formatter.write_str(
                "pass --output with --format structured, which reports one asset; for a project's assets, run recite watch --format structured",
            ),
            Self::SchemaRequired => formatter.write_str(
                "--only metadata needs a schema: pass --schema, or declare [project].schema in recite.project.toml",
            ),
            Self::FixturesRequired => formatter.write_str(
                "pass --fixture, or select fixtures with [discovery].fixtures in recite.project.toml",
            ),
            Self::FixtureAmbiguous { fixtures } => write!(
                formatter,
                "pass --fixture: [discovery].fixtures in recite.project.toml selects {}",
                fixtures.join(", ")
            ),
            Self::AssetRequired => formatter.write_str(
                "pass a compiled asset: there is no recite.project.toml here, or it declares no scenes",
            ),
            Self::SceneAmbiguous { assets } => write!(
                formatter,
                "pass one scene's compiled asset: recite.project.toml has scenes in {}",
                assets.join(", ")
            ),
            Self::CoverageFixturesRequired => formatter.write_str(
                "no fixtures to run: pass --fixture, select some with [discovery].fixtures in recite.project.toml, or generate some with --generate-missing",
            ),
            Self::CoverageFixturePattern { fixture } => write!(
                formatter,
                "[discovery].fixtures in recite.project.toml doesn't select {fixture}, so the project would never run it; add a pattern that does"
            ),
            Self::CoverageSceneRequired => formatter.write_str(
                "pass one scene's compiled asset: --block and --format json report a single scene, and recite.project.toml declares several",
            ),
            Self::BlockRequired { asset } => write!(
                formatter,
                "pass --block: no scene in recite.project.toml uses {asset}"
            ),
            Self::BlockUnused { asset, used } => write!(
                formatter,
                "pass --block: no scene in recite.project.toml uses {asset}; its scenes use {}",
                used.join(", ")
            ),
            Self::SceneUnknown { scene, scenes } => write!(
                formatter,
                "recite.project.toml has no scene {scene}; its scenes are {}",
                scenes.join(", ")
            ),
            Self::BlockUnknown { block } => write!(formatter, "the project has no block {block}"),
            Self::FixtureSceneUnknown {
                fixture,
                scene,
                scenes,
            } => write!(
                formatter,
                "{fixture} names scene {scene}, which recite.project.toml doesn't declare; its scenes are {}",
                scenes.join(", ")
            ),
            Self::RecordOtherScene {
                fixture,
                scene,
                block,
            } => write!(
                formatter,
                "{fixture} is for scene {scene}, which doesn't start at block {block}; record to another fixture or play without --block"
            ),
            Self::NoScenes => formatter.write_str(
                "recite.project.toml declares no scenes to play; pass a compiled asset and --block",
            ),
            Self::PlaySource { path } => write!(
                formatter,
                "{path} is dialogue source; play its project folder, or compile it to a .recitec first"
            ),
            Self::SceneNeedsProject => formatter.write_str(
                "--scene picks a project scene; pass the project folder rather than a compiled asset",
            ),
            Self::BlockAmbiguous { asset, blocks } => write!(
                formatter,
                "pass --block: scenes in recite.project.toml start {asset} at {}",
                blocks.join(", ")
            ),
            Self::SchemaFreshPair => formatter.write_str(
                "pass both --expected and --actual, or neither to check the project here",
            ),
            Self::SchemaFreshNoSchema => {
                formatter.write_str("recite.project.toml declares no [project].schema to check")
            }
            Self::SchemaFreshNoProducer => formatter.write_str(
                "no recite.producer.toml registers a schema producer here; pass --expected and --actual to compare two exports",
            ),
            Self::SchemaProducer { detail } => write!(
                formatter,
                "the schema producer could not export a schema: {detail}"
            ),
        }
    }
}

impl ProjectDefaultError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::NoInputsOutsideProject => messages.text(MsgId::CliErrorNoInputsOutsideProject),
            Self::OutputRequired => messages.text(MsgId::CliErrorOutputRequired),
            Self::StructuredOutputRequired => {
                messages.text(MsgId::CliErrorStructuredOutputRequired)
            }
            Self::SchemaRequired => messages.text(MsgId::CliErrorSchemaRequired),
            Self::FixturesRequired => messages.text(MsgId::CliErrorFixturesRequired),
            Self::FixtureAmbiguous { fixtures } => messages.format(
                MsgId::CliErrorFixtureAmbiguous,
                [("fixtures", fixtures.join(", "))],
            ),
            Self::AssetRequired => messages.text(MsgId::CliErrorAssetRequired),
            Self::SceneAmbiguous { assets } => messages.format(
                MsgId::CliErrorSceneAmbiguous,
                [("assets", assets.join(", "))],
            ),
            Self::CoverageFixturesRequired => {
                messages.text(MsgId::CliErrorCoverageFixturesRequired)
            }
            Self::CoverageFixturePattern { fixture } => messages.format(
                MsgId::CliErrorCoverageFixturePattern,
                [("fixture", fixture.clone())],
            ),
            Self::CoverageSceneRequired => messages.text(MsgId::CliErrorCoverageSceneRequired),
            Self::BlockRequired { asset } => {
                messages.format(MsgId::CliErrorBlockRequired, [("asset", asset.clone())])
            }
            Self::BlockUnused { asset, used } => messages.format(
                MsgId::CliErrorBlockUnused,
                [("asset", asset.clone()), ("used", used.join(", "))],
            ),
            Self::SceneUnknown { scene, scenes } => messages.format(
                MsgId::CliErrorSceneUnknown,
                [("scene", scene.clone()), ("scenes", scenes.join(", "))],
            ),
            Self::BlockUnknown { block } => {
                messages.format(MsgId::CliErrorBlockUnknown, [("block", block.clone())])
            }
            Self::FixtureSceneUnknown {
                fixture,
                scene,
                scenes,
            } => messages.format(
                MsgId::CliErrorFixtureSceneUnknown,
                [
                    ("fixture", fixture.clone()),
                    ("scene", scene.clone()),
                    ("scenes", scenes.join(", ")),
                ],
            ),
            Self::RecordOtherScene {
                fixture,
                scene,
                block,
            } => messages.format(
                MsgId::CliErrorRecordOtherScene,
                [
                    ("fixture", fixture.clone()),
                    ("scene", scene.clone()),
                    ("block", block.clone()),
                ],
            ),
            Self::NoScenes => messages.text(MsgId::CliErrorNoScenes),
            Self::PlaySource { path } => {
                messages.format(MsgId::CliErrorPlaySource, [("path", path.clone())])
            }
            Self::SceneNeedsProject => messages.text(MsgId::CliErrorSceneNeedsProject),
            Self::BlockAmbiguous { asset, blocks } => messages.format(
                MsgId::CliErrorBlockAmbiguous,
                [("asset", asset.clone()), ("blocks", blocks.join(", "))],
            ),
            Self::SchemaFreshPair => messages.text(MsgId::CliErrorSchemaFreshPair),
            Self::SchemaFreshNoSchema => messages.text(MsgId::CliErrorSchemaFreshNoSchema),
            Self::SchemaFreshNoProducer => messages.text(MsgId::CliErrorSchemaFreshNoProducer),
            Self::SchemaProducer { detail } => {
                messages.format(MsgId::CliErrorSchemaProducer, [("detail", detail.clone())])
            }
        }
    }
}
