//! The new project's `recite.project.toml`.
use recite_core::schema::ProjectSchema;
use recite_import::{DEFAULT_LANGUAGE, ImportReport, ImportedProject};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

use super::super::game::Game;
use super::{CATALOGS, FileNames, SCHEMA};

const SCENE_ID: &str = "main";
/// A scene names at least one participant, and narration has no speaker to name.
const NARRATOR: &str = "narrator";

pub(super) struct Scene<'a> {
    id: &'a str,
    title: Option<&'a str>,
    presentation: Option<&'a str>,
    pub(super) asset: String,
    block: &'a str,
    participants: Vec<&'a str>,
    cinematic_scene: Option<&'a str>,
}

pub(super) fn scenes<'a>(
    report: &'a ImportReport,
    default_block: &'a str,
    schema: Option<&'a ProjectSchema>,
) -> Vec<Scene<'a>> {
    let imported = report
        .project
        .as_ref()
        .map_or(&[][..], |project| &project.scenes);
    if imported.is_empty() {
        return vec![Scene {
            id: SCENE_ID,
            title: None,
            presentation: None,
            asset: asset(SCENE_ID),
            block: default_block,
            participants: participants(report, schema),
            cinematic_scene: None,
        }];
    }
    let mut names = FileNames::new(imported.len());
    imported
        .iter()
        .map(|scene| Scene {
            id: &scene.id,
            title: scene.title.as_deref(),
            presentation: scene.presentation.as_deref(),
            asset: asset(&names.take(&scene.id)),
            block: &scene.block,
            participants: if scene.participants.is_empty() {
                participants(report, schema)
            } else {
                scene.participants.iter().map(String::as_str).collect()
            },
            cinematic_scene: scene.cinematic_scene.as_deref(),
        })
        .collect()
}

fn asset(name: &str) -> String {
    format!("build/{name}.recitec")
}

/// `game` is the one to write types for.
pub(super) fn manifest(
    scenes: &[Scene<'_>],
    project: Option<&ImportedProject>,
    schema: bool,
    game: Option<Game>,
) -> String {
    let mut document = DocumentMut::new();
    document["format_version"] = value(1);
    if schema {
        let mut table = Table::new();
        table["schema"] = value(SCHEMA);
        document["project"] = Item::Table(table);
    }
    if let Some(game) = game {
        let mut settings = Table::new();
        settings["path"] = value(game.calls());
        if let Some(namespace) = game.namespace() {
            settings["namespace"] = value(namespace);
        }
        let mut bindings = Table::new();
        bindings.set_implicit(true);
        bindings[game.table()] = Item::Table(settings);
        document["bindings"] = Item::Table(bindings);
    }
    if let Some(project) = project {
        if !project.catalogs.is_empty() {
            let mut discovery = Table::new();
            let catalogs = [format!("{CATALOGS}/*.po")].into_iter().collect::<Array>();
            discovery["catalogs"] = value(catalogs);
            document["discovery"] = Item::Table(discovery);
        }
        if project.language != DEFAULT_LANGUAGE {
            let mut prose = Table::new();
            prose["language"] = value(&project.language);
            document["prose"] = Item::Table(prose);
        }
    }
    let mut tables = ArrayOfTables::new();
    for scene in scenes {
        let mut table = Table::new();
        table["id"] = value(scene.id);
        if let Some(title) = scene.title {
            table["title"] = value(title);
        }
        if let Some(presentation) = scene.presentation {
            table["presentation"] = value(presentation);
        }
        table["asset"] = value(&scene.asset);
        table["block"] = value(scene.block);
        table["participants"] = value(scene.participants.iter().copied().collect::<Array>());
        if let Some(cinematic_scene) = scene.cinematic_scene {
            table["cinematic_scene"] = value(cinematic_scene);
        }
        tables.push(table);
    }
    document["scenes"] = Item::ArrayOfTables(tables);
    document.to_string()
}

/// The speakers the dialogue names; without any, the schema's first speaker or a narrator.
fn participants<'a>(report: &'a ImportReport, schema: Option<&'a ProjectSchema>) -> Vec<&'a str> {
    if !report.speakers.is_empty() {
        return report.speakers.iter().map(String::as_str).collect();
    }
    let declared = schema.and_then(|schema| schema.speakers.keys().next());
    vec![declared.map_or(NARRATOR, |speaker| speaker.as_str())]
}

#[cfg(test)]
mod tests;
