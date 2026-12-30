//! The files of a story, from the files and folders that someone names.
use std::path::{Path, PathBuf};

use super::discover::{Group, discover};
use super::yarn_project::{self, YarnProject};
use super::{Family, convert};
use crate::error::{CliError, ImportInputError};

pub(crate) struct Story {
    pub(super) family: Family,
    /// What was named, for writing the same command again.
    pub(super) named: Vec<PathBuf>,
    /// The file the story starts in comes first.
    pub(super) files: Vec<PathBuf>,
    /// The language it's written in, if its project says.
    pub(super) language: Option<String>,
    pub(super) translations: Vec<Translations>,
}

/// A file with a language's translations.
pub(super) struct Translations {
    pub(super) language: String,
    pub(super) path: PathBuf,
}

impl Story {
    /// The story in `named`, which can be files, folders and Yarn Spinner projects.
    pub(super) fn find(from: Option<Family>, named: &[PathBuf]) -> Result<Self, CliError> {
        if from == Some(Family::Articy) {
            return match named {
                [path] if path.is_dir() => Ok(Self {
                    named: named.to_vec(),
                    ..Self::of(Family::Articy, &[path.join("manifest.json")])
                }),
                [_] => Ok(Self::of(Family::Articy, named)),
                [first, second, ..] => Err(ImportInputError::SeparateProjects {
                    first: first.clone(),
                    second: second.clone(),
                }
                .into()),
                [] => Err(ImportInputError::NoInputs.into()),
            };
        }
        let mut story = Self::of(Family::Yarn, &[]);
        for path in named {
            if path.is_dir() {
                story.add_folder(path, from)?;
            } else if yarn_project::is_project(path) {
                story.add_project(path)?;
            } else {
                story.files.push(path.clone());
            }
        }
        Ok(Self {
            family: Family::resolve(from, &story.files)?,
            named: named.to_vec(),
            ..story
        })
    }

    /// `files`, on their own.
    fn of(family: Family, files: &[PathBuf]) -> Self {
        Self {
            family,
            named: files.to_vec(),
            files: files.to_vec(),
            language: None,
            translations: Vec::new(),
        }
    }

    fn add_project(&mut self, path: &Path) -> Result<(), CliError> {
        let YarnProject {
            files,
            language,
            translations,
        } = YarnProject::read(path)?;
        self.files.extend(start_first(files, Family::Yarn));
        self.language = self.language.take().or(language);
        self.translations.extend(translations);
        Ok(())
    }

    /// Adds the files in `folder` that are for `from`, or for the one tool it has a story from.
    fn add_folder(&mut self, folder: &Path, from: Option<Family>) -> Result<(), CliError> {
        let mut groups = discover(folder, usize::MAX)?.stories;
        match from {
            Some(from) => groups.retain(|group| group.family == from),
            // A game's folder can have data in JSON or CSV beside its story.
            None if groups.iter().any(|group| !group.family.has_records()) => {
                groups.retain(|group| !group.family.has_records());
            }
            None => {}
        }
        let mut groups = groups.into_iter();
        let Some(Group {
            family,
            files,
            is_project,
        }) = groups.next()
        else {
            return Err(ImportInputError::NoStory {
                path: folder.to_owned(),
            }
            .into());
        };
        if let Some(other) = groups.next() {
            return Err(if other.family == family {
                ImportInputError::SeparateProjects {
                    first: files[0].clone(),
                    second: other.files[0].clone(),
                }
            } else {
                ImportInputError::StoriesMixed {
                    path: folder.to_owned(),
                    first: family,
                    second: other.family,
                }
            }
            .into());
        }
        if is_project && family == Family::Yarn {
            return self.add_project(&files[0]);
        }
        self.files.extend(start_first(files, family));
        Ok(())
    }
}

fn start_first(mut files: Vec<PathBuf>, family: Family) -> Vec<PathBuf> {
    if files.len() > 1 {
        let start = likely_start(&files, family);
        files[..=start].rotate_right(1);
    }
    files
}

/// The file that defines a block called `Start`, the name Yarn Spinner and Twine give the opening
/// by default, or the first file. Records need their mapping to be read, so they keep the first.
pub(super) fn likely_start(files: &[PathBuf], family: Family) -> usize {
    if family.has_records() {
        return 0;
    }
    convert(&Story::of(family, files), None, None, None)
        .ok()
        .and_then(|converted| {
            let start = converted.report.files.iter().find(|file| {
                file.block_names()
                    .any(|name| name.eq_ignore_ascii_case("start"))
            })?;
            files.iter().position(|path| path.ends_with(&start.file))
        })
        .unwrap_or_default()
}
