use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::project as project_contracts;
use std::ops::Range;

use serde::Deserialize;
use toml_edit::Document;

use super::{
    ProjectDiscovery, ProjectManifest, ProjectManifestLoadReport, ProjectManifestMetadata,
    ProjectManifestSource, ProjectManifestSourceLoadReport, ProjectScene,
};
use crate::{project::spans::toml_error_span, toml_spans::TomlSpanIndex};

impl ProjectManifest {
    #[must_use]
    pub fn load_str(file: impl Into<String>, source: &str) -> ProjectManifestLoadReport {
        let file = file.into();
        let document = match parse_document(source) {
            Ok(document) => document,
            Err((detail, range)) => {
                return ProjectManifestLoadReport {
                    manifest: None,
                    diagnostics: vec![malformed_diagnostic(&file, source, detail, range)],
                };
            }
        };
        match toml_edit::de::from_document::<RawProjectManifest>(document) {
            Ok(raw) => ProjectManifestLoadReport {
                manifest: Some(raw.into_manifest()),
                diagnostics: Vec::new(),
            },
            Err(error) => ProjectManifestLoadReport {
                manifest: None,
                diagnostics: vec![malformed_diagnostic(
                    &file,
                    source,
                    error.to_string(),
                    error.span(),
                )],
            },
        }
    }

    /// Parse a project manifest once and retain source-backed TOML ranges for
    /// validation and freshness diagnostics.
    #[must_use]
    pub fn load_str_with_spans(
        file: impl Into<String>,
        source: &str,
    ) -> ProjectManifestSourceLoadReport {
        let file = file.into();
        let document = match parse_document(source) {
            Ok(document) => document,
            Err((detail, range)) => {
                return ProjectManifestSourceLoadReport {
                    source: None,
                    diagnostics: vec![malformed_diagnostic(&file, source, detail, range)],
                };
            }
        };
        let spans = TomlSpanIndex::from_document(&document);
        let raw = match toml_edit::de::from_document::<RawProjectManifest>(document) {
            Ok(raw) => raw,
            Err(error) => {
                return ProjectManifestSourceLoadReport {
                    source: None,
                    diagnostics: vec![malformed_diagnostic(
                        &file,
                        source,
                        error.to_string(),
                        error.span(),
                    )],
                };
            }
        };

        ProjectManifestSourceLoadReport {
            source: Some(ProjectManifestSource {
                file,
                source_text: source.to_owned(),
                manifest: raw.into_manifest(),
                spans,
            }),
            diagnostics: Vec::new(),
        }
    }
}

fn parse_document(source: &str) -> Result<Document<String>, (String, Option<Range<usize>>)> {
    Document::parse(source.to_owned()).map_err(|error| (error.to_string(), error.span()))
}

fn malformed_diagnostic(
    file: &str,
    source: &str,
    detail: String,
    range: Option<Range<usize>>,
) -> crate::Diagnostic {
    project_contracts::MALFORMED_MANIFEST.error(
        format!("malformed project manifest: {detail}"),
        toml_error_span(file, source, range),
        arguments::Detail { detail },
    )
}

impl ProjectManifestSource {
    /// The source path used for diagnostics.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Return the exact TOML text supplied to the loader.
    #[must_use]
    pub fn source_text(&self) -> String {
        self.source_text.clone()
    }

    pub(crate) fn source_text_ref(&self) -> &str {
        &self.source_text
    }

    pub(crate) fn spans_ref(&self) -> &TomlSpanIndex {
        &self.spans
    }

    /// Borrow the decoded project manifest.
    #[must_use]
    pub fn manifest(&self) -> &ProjectManifest {
        &self.manifest
    }

    /// Where a setting is, such as `["bindings", "unity", "path"]`; the file's start when it isn't
    /// set.
    #[must_use]
    pub fn key_span(&self, path: &[&str]) -> crate::SourceSpan {
        super::spans::key_span(&self.file, &self.source_text, &self.spans, path)
    }

