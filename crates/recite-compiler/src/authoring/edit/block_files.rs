//! Where a project names a block outside its dialogue: a scene's `block` in the manifest, and the
//! keys of a fixture's `[choices]`.

use std::ops::Range;
use std::sync::Arc;

use recite_core::SourceLineIndex;
use toml::Spanned;
use toml::de::{DeString, DeTable, DeValue};

use super::{AuthoringEditOperation, AuthoringEditPlan, SourceRange};
use crate::authoring::{AuthoringQuery, QueryResult};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockFileKind {
    Manifest,
    Fixture,
}

/// A manifest or fixture as it is now. `file` is however the caller tells its files apart.
#[derive(Clone, Debug)]
pub struct BlockFile<F> {
    pub file: F,
    pub kind: BlockFileKind,
    pub text: Arc<str>,
}

/// What a block rename changes in one manifest or fixture.
#[derive(Clone, Debug)]
pub struct BlockFileRename<F> {
    pub file: F,
    lines: SourceLineIndex,
    changes: Vec<(Range<usize>, String)>,
}

/// Why a manifest or fixture can't follow a block rename.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockFileRefusal<F> {
    /// Several dialogue files define the block, and these name it without saying which they mean.
    Shared { files: Vec<F> },
    /// The fixture already has a choice under the new name.
    Taken { file: F },
}

impl<F> BlockFileRename<F> {
    #[must_use]
    pub const fn source_index(&self) -> &SourceLineIndex {
        &self.lines
    }

    /// The replacements in source order.
    pub fn changes(&self) -> impl Iterator<Item = (SourceRange, &str)> {
        self.changes.iter().filter_map(|(range, text)| {
            let start = self.lines.position_for_byte_offset(range.start)?;
            let end = self.lines.position_for_byte_offset(range.end)?;
            Some((SourceRange::new(start, end), text.as_str()))
        })
    }

    #[must_use]
    pub fn renamed(&self) -> String {
        let mut text = self.lines.source().to_owned();
        for (range, replacement) in self.changes.iter().rev() {
            text.replace_range(range.clone(), replacement);
        }
        text
    }
}

impl AuthoringEditPlan {
    /// What this block rename changes in the project's manifest and fixtures, leaving out files
    /// that don't name the block. A plan that renames no block changes nothing.
    pub fn rename_in_block_files<F>(
        &self,
        snapshot: &AuthoringQuery<'_>,
        files: impl IntoIterator<Item = BlockFile<F>>,
    ) -> Result<Vec<BlockFileRename<F>>, BlockFileRefusal<F>> {
        let AuthoringEditOperation::RenameBlock { from, to } = self.operation() else {
            return Ok(Vec::new());
        };
        let (from, to) = (from.as_str(), to.as_str());
        let mut renames = Vec::new();
        for BlockFile { file, kind, text } in files {
            let lines = SourceLineIndex::new(text);
            // A file that isn't valid TOML gives what can still be read.
            let (table, _) = DeTable::parse_recoverable(lines.source());
            let changes = match kind {
                BlockFileKind::Manifest => scene_blocks(table.get_ref(), lines.source(), from, to),
                BlockFileKind::Fixture => {
                    let Some(changes) = choice_keys(table.get_ref(), lines.source(), from, to)
                    else {
                        return Err(BlockFileRefusal::Taken { file });
                    };
                    changes
                }
            };
            if !changes.is_empty() {
                renames.push(BlockFileRename {
                    file,
                    lines,
                    changes,
                });
            }
        }
        if !renames.is_empty() && defined_more_than_once(snapshot, from) {
            return Err(BlockFileRefusal::Shared {
                files: renames.into_iter().map(|rename| rename.file).collect(),
            });
        }
        Ok(renames)
    }
}

fn defined_more_than_once(snapshot: &AuthoringQuery<'_>, name: &str) -> bool {
    let (QueryResult::Ready(names) | QueryResult::Partial { value: names, .. }) =
        snapshot.project_block_names()
    else {
        return false;
    };
    names
        .iter()
        .filter(|block| block.as_str() == name)
        .nth(1)
        .is_some()
}

fn scene_blocks(
    manifest: &DeTable<'_>,
    text: &str,
    from: &str,
    to: &str,
) -> Vec<(Range<usize>, String)> {
    let scenes = manifest
        .get("scenes")
        .and_then(|scenes| scenes.get_ref().as_array());
    let mut changes = scenes
        .into_iter()
        .flatten()
        .filter_map(|scene| scene.get_ref().as_table()?.get("block"))
        .filter(|block| matches!(block.get_ref(), DeValue::String(name) if name == from))
        .map(|block| (block.span(), renamed(text, block.span(), to)))
        .collect::<Vec<_>>();
    changes.sort_by_key(|(range, _)| range.start);
    changes
}

/// The key of `[choices]` that names `from`, or `None` when `to` is there already.
fn choice_keys(
    fixture: &DeTable<'_>,
    text: &str,
    from: &str,
    to: &str,
) -> Option<Vec<(Range<usize>, String)>> {
    let Some(choices) = fixture
        .get("choices")
        .and_then(|choices| choices.get_ref().as_table())
    else {
        return Some(Vec::new());
    };
    let key = |name: &str| {
        choices
            .keys()
            .find(|key: &&Spanned<DeString<'_>>| key.get_ref() == name)
    };
    let Some(written) = key(from) else {
        return Some(Vec::new());
    };
    key(to)
        .is_none()
        .then(|| vec![(written.span(), renamed(text, written.span(), to))])
}

/// `to` in the quotes that `span` has, or in new ones where a bare key can't spell it.
fn renamed(text: &str, span: Range<usize>, to: &str) -> String {
    let written = text.get(span).unwrap_or_default();
    match written.chars().next() {
        Some('\'') => format!("'{to}'"),
        Some('"') => format!("\"{to}\""),
        _ if to.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
        }) =>
        {
            to.to_owned()
        }
        _ => format!("\"{to}\""),
    }
}
