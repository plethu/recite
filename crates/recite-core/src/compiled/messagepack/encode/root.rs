use super::TableRows;
use super::rows::{owned_choice, owned_line};
use super::tables::*;
use super::tags::{
    MsgAssetEncoding, MsgFingerprint, MsgInspectionEncoding, MsgMatchPattern, MsgSchemaFingerprint,
    MsgStatementKind,
};
use crate::compiled::SpeakerIndex;
use crate::compiled::{CompiledAssetHeader, CompiledDialogue};
use serde::Serialize;

pub(in crate::compiled) struct MsgDialogue<'a, T>(pub(in crate::compiled) &'a T);

/// What an encoded dialogue starts with: its tuple's length, then its header. The tables follow.
pub(super) struct MsgPrefix<'a>(pub(super) &'a CompiledAssetHeader);

impl Serialize for MsgPrefix<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeTuple;
        let mut tuple =
            serializer.serialize_tuple(crate::compiled::V0_COMPILED_DIALOGUE_FIELDS as usize)?;
        tuple.serialize_element(&MsgHeader::from(self.0))?;
        tuple.end()
    }
}

impl<'a, T> From<&'a T> for MsgDialogue<'a, T> {
    fn from(dialogue: &'a T) -> Self {
        Self(dialogue)
    }
}

macro_rules! dialogue_fields {
    ($($name:ident),+ $(,)?) => {
        pub(in crate::compiled) trait DialogueRows {
            $(fn $name(&self) -> impl Serialize + '_;)+
        }

        impl<T: DialogueRows> Serialize for MsgDialogue<'_, T> {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeTuple;
                let mut tuple = serializer.serialize_tuple(crate::compiled::V0_COMPILED_DIALOGUE_FIELDS as usize)?;
                $(tuple.serialize_element(&self.0.$name())?;)+
                tuple.end()
            }
        }
    };
}

dialogue_fields!(
    header,
    default_block,
    sources,
    blocks,
    statements,
    match_arms,
    lines,
    choices,
    availability_reasons,
    condition_availability_reasons,
    speakers,
    metadata,
    effects,
    source_maps,
    block_lookup,
    line_lookup,
    choice_lookup,
);

impl DialogueRows for CompiledDialogue {
    fn header(&self) -> impl Serialize + '_ {
        MsgHeader::from(&self.header)
    }
    fn default_block(&self) -> impl Serialize + '_ {
        self.default_block.as_u32()
    }
    fn sources(&self) -> impl Serialize + '_ {
        TableRows(self.sources.iter().map(MsgSourceFile::from))
    }
    fn blocks(&self) -> impl Serialize + '_ {
        TableRows(self.blocks.iter().map(MsgBlock::from))
    }
    fn statements(&self) -> impl Serialize + '_ {
        TableRows(self.statements.iter().map(owned_statement))
    }
    fn match_arms(&self) -> impl Serialize + '_ {
        TableRows(self.match_arms.iter().map(MsgMatchArm::from))
    }
    fn lines(&self) -> impl Serialize + '_ {
        TableRows(self.lines.iter().map(owned_line))
    }
    fn choices(&self) -> impl Serialize + '_ {
        TableRows(self.choices.iter().map(owned_choice))
    }
    fn availability_reasons(&self) -> impl Serialize + '_ {
        TableRows(
            self.availability_reasons
                .iter()
                .map(MsgAvailabilityReason::from),
        )
    }
    fn condition_availability_reasons(&self) -> impl Serialize + '_ {
        TableRows(
            self.condition_availability_reasons
                .iter()
                .map(owned_mapping),
        )
    }
    fn speakers(&self) -> impl Serialize + '_ {
        TableRows(self.speakers.iter().map(MsgSpeaker::from))
    }
    fn metadata(&self) -> impl Serialize + '_ {
        TableRows(self.metadata.iter().map(owned_metadata))
    }
    fn effects(&self) -> impl Serialize + '_ {
        TableRows(self.effects.iter().map(owned_effect))
    }
    fn source_maps(&self) -> impl Serialize + '_ {
        TableRows(self.source_maps.iter().map(MsgSourceMapEntry::from))
    }
    fn block_lookup(&self) -> impl Serialize + '_ {
        TableRows(
            self.block_lookup
                .as_slice()
                .iter()
                .map(|entry| MsgLookupEntry(entry.id.as_str(), entry.index.as_u32())),
        )
    }
    fn line_lookup(&self) -> impl Serialize + '_ {
        TableRows(
            self.line_lookup
                .as_slice()
                .iter()
                .map(|entry| MsgLookupEntry(entry.id.as_str(), entry.index.as_u32())),
        )
    }
    fn choice_lookup(&self) -> impl Serialize + '_ {
        TableRows(
            self.choice_lookup
                .as_slice()
                .iter()
                .map(|entry| MsgLookupEntry(entry.id.as_str(), entry.index.as_u32())),
        )
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgHeader<'a>(
    pub(in crate::compiled) u16,
    pub(in crate::compiled) u16,
    pub(in crate::compiled) MsgAssetEncoding,
    pub(in crate::compiled) MsgInspectionEncoding,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgSchemaFingerprint<'a>,
);

impl<'a> From<&'a CompiledAssetHeader> for MsgHeader<'a> {
    fn from(header: &'a CompiledAssetHeader) -> Self {
        Self(
            header.format_version,
            header.compiler_compatibility_version,
            MsgAssetEncoding(header.primary_encoding),
            MsgInspectionEncoding(header.inspection_encoding),
            header.compiler_version.as_str(),
            header.asset_id.as_str(),
            header.source_map_id.as_str(),
            MsgSchemaFingerprint::from(&header.schema_fingerprint),
        )
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgSourceFile<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgFingerprint<'a>,
);

impl<'a> From<&'a crate::compiled::CompiledSourceFile> for MsgSourceFile<'a> {
    fn from(source: &'a crate::compiled::CompiledSourceFile) -> Self {
        Self(
            source.path.as_str(),
            MsgFingerprint::from(&source.fingerprint),
        )
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgBlock<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) u32,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) Option<u32>,
    pub(in crate::compiled) u32,
);

impl<'a> From<&'a crate::compiled::CompiledBlock> for MsgBlock<'a> {
    fn from(block: &'a crate::compiled::CompiledBlock) -> Self {
        Self(
            block.id.as_str(),
            block.source_file.as_u32(),
            statement_range(block.statements),
            metadata_range(block.metadata),
            block.default_speaker.map(SpeakerIndex::as_u32),
            block.source_map.as_u32(),
        )
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgStatement<K>(
    pub(in crate::compiled) K,
    pub(in crate::compiled) u32,
);

fn owned_statement(statement: &crate::compiled::CompiledStatement) -> impl Serialize + '_ {
    MsgStatement(
        MsgStatementKind::from(&statement.kind),
        statement.source_map.as_u32(),
    )
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgMatchArm<'a>(
    pub(in crate::compiled) MsgMatchPattern<'a>,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) u32,
);

impl<'a> From<&'a crate::compiled::CompiledMatchArm> for MsgMatchArm<'a> {
    fn from(arm: &'a crate::compiled::CompiledMatchArm) -> Self {
        Self(
            MsgMatchPattern::from(&arm.pattern),
            statement_range(arm.statements),
            arm.source_map.as_u32(),
        )
    }
}
