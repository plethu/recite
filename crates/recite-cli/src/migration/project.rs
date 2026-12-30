//! Prepare a complete project from the captured import.
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;

use recite_core::schema::{ProjectSchema, export_schema_manifest_json, load_schema_manifest_str};
use recite_import::{ImportReport, OriginalNames};
use recite_protocol::conversion::Readiness;

use super::game::{self, Game, GameOutcome};
use super::instructions::Instructions;
use super::{Inputs, Written, schema::CapturedSchema};
use crate::error::CliError;
use crate::fs::output_tree;

mod build;

mod manifest;

use manifest::{manifest, scenes};

const MANIFEST: &str = "recite.project.toml";
const SCHEMA: &str = "schema.json";
/// Where translations go, relative to the project.
const CATALOGS: &str = "locales";
const GITIGNORE: &str = "/build/\n";

pub(super) struct PreparedProject<'a> {
    report: &'a ImportReport,
    instructions: Option<Instructions<'a>>,
    files: Vec<(String, Vec<u8>)>,
    game: GameOutcome,
    readiness: Readiness,
}

impl<'a> PreparedProject<'a> {
    pub(super) const fn readiness(&self) -> Readiness {
        self.readiness
    }

    pub(super) fn prepare(
        report: &'a ImportReport,
        inputs: &'a Inputs,
        default_block: &str,
        schema: Option<&CapturedSchema>,
        game: Option<Game>,
    ) -> Result<Self, CliError> {
        let instructions = Instructions::new(report, inputs, schema.is_some())?;
        let own_schema = own_schema(report, game)?;
        let used = own_schema
            .as_ref()
            .map(|(_, own)| own)
            .or(schema.map(|given| &given.model));
        let game_outcome = match (game, used) {
            (None, _) => GameOutcome::NotAsked,
            (Some(_), None) => GameOutcome::NoSchema,
            (Some(game), Some(used)) => game::code(game, used, &report.variables)?
                .map_or(GameOutcome::NotNeeded, GameOutcome::Written),
        };
        let scenes = scenes(report, default_block, used);
        let game = game.filter(|_| matches!(game_outcome, GameOutcome::Written(_)));
        let manifest = manifest(&scenes, report.project.as_ref(), used.is_some(), game);
        let mut files = auxiliary_files(report);
        let schema_bytes = own_schema
            .as_ref()
            .map(|(manifest, _)| manifest.as_bytes())
            .or(schema.map(|schema| schema.bytes.as_slice()));
        if let Some(bytes) = schema_bytes {
            files.push((SCHEMA.to_owned(), bytes.to_vec()));
        }
        let (assets, readiness) = build::assets(report, &scenes, &manifest, used)?;
        files.extend(assets);
        files.push((MANIFEST.to_owned(), manifest.into_bytes()));
        let project = Self {
            report,
            instructions,
            files,
            game: game_outcome,
            readiness,
        };
        let paths = project
            .outputs()
            .map(|(path, _)| path)
            .chain(project.instructions.iter().map(|_| Instructions::FILE_NAME));
        output_tree::validate(Path::new(""), paths)?;
        Ok(project)
    }

    fn outputs(&self) -> impl Iterator<Item = (&str, &[u8])> {
        let game = match &self.game {
            GameOutcome::Written(code) => code.files.as_slice(),
            _ => &[],
        };
        self.report
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.source.as_bytes()))
            .chain(
                self.files
                    .iter()
                    .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
            )
            .chain(
                game.iter()
                    .map(|file| (file.path.as_str(), file.contents.as_bytes())),
            )
    }

    pub(super) fn write(self, root: &Path, guide_root: &Path) -> Result<Written, CliError> {
        let guide = self
            .instructions
            .as_ref()
            .map(|guide| guide.render(guide_root))
            .transpose()?;
        output_tree::publish(
            root,
            self.outputs().chain(
                guide
                    .as_ref()
                    .map(|text| (Instructions::FILE_NAME, text.as_bytes())),
            ),
        )?;
        Ok(Written {
            root: root.to_owned(),
            readiness: self.readiness,
            game: self.game,
            unconverted_passages: self
                .instructions
                .map_or(0, |instructions| instructions.count()),
        })
    }
}

fn auxiliary_files(report: &ImportReport) -> Vec<(String, Vec<u8>)> {
    let mut files = vec![(".gitignore".to_owned(), GITIGNORE.as_bytes().to_vec())];
    let originals = OriginalNames::from(report);
    if !originals.is_empty() {
        files.push((
            OriginalNames::FILE_NAME.to_owned(),
            originals.to_toml_string().into_bytes(),
        ));
    }
    let catalogs = report
        .project
        .as_ref()
        .map_or(&[][..], |project| &project.catalogs);
    let mut names = FileNames::new(catalogs.len());
    for catalog in catalogs {
        let name = names.take(&catalog.language);
        files.push((
            format!("{CATALOGS}/{name}.po"),
            catalog.contents.as_bytes().to_vec(),
        ));
    }
    files
}

/// Whether the dialogue asks anything of the game that Recite could write code for.
pub(super) fn needs_game_code(
    report: &ImportReport,
    schema: Option<&ProjectSchema>,
) -> Result<bool, CliError> {
    let own_schema = own_schema(report, None)?;
    let schema = own_schema.as_ref().map(|(_, schema)| schema).or(schema);
    Ok(schema.is_some_and(|schema| game::is_needed(schema, &report.variables)))
}

/// The schema that came with the import, or the one it worked out, with names that `game`'s code
/// can use.
fn own_schema(
    report: &ImportReport,
    game: Option<Game>,
) -> Result<Option<(Cow<'_, str>, ProjectSchema)>, CliError> {
    let load = |manifest| {
        load_schema_manifest_str(SCHEMA, manifest)
            .into_result()
            .map(|(schema, _)| schema)
            .map_err(|_| CliError::Diagnostics)
    };
    let project = report.project.as_ref();
    if let Some(manifest) = project.and_then(|project| project.schema.as_deref()) {
        return Ok(Some((manifest.into(), load(manifest)?)));
    }
    let Some(manifest) = report.schema.as_deref() else {
        return Ok(None);
    };
    let mut schema = load(manifest)?;
    let Some(game) = game else {
        return Ok(Some((manifest.into(), schema)));
    };
    game::add_code_names(game, &mut schema)?;
    let manifest = export_schema_manifest_json(&schema).map_err(|_| CliError::Diagnostics)?;
    Ok(Some((manifest.into(), schema)))
}

/// Names for files that are each called after something in the import.
struct FileNames {
    taken: BTreeSet<String>,
    /// How many digits a number has, so that files sort in the order they were named.
    digits: usize,
}

impl FileNames {
    /// Leaves room for a number and an extension in what file systems allow.
    const LONGEST: usize = 60;

    /// For `count` files.
    fn new(count: usize) -> Self {
        Self {
            taken: BTreeSet::new(),
            digits: count.to_string().len(),
        }
    }

    /// `name` as a file name that hasn't been taken, whatever its case.
    fn take(&mut self, name: &str) -> String {
        let safe = name
            .chars()
            .take(Self::LONGEST)
            .map(|character| match character {
                '-' | '_' => character,
                _ if character.is_alphanumeric() => character,
                _ => '_',
            })
            .collect::<String>();
        let digits = self.digits;
        std::iter::once(safe.clone())
            .chain((2..).map(|number: u32| format!("{safe}_{number:0digits$}")))
            .find(|name| self.taken.insert(name.to_lowercase()))
            .unwrap_or(safe)
    }
}

#[cfg(test)]
mod tests;
