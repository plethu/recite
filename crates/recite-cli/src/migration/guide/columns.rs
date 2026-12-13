//! Which JSON field or CSV column holds what, for the guided import: a mapping file found beside
//! the records, or a guess from the column names that the writer confirms or corrects.
use std::fs;
use std::path::{Path, PathBuf};

use recite_import::{FieldMapping, record_fields};

use super::super::{Family, read_mapping};
use super::Prompt;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::MsgId;

#[derive(Clone, Copy)]
enum Role {
    Text,
    Block,
    Id,
    Speaker,
    Target,
}

impl Role {
    const ALL: [Self; 5] = [
        Self::Text,
        Self::Block,
        Self::Id,
        Self::Speaker,
        Self::Target,
    ];

    const fn label(self) -> MsgId {
        match self {
            Self::Text => MsgId::CliImportGuideRoleText,
            Self::Block => MsgId::CliImportGuideRoleBlock,
            Self::Id => MsgId::CliImportGuideRoleId,
            Self::Speaker => MsgId::CliImportGuideRoleSpeaker,
            Self::Target => MsgId::CliImportGuideRoleTarget,
        }
    }

    const fn required(self) -> bool {
        matches!(self, Self::Text | Self::Block)
    }

    /// Column names other tools and spreadsheets commonly use for this role, compared without
    /// case, spaces or underscores.
    const fn names(self) -> &'static [&'static str] {
        match self {
            Self::Text => &[
                "text", "line", "dialogue", "dialog", "body", "content", "message",
            ],
            Self::Block => &[
                "block",
                "node",
                "passage",
                "knot",
                "scene",
                "conversation",
                "title",
                "section",
            ],
            Self::Id => &["id", "lineid", "key", "stringid"],
            Self::Speaker => &["speaker", "character", "actor", "who", "name"],
            Self::Target => &["next", "target", "goto", "jump", "destination", "to"],
        }
    }
}

/// The mapping, with the file it was read from when the writer chose one, or `None` when input
/// ended.
pub(super) fn choose(
    prompt: &mut Prompt<'_>,
    family: Family,
    records: &Path,
    mappings: &[PathBuf],
) -> Result<Option<(FieldMapping, Option<PathBuf>)>, CliError> {
    if let Some(mapping) = mappings.first() {
        let question = prompt.messages.format(
            MsgId::CliImportGuideMappingFile,
            [("path", display_path(mapping))],
        );
        match prompt.confirm(&question, true)? {
            None => return Ok(None),
            Some(true) => return Ok(Some((read_mapping(mapping)?, Some(mapping.clone())))),
            Some(false) => {}
        }
    }
    let source = fs::read_to_string(records).map_err(|source| CliError::Read {
        path: records.to_owned(),
        source,
    })?;
    let fields = record_fields(family.into(), &source).unwrap_or_default();
    let guessed = guess(&fields);
    if guessed[0].is_some() && guessed[1].is_some() {
        let heading = prompt.messages.format(
            MsgId::CliImportGuideColumns,
            [("path", display_path(records))],
        );
        prompt.say(&heading)?;
        let rows = Role::ALL
            .iter()
            .zip(&guessed)
            .map(|(role, column)| {
                let column = column.map_or_else(
                    || prompt.messages.text(MsgId::CliImportGuideColumnUnused),
                    |index| {
                        prompt.messages.format(
                            MsgId::CliImportGuideColumnFrom,
                            [("column", fields[index].clone())],
                        )
                    },
                );
                (prompt.messages.text(role.label()), column)
            })
            .collect::<Vec<_>>();
        let width = rows
            .iter()
            .map(|(label, _)| label.chars().count())
            .max()
            .unwrap_or_default();
        for (label, column) in rows {
            prompt.say(&format!("  {label:<width$}  {column}"))?;
        }
        let question = prompt.messages.text(MsgId::CliImportGuideColumnsConfirm);
        match prompt.confirm(&question, true)? {
            None => return Ok(None),
            Some(true) => return Ok(Some((mapping(&fields, guessed), None))),
            Some(false) => {}
        }
    }
    let Some(chosen) = ask_each(prompt, &fields, guessed)? else {
        return Ok(None);
    };
    Ok(Some((mapping(&fields, chosen), None)))
}

/// Asks for every role by number, offering the guess as the default.
fn ask_each(
    prompt: &mut Prompt<'_>,
    fields: &[String],
    guessed: [Option<usize>; 5],
) -> Result<Option<[Option<usize>; 5]>, CliError> {
    prompt.section(&prompt.messages.text(MsgId::CliImportGuideColumnsChoose))?;
    prompt.list_or_none(fields)?;
    let mut chosen = guessed;
    for (slot, role) in Role::ALL.into_iter().enumerate() {
        let label = prompt.messages.text(role.label());
        loop {
            let answer = if role.required() {
                let default = chosen[slot].unwrap_or_default();
                prompt.choose(&label, fields, default)?.map(Some)
            } else {
                prompt.choose_or_none(&label, fields, chosen[slot])?
            };
            let Some(column) = answer else {
                return Ok(None);
            };
            // A column already given to another role would leave the mapping ambiguous.
            let owner = Role::ALL
                .iter()
                .zip(&chosen)
                .enumerate()
                .find(|(other, (_, owned))| {
                    *other != slot && column.is_some() && **owned == column
                });
            if let Some((_, (other, _))) = owner {
                let taken = prompt.messages.format(
                    MsgId::CliImportGuideColumnTaken,
                    [
                        (
                            "column",
                            column.map_or_else(String::new, |index| fields[index].clone()),
                        ),
                        ("role", prompt.messages.text(other.label())),
                    ],
                );
                prompt.retry(&taken)?;
                continue;
            }
            chosen[slot] = column;
            break;
        }
    }
    Ok(Some(chosen))
}

/// The column each role most likely uses, in [`Role::ALL`] order, never one column twice.
fn guess(fields: &[String]) -> [Option<usize>; 5] {
    let normal = fields
        .iter()
        .map(|field| {
            field
                .chars()
                .filter(|character| !matches!(character, ' ' | '_' | '-'))
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    let mut guessed = [None; 5];
    for (slot, role) in Role::ALL.into_iter().enumerate() {
        let earlier = &guessed[..slot];
        let column = role
            .names()
            .iter()
            .filter_map(|name| normal.iter().position(|field| field == name))
            .find(|index| !earlier.contains(&Some(*index)));
        guessed[slot] = column;
    }
    guessed
}

fn mapping(fields: &[String], chosen: [Option<usize>; 5]) -> FieldMapping {
    let name = |column: Option<usize>| column.map(|index| fields[index].clone());
    let [text, block, id, speaker, target] = chosen;
    let mut mapping = FieldMapping::new(
        name(block).unwrap_or_default(),
        name(text).unwrap_or_default(),
    );
    mapping.id = name(id);
    mapping.speaker = name(speaker);
    mapping.target = name(target);
    mapping
}

#[cfg(test)]
mod tests;
