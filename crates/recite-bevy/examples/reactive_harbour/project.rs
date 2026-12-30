use std::{fs, path::Path};

use bevy_app::App;
use recite_bevy::{ReciteCatalog, ReciteDialogueAsset};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    LocaleId,
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    project::ProjectManifest,
    schema::load_schema_manifest_str,
};

use super::Result;

pub(super) fn load(app: &mut App, root: &Path) -> Result<(ReciteDialogueAsset, String)> {
    let manifest = ProjectManifest::load_str(
        "recite.project.toml",
        &fs::read_to_string(root.join("recite.project.toml"))?,
    );
    let manifest = manifest.manifest.ok_or("invalid harbour project")?;
    let scene = manifest
        .scenes
        .iter()
        .find(|scene| scene.id == "harbour")
        .ok_or("missing harbour scene")?;
    let schema_path = manifest.project.schema.ok_or("missing harbour schema")?;
    let schema =
        load_schema_manifest_str(&schema_path, &fs::read_to_string(root.join(&schema_path))?)
            .schema
            .ok_or("invalid harbour schema")?;
    let source_path = "scenes/harbour.recite";
    let options = CompileOptions::new(
        CompilerVersion::new(env!("CARGO_PKG_VERSION"))?,
        CompiledAssetId::new(scene.asset.as_str())?,
        SourceMapId::new("harbour.map")?,
        schema.canonical_fingerprint(),
    );
    let report = CompileRequest::new(
        [CompileInput::new(
            source_path,
            fs::read_to_string(root.join(source_path))?,
        )],
        options,
        Some(&schema),
    )
    .asset()?;
    assert!(report.is_ok(), "{:?}", report.diagnostics);
    let asset = ReciteDialogueAsset::from_bytes(
        &report
            .asset
            .ok_or("missing compiled harbour scene")?
            .messagepack,
    )?;
    let po_path = "locales/fr.po";
    app.world_mut()
        .resource_mut::<ReciteCatalog>()
        .0
        .import_po(
            &LocaleId::new("fr")?,
            po_path,
            &fs::read_to_string(root.join(po_path))?,
        )?;
    Ok((asset, scene.block.clone()))
}
