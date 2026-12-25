//! What a document needs before a project can be made from it.
use std::collections::BTreeSet;

use recite_config::is_excluded_source_name;
use recite_core::schema::ProjectSchema;

use super::findings::Findings;
use super::{Document, source};
use crate::ImportError;

/// Reports a path that a new project can't have, or where Recite wouldn't look.
pub(super) fn paths(
    document: &Document<'_>,
    findings: &mut Findings<'_>,
) -> Result<(), ImportError> {
    if document.files.iter().all(|file| file.blocks.is_empty()) {
        return findings.invalid("/files", "There's no dialogue in this project.");
    }
    let mut seen = BTreeSet::new();
    for (index, file) in document.files.iter().enumerate() {
        let problem = path_problem(&file.path).or_else(|| {
            (!seen.insert(file.path.to_lowercase()))
                .then(|| "Another file has the same path.".to_owned())
        });
        if let Some(problem) = problem {
            findings.invalid(&format!("/files/{index}/path"), &problem)?;
        }
    }
    Ok(())
}

fn path_problem(path: &str) -> Option<String> {
    /// What common file systems allow a name.
    const LONGEST_NAME: usize = 255;
    if let Some(character) = path
        .chars()
        .find(|character| matches!(character, '\\' | ':') || character.is_control())
    {
        return Some(format!("A path can't have {character:?} in it."));
    }
    let Some((folders, name)) = path
        .rsplit_once('/')
        .map(|(folders, name)| (Some(folders), name))
        .or(Some((None, path)))
        .filter(|(_, name)| name.trim_suffix(".recite").len() < name.len())
    else {
        return Some("A path needs to end in `.recite`.".to_owned());
    };
    let folders = folders.into_iter().flat_map(|folders| folders.split('/'));
    for part in folders.clone().chain([name]) {
        if matches!(part, "" | "." | "..") {
            return Some("A path needs to stay inside the project.".to_owned());
        }
        if part.len() > LONGEST_NAME {
            return Some("A name in this path is too long.".to_owned());
        }
        if is_excluded_source_name(part) {
            return Some(format!("Recite doesn't look for dialogue in `{part}`."));
        }
    }
    folders
        .filter(|folder| folder.ends_with(".recite") || folder.ends_with(".toml"))
        .map(|folder| format!("A folder can't be called `{folder}`."))
        .next()
}

pub(super) fn scenes(
    document: &Document<'_>,
    schema: Option<&ProjectSchema>,
    findings: &mut Findings<'_>,
) -> Result<(), ImportError> {
    let homes = source::homes(&document.files);
    let speakers = schema
        .map(|schema| &schema.speakers)
        .filter(|speakers| !speakers.is_empty());
    let mut seen = BTreeSet::new();
    for (index, scene) in document.scenes.iter().enumerate() {
        let pointer = format!("/scenes/{index}");
        if !seen.insert(&scene.id) {
            findings.invalid(&format!("{pointer}/id"), "Another scene has the same ID.")?;
        }
        if !homes.contains_key(scene.block.as_ref()) {
            findings.invalid(
                &format!("{pointer}/block"),
                "No block in the project has this ID.",
            )?;
        }
        for (index, speaker) in scene.participants.iter().enumerate() {
            if speakers.is_some_and(|speakers| !speakers.contains_key(speaker.as_ref())) {
                findings.invalid(
                    &format!("{pointer}/participants/{index}"),
                    &format!("The schema doesn't declare the speaker `{speaker}`."),
                )?;
            }
        }
    }
    Ok(())
}
