//! Imports the manifest/package JSON layout of articy:draft X.
mod graph;
mod localisation;
mod manifest;
mod wire;

use std::collections::{BTreeMap, BTreeSet};

use serde::de::DeserializeOwned;

use crate::builder::{Builder, Generated};
use crate::diagnostics::{ImportIssue, item};
use crate::ids::ImportedIds;
use crate::names::{BlockNames, FileIndex};
use crate::{
    ImportError, ImportFile, ImportItem, ImportReport, ImportRequest, ImportStatus, Location,
    Provenance, SourceFamily, validate,
};

use self::graph::{Graph, Package};
use self::manifest::Manifest;
use self::wire::{Definitions, Objects, Texts};

/// Names of the JSON files that must accompany an articy manifest. Every name must be a distinct
/// portable filename in the manifest's directory. Callers opening files must also enforce this
/// directory boundary on the filesystem.
pub fn articy_dependencies(source: &str) -> Result<Vec<String>, String> {
    Ok(Manifest::parse(source)?
        .dependencies()
        .map(str::to_owned)
        .collect())
}

pub(super) fn read(request: &ImportRequest<'_>) -> Result<ImportReport, ImportError> {
    let mut findings = Vec::new();
    let Some((manifest, files)) = request.files.split_first() else {
        findings.invalid("manifest.json", "", "Provide one articy manifest.")?;
        return validate::nothing(SourceFamily::Articy, findings);
    };
    if request.mapping.is_some() {
        findings.invalid(
            manifest.source_id,
            "",
            "Articy imports do not use a field mapping.",
        )?;
    }
    let report = match Manifest::parse(manifest.source) {
        Ok(layout) => load(request, manifest, files, &layout, &mut findings)?,
        Err(detail) => {
            findings.invalid(manifest.source_id, "", &detail)?;
            None
        }
    };
    match report {
        Some(report) => Ok(report),
        None => validate::nothing(SourceFamily::Articy, findings),
    }
}

