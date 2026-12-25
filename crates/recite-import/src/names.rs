//! Recite block names for the blocks an import defines, and the target each jump is written with.
//!
//! A name Recite accepts is kept as written. Any other name has each character Recite rejects
//! replaced with `_`, then takes the first free `_2`, `_3`... suffix. A compiled block ID must be
//! unique across the project, so names are chosen across every file of the import, while a jump
//! names a block in another file by that file's path.
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::END_DIVERT_TARGET;
use recite_core::lexical::{NameProblem, check_name, is_name, is_name_continue};

use crate::ImportFile;

/// One of an import's files, by its place in the request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FileIndex(usize);

impl FileIndex {
    /// The file whose first block is the project's default.
    pub(crate) const FIRST: Self = Self(0);

    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    pub(crate) const fn get(self) -> usize {
        self.0
    }
}

pub(crate) struct BlockNames {
    paths: Vec<String>,
    /// Per file: original name to Recite name.
    files: Vec<BTreeMap<String, String>>,
    taken: TakenNames,
}

/// A jump target defined in more than one other file, so no one file can be chosen.
pub(crate) struct AmbiguousTarget {
    pub(crate) paths: Vec<String>,
}

impl AmbiguousTarget {
    pub(crate) fn detail(&self, target: &str) -> String {
        format!(
            "Jump target {target} is defined in several files: {}.",
            self.paths.join(", ")
        )
    }
}

impl BlockNames {
    /// Names for nothing yet, for reading files to learn which blocks they define.
    pub(crate) fn unresolved() -> Self {
        Self {
            paths: Vec::new(),
            files: Vec::new(),
            taken: TakenNames::default(),
        }
    }

    /// `defined` lists, for each of `files`, its block names in source order.
    pub(crate) fn new(files: &[ImportFile<'_>], defined: &[Vec<String>]) -> Self {
        let (names, taken) = name_files(defined);
        Self {
            paths: files
                .iter()
                .map(|file| file.recite_path.to_owned())
                .collect(),
            files: names,
            taken,
        }
    }

    /// The name block `original` is declared with in file `file`.
    pub(crate) fn local(&self, file: FileIndex, original: &str) -> String {
        self.files
            .get(file.0)
            .and_then(|names| names.get(original))
            .cloned()
            .unwrap_or_else(|| source_name(original))
    }

    /// How a jump in file `file` names block `original`. A block no imported file defines keeps
    /// its own name, so validation reports it as unknown.
    pub(crate) fn target(
        &self,
        file: FileIndex,
        original: &str,
    ) -> Result<String, AmbiguousTarget> {
        Ok(match self.find(file, original)? {
            Some(home) if home != file => {
                format!("{}::{}", self.paths[home.0], self.local(home, original))
            }
            _ => self.local(file, original),
        })
    }

    /// The name of the block that a jump in file `file` calls `original`, if there is one.
    pub(crate) fn resolve(
        &self,
        file: FileIndex,
        original: &str,
    ) -> Result<Option<String>, AmbiguousTarget> {
        let home = self.find(file, original)?;
        Ok(home.map(|home| self.local(home, original)))
    }

    fn find(&self, file: FileIndex, original: &str) -> Result<Option<FileIndex>, AmbiguousTarget> {
        if self.defines(file, original) {
            return Ok(Some(file));
        }
        let mut defining = (0..self.files.len())
            .map(FileIndex)
            .filter(|other| *other != file && self.defines(*other, original));
        match (defining.next(), defining.next()) {
            (home, None) => Ok(home),
            (first, Some(second)) => Err(AmbiguousTarget {
                paths: first
                    .into_iter()
                    .chain([second])
                    .chain(defining)
                    .map(|file| self.paths[file.0].clone())
                    .collect(),
            }),
        }
    }

    /// A name like `base` that no block has, which is then in use.
    pub(crate) fn unused(&mut self, base: &str) -> String {
        self.taken.claim_like(base)
    }

    fn defines(&self, file: FileIndex, original: &str) -> bool {
        self.files
            .get(file.0)
            .is_some_and(|names| names.contains_key(original))
    }
}

/// Valid names claim themselves first, in file order, so a valid name only gives way to an
/// earlier block with the same name.
fn name_files(defined: &[Vec<String>]) -> (Vec<BTreeMap<String, String>>, TakenNames) {
    let mut taken = TakenNames::default();
    taken.claim(END_DIVERT_TARGET);
    let mut files = vec![BTreeMap::new(); defined.len()];
    for (names, originals) in files.iter_mut().zip(defined) {
        for original in originals {
            if is_name(original) && taken.claim(original) {
                names.insert(original.clone(), original.clone());
            }
        }
    }
    for (names, originals) in files.iter_mut().zip(defined) {
        for original in originals {
            if names.contains_key(original) {
                continue;
            }
            let name = taken.claim_like(&source_name(original));
            names.insert(original.clone(), name);
        }
    }
    (files, taken)
}

/// Every name in use.
#[derive(Default)]
pub(crate) struct TakenNames {
    names: BTreeSet<String>,
    /// The last suffix each name was given, so that the next search starts there.
    suffixes: BTreeMap<String, usize>,
}

impl TakenNames {
    pub(crate) fn claim(&mut self, name: &str) -> bool {
        self.names.insert(name.to_owned())
    }

    /// Claims `base`, or the first of `base_2`, `base_3`... that's free.
    pub(crate) fn claim_like(&mut self, base: &str) -> String {
        if self.claim(base) {
            return base.to_owned();
        }
        let suffix = self.suffixes.entry(base.to_owned()).or_insert(1);
        loop {
            *suffix += 1;
            let name = format!("{base}_{suffix}");
            if self.names.insert(name.clone()) {
                return name;
            }
        }
    }
}

pub(crate) fn source_name(original: &str) -> String {
    let mut name = original.to_owned();
    while let Err(problem) = check_name(&name) {
        let range = problem.range(&name);
        match problem {
            NameProblem::Character {
                offset: 0,
                character,
            } if is_name_continue(character) => name.insert(0, '_'),
            NameProblem::FullWidth { ascii, .. } => {
                name.replace_range(range, ascii.encode_utf8(&mut [0; 4]))
            }
            NameProblem::NotNormalized { normalized } => name = normalized,
            _ => name.replace_range(range, "_"),
        }
    }
    name
}

#[cfg(test)]
mod tests;
