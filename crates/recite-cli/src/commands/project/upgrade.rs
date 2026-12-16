//! `project upgrade`: moving `bind=` lines and choices to the game's inputs.
//!
//! The respelling is planned by the authoring kernel, so sources and catalogues change exactly as an
//! editor would change them. Inputs the project's schema lacks are declared in `--schema-source`,
//! and the schema the manifest names is exported again from it.

use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    AuthoringEditError, AuthoringKernel, AuthoringRequest, HoldReason, InputsUpgrade,
    SavedDocument, UpgradeSchemaAccess,
};
use recite_core::schema::{
    InputDefinition, ProjectSchema, SchemaSource, SchemaSourceEdit, SchemaSourceEditError,
    export_schema_manifest_json, export_schema_manifest_json_with_producer,
};
use recite_core::{DiagnosticSeverity, DocumentKey};
use recite_ui::UiArg;

use super::super::project_files::ProjectFiles;
use crate::args::ProjectUpgradeArgs;
use crate::diagnostics::{report_diagnostics, report_note};
use crate::error::CliError;
use crate::fs::{display_path, write_staged};
use crate::i18n::{Messages, MsgId};

pub(super) fn run(
    args: &ProjectUpgradeArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = ProjectFiles::load(&args.project_root, &[], stderr, messages)?;
    let source = args
        .schema_source
        .as_deref()
        .map(|path| schema_source(path, project.schema.as_ref(), stderr, messages))
        .transpose()?;
    let (kernel, paths) = kernel(&project)?;
    let snapshot = kernel.snapshot();
    let access = if source.is_some() {
        UpgradeSchemaAccess::Editable
    } else {
        UpgradeSchemaAccess::ReadOnly
    };
    let upgrade = match snapshot.plan_inputs_upgrade(access) {
        Ok(upgrade) => upgrade,
        Err(AuthoringEditError::ProjectHasErrors) => {
            let errors = snapshot
                .diagnostics()
                .iter()
                .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error);
            report_diagnostics(stderr, messages, errors)?;
            return Err(CliError::Diagnostics);
        }
        Err(_) => {
            report_diagnostics(stderr, messages, snapshot.diagnostics().iter())?;
            return Err(CliError::Diagnostics);
        }
    };
    let rewritten = match &upgrade.plan {
        Some(plan) => plan.apply(snapshot).map_err(|_| CliError::Diagnostics)?,
        None => Vec::new(),
    };

    if let Some((source_path, source)) = source
        && !upgrade.declarations.is_empty()
    {
        let declared = declare(source, &upgrade, stderr, messages)?;
        if !args.dry_run {
            let exported = export(declared.schema(), project.schema.as_ref(), stderr, messages)?;
            write_staged(&source_path, declared.source_text().as_bytes())?;
            if let Some(schema_path) = &project.schema_path {
                write_staged(schema_path, exported.as_bytes())?;
            }
        }
        for declaration in &upgrade.declarations {
            let message = if args.dry_run {
                MsgId::CliUpgradeWouldDeclare
            } else {
                MsgId::CliUpgradeDeclared
            };
            let arguments = [
                ("name", declaration.name.clone()),
                ("type", declaration.value_type.spelling().to_owned()),
                ("schema", display_path(&source_path)),
            ];
            writeln!(stderr, "{}", messages.format(message, arguments))?;
        }
    }
    if !args.dry_run {
        for (key, text) in &rewritten {
            if let Some(path) = paths.iter().find(|(candidate, _)| candidate == key) {
                write_staged(&path.1, text.as_bytes())?;
            }
        }
    }
    report(&upgrade, args.dry_run, stderr, messages)
}

