//! Canonical v0 MessagePack encoder.

use crate::{compiled::CompiledDialogue, compiled::TableRange};
use serde::Serialize;

pub(in crate::compiled) mod root;
pub(in crate::compiled) mod rows;
pub(in crate::compiled) mod tables;
pub(in crate::compiled) mod tags;

pub(super) fn serialize_messagepack(
    dialogue: &CompiledDialogue,
) -> Result<Vec<u8>, super::CompiledAssetEncodeError> {
    rmp_serde::to_vec(&root::MsgDialogue::from(
        crate::compiled::views::RowSource::owned(dialogue),
    ))
    .map_err(|error| super::CompiledAssetEncodeError::MessagePack(error.to_string()))
}

pub(super) fn write_messagepack(
    dialogue: &CompiledDialogue,
    writer: &mut impl std::io::Write,
) -> Result<(), super::CompiledAssetEncodeError> {
    rmp_serde::encode::write(
        writer,
        &root::MsgDialogue::from(crate::compiled::views::RowSource::owned(dialogue)),
    )
    .map_err(|error| super::CompiledAssetEncodeError::MessagePack(error.to_string()))
}

fn range_to_u32<I: Copy>(range: TableRange<I>, index: impl Fn(I) -> u32) -> (u32, u32) {
    (index(range.start), range.len)
}
// Project each borrowed row as it is written instead of retaining whole wire tables.
pub(in crate::compiled) struct TableRows<I>(pub(in crate::compiled) I);

impl<I> Serialize for TableRows<I>
where
    I: ExactSizeIterator + Clone,
    I::Item: Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_seq(self.0.clone())
    }
}

struct Project<T, E>(Result<T, E>);

impl<T: Serialize, E: std::fmt::Debug> Serialize for Project<T, E> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0
            .as_ref()
            .map_err(|error| serde::ser::Error::custom(format_args!("{error:?}")))?
            .serialize(serializer)
    }
}