fn load(
    request: &ImportRequest<'_>,
    manifest: &ImportFile<'_>,
    files: &[ImportFile<'_>],
    layout: &Manifest,
    findings: &mut Vec<ImportItem>,
) -> Result<Option<ImportReport>, ImportError> {
    let mut inputs = BTreeMap::new();
    for file in files {
        if inputs.insert(file.source_id, file.source).is_some() {
            findings.invalid(file.source_id, "", "Repeated manifest dependency input.")?;
        }
    }
    let required = layout.dependencies().collect::<BTreeSet<_>>();
    for &name in &required {
        if name.eq_ignore_ascii_case(manifest.source_id) {
            findings.invalid(
                manifest.source_id,
                "",
                "The manifest cannot reference itself as a dependency.",
            )?;
        } else if !inputs.contains_key(name) {
            findings.invalid(
                manifest.source_id,
                "",
                &format!("Missing manifest dependency `{name}`."),
            )?;
        }
    }
    for name in inputs.keys() {
        if !required.contains(name) {
            findings.invalid(name, "", "Input is not referenced by the articy manifest.")?;
        }
    }
    if !findings.is_empty() {
        return Ok(None);
    }
    let definitions = layout
        .definitions()
        .map(|name| decode::<Definitions>(name, inputs[name], findings))
        .transpose()?
        .flatten();
    let mut parents = BTreeMap::new();
    if let (Some(name), Some(definitions)) = (layout.definitions(), &definitions) {
        for (index, definition) in definitions.object_definitions.iter().enumerate() {
            if definition.kind.is_empty()
                || parents
                    .insert(definition.kind.as_str(), definition)
                    .is_some()
            {
                findings.invalid(
                    name,
                    &format!("/ObjectDefinitions/{index}/Type"),
                    "Empty or repeated object type.",
                )?;
            }
        }
    }
    let mut packages = Vec::new();
    for package in layout.included() {
        let file = package.objects.file_name.as_str();
        let objects = decode::<Objects>(file, inputs[file], findings)?;
        let (texts_file, texts) = match &package.texts {
            Some(texts) => {
                let name = texts.file_name.as_str();
                (
                    Some(name),
                    decode::<Texts>(name, inputs[name], findings)?.unwrap_or_default(),
                )
            }
            None => (None, Texts::new()),
        };
        if let Some(objects) = objects {
            packages.push(Package {
                file,
                objects: objects.objects,
                texts_file,
                texts,
            });
        }
    }
    if !findings.is_empty() {
        return Ok(None);
    }
    let languages = layout
        .languages
        .iter()
        .filter(|language| !language.is_voice_over)
        .map(|language| language.culture_name.as_str())
        .collect::<Vec<_>>();
    let graph = Graph::index(&packages, &parents, findings)?;
    if !findings.is_empty() {
        return Ok(None);
    }
    let Some(start) = graph.start(manifest.source_id, findings)? else {
        return Ok(None);
    };
    let start_first = std::iter::once(start).chain(
        graph
            .nodes
            .iter()
            .filter(move |node| node.id() != start.id() && node.is_flow()),
    );
    let block_ids = start_first
        .clone()
        .map(|node| node.id().to_owned())
        .collect();
    let names = BlockNames::new(std::slice::from_ref(manifest), &[block_ids]);
    let mut ids = ImportedIds::default();
    let mut builder = Builder::new(FileIndex::FIRST, manifest, request.indent, &names, &mut ids);
    let mut translations = Vec::new();
    for node in start_first {
        builder.block(node.id(), node.at(""))?;
        graph.write(node, &languages, &mut builder, &mut translations)?;
    }
    let mut generated = builder.finish()?;
    if let Some(at) = silent_cycle(&generated) {
        generated.items.push(item(
            ImportIssue::Invalid,
            at,
            "cycle",
            "This path loops without presenting any dialogue. Add a line or break the cycle.",
        )?);
    }
    let mut report = validate::report(SourceFamily::Articy, request.schema, vec![generated])?;
    if report.status != ImportStatus::Invalid {
        report.project = Some(localisation::project(&report, &languages, &translations));
    }
    Ok(Some(report))
}

// Inspect the emitted path: a script may have removed an edge or an unsupported
// fragment may have lost the only line that would let the player advance.
fn silent_cycle(generated: &Generated) -> Option<Provenance> {
    let blocks = generated
        .source
        .mappings
        .chunk_by(|_, next| next.construct != "block")
        .map(|block| (block[0].generated_id.as_str(), block))
        .collect::<BTreeMap<_, _>>();
    let mut current = generated.default_block.as_deref()?;
    let mut seen = BTreeMap::new();
    let mut lines = 0;
    loop {
        let block = blocks.get(current)?;
        if let Some(previous) = seen.insert(current, lines) {
            return (previous == lines).then(|| block[0].provenance.clone());
        }
        lines += block.iter().filter(|m| m.construct == "line").count();
        let jump = block.last().filter(|m| m.construct == "jump")?;
        current = &jump.generated_id;
    }
}

fn decode<T: DeserializeOwned>(
    file: &str,
    source: &str,
    findings: &mut Vec<ImportItem>,
) -> Result<Option<T>, ImportError> {
    if !source.trim_start().starts_with('{') {
        findings.invalid(file, "", "Expected an articy JSON object.")?;
        return Ok(None);
    }
    match serde_json::from_str(source) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(error) => {
            findings.invalid(file, "", &format!("Malformed articy JSON: {error}"))?;
            Ok(None)
        }
    }
}

trait Findings {
    fn invalid(&mut self, file: &str, pointer: &str, detail: &str) -> Result<(), ImportError>;
}

impl Findings for Vec<ImportItem> {
    fn invalid(&mut self, file: &str, pointer: &str, detail: &str) -> Result<(), ImportError> {
        self.push(item(
            ImportIssue::Invalid,
            at(file, pointer, ""),
            "articy",
            detail,
        )?);
        Ok(())
    }
}

fn at(file: &str, pointer: &str, key: &str) -> Provenance {
    Provenance {
        file: file.to_owned(),
        location: Location::Json {
            pointer: pointer.to_owned(),
        },
        record_key: key.to_owned(),
    }
}