/// The source TOML, once its export is shown to be the schema the project names.
fn schema_source(
    path: &Path,
    project_schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(PathBuf, SchemaSource), CliError> {
    let text = std::fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    let loaded = SchemaSource::load_str(display_path(path), &text);
    let Some(source) = loaded.source.filter(|_| loaded.diagnostics.is_empty()) else {
        report_diagnostics(stderr, messages, loaded.diagnostics.iter())?;
        return Err(CliError::Diagnostics);
    };
    if project_schema.map(ProjectSchema::canonical_fingerprint) != Some(source.schema_fingerprint())
    {
        return Err(CliError::SchemaSourceMismatch {
            path: path.to_owned(),
        });
    }
    Ok((path.to_owned(), source))
}

/// The authoring kernel over the project, with the file each document key was read from.
fn kernel(
    project: &ProjectFiles,
) -> Result<(AuthoringKernel, Vec<(DocumentKey, PathBuf)>), CliError> {
    let mut kernel = match &project.schema {
        Some(schema) => {
            AuthoringKernel::with_schema(schema.clone()).map_err(|_| CliError::Diagnostics)?
        }
        None => AuthoringKernel::new(),
    };
    let key = |key: &str| DocumentKey::new(key).map_err(|_| CliError::Diagnostics);
    let mut paths = Vec::new();
    let mut documents = Vec::new();
    for (name, text) in &project.documents {
        let key = key(name)?;
        paths.push((key.clone(), project.root.join(name)));
        documents.push(SavedDocument::new(key, text.as_str()));
    }
    let mut catalogs = Vec::new();
    for catalog in &project.catalogs {
        let key = key(&catalog.display)?;
        paths.push((key.clone(), catalog.path.clone()));
        catalogs.push(SavedDocument::new(key, catalog.source.as_str()));
    }
    let generation = kernel.snapshot().generation();
    kernel
        .apply(AuthoringRequest::new(generation, documents, []).with_catalogs(catalogs, []))
        .map_err(|_| CliError::Diagnostics)?;
    Ok((kernel, paths))
}

fn declare(
    mut source: SchemaSource,
    upgrade: &InputsUpgrade,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<SchemaSource, CliError> {
    for declaration in &upgrade.declarations {
        let edit = SchemaSourceEdit::AddInput {
            name: declaration.name.clone(),
            definition: InputDefinition::new(declaration.value_type),
        };
        match source.apply_edit(edit) {
            Ok(()) => {}
            Err(SchemaSourceEditError::Diagnostics(diagnostics)) => {
                report_diagnostics(stderr, messages, diagnostics.iter())?;
                return Err(CliError::Diagnostics);
            }
            Err(_) => return Err(CliError::Diagnostics),
        }
    }
    Ok(source)
}

/// The manifest JSON for the declared schema, kept under the producer the project's schema names.
fn export(
    declared: &ProjectSchema,
    project_schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<String, CliError> {
    let producer = project_schema
        .and_then(|schema| schema.producer_metadata.as_ref())
        .and_then(|metadata| metadata.producer.clone());
    let exported = match producer {
        Some(producer) => export_schema_manifest_json_with_producer(declared, producer),
        None => export_schema_manifest_json(declared),
    };
    exported.or_else(|diagnostics| {
        report_diagnostics(stderr, messages, diagnostics.iter())?;
        Err(CliError::Diagnostics)
    })
}

fn report(
    upgrade: &InputsUpgrade,
    dry_run: bool,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    if upgrade.upgraded == 0 && upgrade.held.is_empty() {
        writeln!(stderr, "{}", messages.text(MsgId::CliUpgradeNothing))?;
        return Ok(());
    }
    for declaration in &upgrade.declarations {
        if declaration.disagreement.is_empty() {
            continue;
        }
        let types = declaration
            .disagreement
            .iter()
            .map(|(value_type, count)| format!("{} ({count})", value_type.spelling()))
            .collect::<Vec<_>>()
            .join(", ");
        let arguments = [
            ("name", declaration.name.clone()),
            ("types", types),
            ("type", declaration.value_type.spelling().to_owned()),
        ];
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::CliUpgradeDisagreement, arguments)
        )?;
    }
    if upgrade.upgraded > 0 {
        let message = if dry_run {
            MsgId::CliUpgradeWouldMove
        } else {
            MsgId::CliUpgradeMoved
        };
        writeln!(
            stderr,
            "{}",
            messages.format(message, [("count", UiArg::from(upgrade.upgraded))])
        )?;
    }
    for held in &upgrade.held {
        let location = format!("{}:{}", held.document, held.line);
        let line = match &held.reason {
            HoldReason::Undeclared(inputs) => {
                let inputs = inputs
                    .iter()
                    .map(|(name, value_type)| format!("`{name}` ({})", value_type.spelling()))
                    .collect::<Vec<_>>()
                    .join(", ");
                messages.format(
                    MsgId::CliUpgradeHeldUndeclared,
                    [("location", location), ("inputs", inputs)],
                )
            }
            HoldReason::PluralInputNotInt { input, declared } => messages.format(
                MsgId::CliUpgradeHeldPlural,
                [
                    ("location", location),
                    ("input", input.clone()),
                    ("type", declared.spelling().to_owned()),
                ],
            ),
            _ => continue,
        };
        writeln!(stderr, "{line}")?;
    }
    if upgrade
        .held
        .iter()
        .any(|held| matches!(held.reason, HoldReason::Undeclared(_)))
    {
        report_note(
            stderr,
            messages,
            &messages.text(MsgId::CliUpgradeDeclareHint),
        )?;
    }
    Ok(())
}
