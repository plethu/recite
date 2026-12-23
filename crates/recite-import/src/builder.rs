use std::collections::BTreeSet;

use recite_core::ast::END_DIVERT_TARGET;
use recite_core::lexical::SPEAKER_FIELD;
use recite_core::{Indent, SourcePosition, SourceSpan, SpeakerId, StatementHeader};

use crate::diagnostics::{ImportIssue, item};
use crate::ids::ImportedIds;
use crate::names::{BlockNames, FileIndex};
use crate::{
    ImportError, ImportFile, ImportItem, ImportedSource, Location, Provenance, SourceMapping,
};

/// Generates one file's Recite source as its reader reports blocks, lines, choices and jumps.
pub(super) struct Builder<'a> {
    file: FileIndex,
    indent: Indent,
    names: &'a BlockNames,
    ids: &'a mut ImportedIds,
    generated: Generated,
    blocks: BTreeSet<String>,
    block: Option<String>,
    terminal: bool,
    prompt: bool,
    source_lines: usize,
}

/// One file's generated source and findings, before the files are validated together.
pub(super) struct Generated {
    pub(super) source: ImportedSource,
    pub(super) items: Vec<ImportItem>,
    pub(super) speakers: Vec<String>,
    /// Set only in the first file, whose first block is the default.
    pub(super) default_block: Option<String>,
}