    /// Resolve a scene field through its decoded TOML path.
    #[must_use]
    pub fn scene_key_span(&self, scene_index: usize, key: &str) -> crate::SourceSpan {
        super::spans::scene_key_span_with_index(
            &self.file,
            &self.source_text,
            &self.spans,
            scene_index,
            key,
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectManifest {
    format_version: Option<u32>,
    #[serde(default)]
    project: RawProjectMetadata,
    #[serde(default)]
    discovery: RawProjectDiscovery,
    #[serde(default)]
    recording: RawProjectRecording,
    #[serde(default)]
    prose: RawProjectProse,
    #[serde(default)]
    format: RawProjectFormat,
    #[serde(default)]
    saves: RawProjectSaves,
    #[serde(default)]
    bindings: RawProjectBindings,
    #[serde(default)]
    scenes: Vec<RawProjectScene>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectRecording {
    #[serde(default)]
    direction: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectFormat {
    #[serde(default)]
    indent: crate::Indent,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectSaves {
    baseline: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectBindings {
    unity: Option<RawUnityBindings>,
    godot: Option<RawGodotBindings>,
    typescript: Option<RawTypeScriptBindings>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUnityBindings {
    path: String,
    namespace: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGodotBindings {
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTypeScriptBindings {
    path: String,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectProse {
    #[serde(default)]
    enabled: bool,
    language: Option<String>,
    #[serde(default)]
    dictionaries: Vec<String>,
    #[serde(default)]
    ignore_rules: Vec<String>,
    #[serde(default)]
    ignore_speakers: Vec<String>,
    #[serde(default)]
    ignore_ids: Vec<String>,
    #[serde(default)]
    metadata_keys: Vec<String>,
    speaker_names: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectDiscovery {
    #[serde(default)]
    source_roots: Option<Vec<String>>,
    #[serde(default)]
    excludes: Vec<String>,
    #[serde(default)]
    catalogs: Vec<String>,
    #[serde(default)]
    fixtures: Vec<String>,
}

impl RawProjectManifest {
    fn into_manifest(self) -> ProjectManifest {
        ProjectManifest {
            format_version: self.format_version,
            project: ProjectManifestMetadata {
                content_set: self.project.content_set,
                version: self.project.version,
                schema: self.project.schema,
            },
            discovery: ProjectDiscovery {
                source_roots: self
                    .discovery
                    .source_roots
                    .unwrap_or_else(|| ProjectDiscovery::default().source_roots),
                excludes: self.discovery.excludes,
                catalogs: self.discovery.catalogs,
                fixtures: self.discovery.fixtures,
            },
            recording: super::ProjectRecording {
                direction: self.recording.direction,
            },
            prose: super::ProjectProse {
                enabled: self.prose.enabled,
                language: self.prose.language,
                dictionaries: self.prose.dictionaries,
                ignore_rules: self.prose.ignore_rules,
                ignore_speakers: self.prose.ignore_speakers,
                ignore_ids: self.prose.ignore_ids,
                metadata_keys: self.prose.metadata_keys,
                speaker_names: self.prose.speaker_names.unwrap_or(true),
            },
            format: super::ProjectFormat {
                indent: self.format.indent,
            },
            saves: super::ProjectSaves {
                baseline: self.saves.baseline,
            },
            bindings: super::ProjectBindings {
                unity: self.bindings.unity.map(|unity| super::UnityBindings {
                    path: unity.path,
                    namespace: unity.namespace,
                }),
                godot: self
                    .bindings
                    .godot
                    .map(|godot| super::GodotBindings { path: godot.path }),
                typescript: self
                    .bindings
                    .typescript
                    .map(|typescript| super::TypeScriptBindings {
                        path: typescript.path,
                    }),
            },
            scenes: self
                .scenes
                .into_iter()
                .map(RawProjectScene::into_scene)
                .collect(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectMetadata {
    content_set: Option<String>,
    version: Option<String>,
    schema: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProjectScene {
    id: String,
    title: Option<String>,
    presentation: Option<String>,
    asset: String,
    block: String,
    #[serde(default)]
    participants: Vec<String>,
    cinematic_scene: Option<String>,
}

impl RawProjectScene {
    fn into_scene(self) -> ProjectScene {
        ProjectScene {
            id: self.id,
            title: self.title.filter(|title| !title.trim().is_empty()),
            presentation: self.presentation,
            asset: self.asset,
            block: self.block,
            participants: self.participants,
            cinematic_scene: self.cinematic_scene,
        }
    }
}
