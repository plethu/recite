mod freshness;
mod manifest;
mod spans;
mod validate;

use std::collections::BTreeMap;

use crate::{compiled::CompiledDialogue, compiled::SchemaFingerprint};

pub use freshness::{
    ProjectAssetFreshness, validate_project_freshness, validate_project_freshness_source,
};
pub use spans::project_scene_key_span;
pub use validate::{
    validate_project_manifest, validate_project_manifest_source, validate_project_scene_references,
};

/// Loaded `recite.project.toml` manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectManifest {
    /// The version of the project manifest syntax, when declared.
    pub format_version: Option<u32>,
    pub project: ProjectManifestMetadata,
    /// Filesystem discovery configuration for project-owned source files.
    pub discovery: ProjectDiscovery,
    pub recording: ProjectRecording,
    pub prose: ProjectProse,
    pub format: ProjectFormat,
    pub saves: ProjectSaves,
    pub bindings: ProjectBindings,
    pub scenes: Vec<ProjectScene>,
}

/// `[format]`: how tools lay out the `.recite` files they write.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectFormat {
    pub indent: crate::Indent,
}

/// `[bindings]`: the source files `recite schema bindings` writes for the game.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectBindings {
    pub unity: Option<UnityBindings>,
    pub godot: Option<GodotBindings>,
    pub typescript: Option<TypeScriptBindings>,
}

/// `[bindings.unity]`: a C# file with a type for each effect and condition in the schema.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct UnityBindings {
    /// Project-relative path of the file to write.
    pub path: String,
    pub namespace: Option<String>,
}

/// `[bindings.godot]`: a script with a type for each effect and condition in the schema.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct GodotBindings {
    /// Project-relative path of the file to write. Its name gives the script's class name.
    pub path: String,
}

/// `[bindings.typescript]`: a module with a type for each effect and condition in the schema.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct TypeScriptBindings {
    /// Project-relative path of the file to write.
    pub path: String,
}

/// `[saves]`: the release players' saves were taken against.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectSaves {
    /// A git revision, such as the last release tag, or a project-relative
    /// compiled asset. Save-impact tools compare the project against it.
    pub baseline: Option<String>,
}

/// `[prose]`: spelling and grammar checking of author-facing prose.
///
/// Checking never changes validation or compilation. Editors publish findings
/// only when `enabled` is set; `recite prose check` always reads these settings.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectProse {
    /// Whether editors check prose as it is typed.
    pub enabled: bool,
    /// BCP 47 tag of the prose language; `None` means the checker default.
    pub language: Option<String>,
    /// Project-relative word lists in declared order. The first one receives
    /// words that editors add.
    pub dictionaries: Vec<String>,
    /// Checker rule names reported nowhere in the project.
    pub ignore_rules: Vec<String>,
    /// Speakers whose lines are not checked, for intentional nonstandard speech.
    pub ignore_speakers: Vec<String>,
    /// Stable line or choice IDs whose prose is not checked.
    pub ignore_ids: Vec<String>,
    /// Metadata keys whose quoted string values are checked as prose.
    pub metadata_keys: Vec<String>,
    /// Whether the schema's speaker names and display names count as words.
    pub speaker_names: bool,
}

impl Default for ProjectProse {
    /// What a manifest without a `[prose]` table means.
    fn default() -> Self {
        Self {
            enabled: false,
            language: None,
            dictionaries: Vec::new(),
            ignore_rules: Vec::new(),
            ignore_speakers: Vec::new(),
            ignore_ids: Vec::new(),
            metadata_keys: Vec::new(),
            speaker_names: true,
        }
    }
}

/// `[recording]`: production settings for recording handoffs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectRecording {
    /// Line metadata keys that direct a performance, in declared order.
    pub direction: Vec<String>,
}

/// Project-owned source discovery settings.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectDiscovery {
    /// Project-relative source roots in declaration order.
    pub source_roots: Vec<String>,
    /// Project-relative slash-separated exclusion globs.
    pub excludes: Vec<String>,
    /// Project-relative slash-separated globs selecting the project's dialogue
    /// gettext PO catalogues. Empty when the project declares none.
    pub catalogs: Vec<String>,
    /// Project-relative slash-separated globs selecting the runtime fixtures that coverage runs.
    pub fixtures: Vec<String>,
}

impl Default for ProjectDiscovery {
    fn default() -> Self {
        Self {
            source_roots: vec![".".to_owned()],
            excludes: Vec::new(),
            catalogs: Vec::new(),
            fixtures: Vec::new(),
        }
    }
}

/// Result of loading a project manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectManifestLoadReport {
    pub manifest: Option<ProjectManifest>,
    pub diagnostics: Vec<crate::Diagnostic>,
}

/// A successfully parsed project manifest together with its source-backed
/// TOML ranges.
#[derive(Clone, Debug)]
pub struct ProjectManifestSource {
    pub(super) file: String,
    pub(super) source_text: String,
    pub(super) manifest: ProjectManifest,
    pub(super) spans: crate::toml_spans::TomlSpanIndex,
}

impl PartialEq for ProjectManifestSource {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file
            && self.source_text == other.source_text
            && self.manifest == other.manifest
    }
}

impl Eq for ProjectManifestSource {}

/// Result of loading a source-backed project manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectManifestSourceLoadReport {
    pub source: Option<ProjectManifestSource>,
    pub diagnostics: Vec<crate::Diagnostic>,
}

/// Top-level project manifest metadata.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectManifestMetadata {
    pub content_set: Option<String>,
    pub version: Option<String>,
    pub schema: Option<String>,
}

/// One scene entry in `recite.project.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectScene {
    pub id: String,
    /// A blank title loads as none.
    pub title: Option<String>,
    pub presentation: Option<String>,
    pub asset: String,
    pub block: String,
    pub participants: Vec<String>,
    pub cinematic_scene: Option<String>,
}

impl ProjectScene {
    /// What tools call the scene: its title, or its id as written.
    pub fn name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.id)
    }
}

/// Filesystem and decoded-asset data needed for freshness validation.
pub struct ProjectFreshnessInput<'a> {
    pub scene_index: usize,
    pub scene: &'a ProjectScene,
    pub asset: &'a CompiledDialogue,
    pub current_sources: BTreeMap<&'a str, Option<&'a str>>,
    pub current_schema_fingerprint: Option<SchemaFingerprint>,
}