impl Generated {
    pub(super) fn defined_blocks(self) -> Vec<String> {
        self.source
            .mappings
            .into_iter()
            .filter(|mapping| mapping.construct == "block")
            .filter_map(|mapping| mapping.original_id)
            .collect()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Target<'a> {
    Block(&'a str),
    End,
}

impl<'a> Builder<'a> {
    /// `index` is the file's position in the request.
    pub(super) fn new(
        index: FileIndex,
        file: &ImportFile<'_>,
        indent: Indent,
        names: &'a BlockNames,
        ids: &'a mut ImportedIds,
    ) -> Self {
        Self {
            file: index,
            indent,
            names,
            ids,
            generated: Generated {
                source: ImportedSource {
                    file: file.source_id.to_owned(),
                    path: file.recite_path.to_owned(),
                    source: String::new(),
                    mappings: Vec::new(),
                },
                items: Vec::new(),
                speakers: Vec::new(),
                default_block: None,
            },
            blocks: BTreeSet::new(),
            block: None,
            terminal: false,
            prompt: false,
            source_lines: 0,
        }
    }

    pub(super) fn provenance(&self, location: Location, key: impl Into<String>) -> Provenance {
        Provenance {
            file: self.generated.source.file.clone(),
            location,
            record_key: key.into(),
        }
    }

    pub(super) fn text_provenance(
        &self,
        line: usize,
        text: &str,
    ) -> Result<Provenance, ImportError> {
        let line = u32::try_from(line).map_err(|_| ImportError::PositionOverflow)?;
        let end =
            u32::try_from(text.chars().count() + 1).map_err(|_| ImportError::PositionOverflow)?;
        Ok(self.provenance(
            Location::Text {
                span: SourceSpan::new(
                    &self.generated.source.file,
                    SourcePosition::new(line, 1)?,
                    Some(SourcePosition::new(line, end)?),
                ),
            },
            line.to_string(),
        ))
    }

    pub(super) fn issue(
        &mut self,
        issue: ImportIssue,
        provenance: Provenance,
        construct: &str,
        detail: impl Into<String>,
    ) -> Result<(), ImportError> {
        self.generated
            .items
            .push(item(issue, provenance, construct, detail)?);
        Ok(())
    }

    pub(super) fn block(&mut self, name: &str, provenance: Provenance) -> Result<(), ImportError> {
        self.close_block();
        self.block = None;
        self.prompt = false;
        self.terminal = false;
        if name.is_empty() || !self.blocks.insert(name.to_owned()) {
            return self.issue(
                ImportIssue::Invalid,
                provenance,
                "block",
                format!("Empty or repeated block: {name}"),
            );
        }
        let target = self.names.local(self.file, name);
        let default = if self.file == FileIndex::FIRST && self.blocks.len() == 1 {
            self.generated.default_block = Some(target.clone());
            " default"
        } else {
            ""
        };
        self.record(&provenance, "block", Some(name), &target);
        self.append(&format!(":: {target}{default}\n"));
        self.block = Some(name.to_owned());
        Ok(())
    }

    pub(super) fn current_block(&self) -> Option<&str> {
        self.block.as_deref()
    }

    pub(super) fn line(
        &mut self,
        text: &str,
        speaker: Option<&str>,
        id: Option<&str>,
        provenance: Provenance,
    ) -> Result<(), ImportError> {
        if !self.accept_text(text, &provenance)? {
            return Ok(());
        }
        let text = text.trim();
        if speaker.is_some_and(|value| !speaker_value(value)) {
            return self.issue(
                ImportIssue::Invalid,
                provenance,
                "speaker",
                "Speaker must be a nonempty ID that fits one bare native header value.",
            );
        }
        if self.block.is_none() || self.terminal {
            return self.issue(
                ImportIssue::Unsupported,
                provenance,
                "line",
                "Text outside a block or after a terminal jump/choice group.",
            );
        }
        let stable = self
            .ids
            .assign(&self.generated.source.file, id, &provenance);
        let mut header = StatementHeader::line();
        if let Some(speaker) = speaker {
            header = header.field(SPEAKER_FIELD, speaker);
            if !self.generated.speakers.iter().any(|known| known == speaker) {
                self.generated.speakers.push(speaker.to_owned());
            }
        }
        self.record(&provenance, "line", id, stable.as_str());
        let body = self.indent.unit();
        self.append(&format!("{}\n{body}{text}\n", header.id(&stable)));
        self.prompt = true;
        Ok(())
    }

    pub(super) fn choice(
        &mut self,
        text: &str,
        target: Target<'_>,
        provenance: Provenance,
    ) -> Result<(), ImportError> {
        if !self.accept_text(text, &provenance)? {
            return Ok(());
        }
        let text = text.trim();
        if !self.prompt {
            return self.issue(
                ImportIssue::Unsupported,
                provenance,
                "choice",
                "Choice needs a preceding dialogue line and a static target.",
            );
        }
        let Some(target) = self.target_id(target, &provenance)? else {
            return Ok(());
        };
        let stable = self
            .ids
            .assign(&self.generated.source.file, None, &provenance);
        self.record(&provenance, "choice", None, stable.as_str());
        let header = StatementHeader::choice().id(&stable);
        let (choice, body) = (self.indent.levels(1), self.indent.levels(2));
        self.append(&format!(
            "{choice}{header}\n{body}{text}\n{body}-> {target}\n"
        ));
        self.terminal = true;
        Ok(())
    }

    pub(super) fn jump(
        &mut self,
        target: Target<'_>,
        provenance: Provenance,
    ) -> Result<(), ImportError> {
        if self.block.is_none() || self.terminal {
            return self.issue(
                ImportIssue::Unsupported,
                provenance,
                "jump",
                "Jump outside a block, after a terminal statement, or without a target.",
            );
        }
        let Some(target) = self.target_id(target, &provenance)? else {
            return Ok(());
        };
        self.record(&provenance, "jump", None, &target);
        self.append(&format!("-> {target}\n"));
        self.terminal = true;
        self.prompt = false;
        Ok(())
    }

    /// The target to write, or `None` once a target no one file can supply is reported.
    fn target_id(
        &mut self,
        target: Target<'_>,
        provenance: &Provenance,
    ) -> Result<Option<String>, ImportError> {
        let name = match target {
            Target::End => return Ok(Some(END_DIVERT_TARGET.to_owned())),
            Target::Block(name) => name,
        };
        match self.names.target(self.file, name) {
            Ok(target) => Ok(Some(target)),
            Err(ambiguous) => {
                self.issue(
                    ImportIssue::Invalid,
                    provenance.clone(),
                    "jump",
                    format!(
                        "Jump target {name} is defined in several files: {}.",
                        ambiguous.paths.join(", ")
                    ),
                )?;
                Ok(None)
            }
        }
    }

    fn accept_text(&mut self, text: &str, provenance: &Provenance) -> Result<bool, ImportError> {
        if text.is_empty()
            || text.contains(['\n', '\r', '\t', '\\', '{', '}', '[', ']'])
            || text.trim_start().starts_with(['>', '?', '!', ':', '#'])
            || text.trim_start().starts_with("->")
            || text.trim_start().starts_with("//")
        {
            self.issue(ImportIssue::Unsupported, provenance.clone(), "text", "Only nonempty single-line plain text is supported; migrate markup, interpolation and escapes manually.")?;
            return Ok(false);
        }
        if text.trim() != text {
            self.issue(
                ImportIssue::Loss,
                provenance.clone(),
                "whitespace",
                "Spaces at the start or end of this text were removed.",
            )?;
        }
        Ok(true)
    }

    fn record(
        &mut self,
        provenance: &Provenance,
        construct: &str,
        original: Option<&str>,
        generated: &str,
    ) {
        self.generated.source.mappings.push(SourceMapping {
            provenance: provenance.clone(),
            construct: construct.to_owned(),
            original_id: original.map(str::to_owned),
            generated_id: generated.to_owned(),
            generated_line: self.source_lines + 1,
        });
    }

    fn append(&mut self, source: &str) {
        self.source_lines += source.bytes().filter(|byte| *byte == b'\n').count();
        self.generated.source.source.push_str(source);
    }

    fn close_block(&mut self) {
        if self.block.is_some() && !self.terminal {
            self.append("-> END\n");
        }
    }

    pub(super) fn finish(mut self) -> Result<Generated, ImportError> {
        self.close_block();
        if self.blocks.is_empty() {
            self.issue(
                ImportIssue::Invalid,
                self.provenance(Location::Document, "document"),
                "document",
                "No supported dialogue blocks were found.",
            )?;
        }
        Ok(self.generated)
    }
}

pub(super) fn identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn speaker_value(value: &str) -> bool {
    // SpeakerId permits Unicode. Keep the ID verbatim in one bare header field;
    // quoting and bracket/parenthesis grouping belong to native header syntax.
    SpeakerId::new(value).is_ok()
        && !value.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || matches!(character, '"' | '\\' | '[' | ']' | '(' | ')')
        })
}
