//! The script `recite export` writes and `recite stats` measures: a project's blocks, chosen by
//! scene or name, in one language.

use std::io::Write;

use recite_compiler::authoring::{Script, ScriptSources, script};
use recite_core::Diagnostic;

use crate::args::ScriptSelectionArgs;
use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, ProjectDefaultError};
use crate::i18n::Messages;

use super::project_files::ProjectFiles;

pub(super) struct ProjectScript {
    /// The scenes' titles, or the project folder's name when no scene was chosen.
    pub(super) title: String,
    pub(super) locale: Option<String>,
    /// The source's language, when the manifest names one.
    pub(super) source_language: Option<String>,
    pub(super) script: Script,
}

impl ProjectScript {
    pub(super) fn load(
        selection: &ScriptSelectionArgs,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        Self::load_reporting(selection, |diagnostics| {
            report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
        })
    }

    pub(super) fn load_reporting(
        selection: &ScriptSelectionArgs,
        mut diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
    ) -> Result<Self, CliError> {
        let files = ProjectFiles::load_reporting(&selection.project_root, &[], &mut diagnostics)?;
        let catalog = selection
            .locale
            .as_deref()
            .map(|locale| files.require_catalog(locale))
            .transpose()?;
        let dialogue = files.compile_reporting("script.recitec", diagnostics)?;
        let mut sources = ScriptSources::default();
        sources.schema = files.schema.as_ref();
        sources.direction_keys = &files.direction;
        sources.catalog = catalog;
        let whole = script(&dialogue, sources);

        let mut scenes = Vec::new();
        for id in &selection.scenes {
            let scene = files
                .scenes
                .iter()
                .find(|scene| &scene.id == id)
                .ok_or_else(|| ProjectDefaultError::SceneUnknown {
                    scene: id.clone(),
                    scenes: files.scenes.iter().map(|scene| scene.id.clone()).collect(),
                })?;
            scenes.push(scene);
        }
        if let Some(block) = selection
            .blocks
            .iter()
            .find(|block| !whole.blocks.iter().any(|known| &&known.id == block))
        {
            return Err(ProjectDefaultError::BlockUnknown {
                block: block.clone(),
            }
            .into());
        }
        let script = if scenes.is_empty() && selection.blocks.is_empty() {
            whole
        } else {
            let reached = whole.reachable_from(scenes.iter().map(|scene| scene.block.as_str()));
            let named = whole.only(selection.blocks.iter().map(String::as_str));
            whole.only(
                reached
                    .blocks
                    .iter()
                    .chain(&named.blocks)
                    .map(|block| block.id.as_str()),
            )
        };

        let title = if scenes.is_empty() {
            files
                .root
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        } else {
            scenes
                .iter()
                .map(|scene| scene.title.clone().unwrap_or_else(|| scene.id.clone()))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Ok(Self {
            title,
            locale: selection.locale.clone(),
            source_language: files.source_language.clone(),
            script,
        })
    }
}
