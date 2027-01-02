use super::RowSource;
use crate::{
    MetadataEntry, Value,
    ast::EffectMode,
    compiled::{EffectIndex, MetadataIndex, MetadataRange, SourceMapIndex},
};

use super::super::{availability_reason, metadata};
use super::{
    Arguments, DialogueReadError, DialogueRef, Read, ReasonBindings, ReasonView, Rows, ScalarView,
    Scalars, at,
    sequence::{bounds, scalar},
};

#[derive(Clone, Copy, Debug)]
pub struct EffectView<'a> {
    pub id: &'a str,
    pub mode: EffectMode,
    pub function: &'a str,
    pub args: Arguments<'a>,
    pub source_map: SourceMapIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct MetadataView<'a> {
    pub key: &'a str,
    pub source_map: Option<SourceMapIndex>,
    pub value: MetadataValueView<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum MetadataValueView<'a> {
    Scalar(ScalarView<'a>),
    Array(Scalars<'a>),
}

#[derive(Clone, Copy, Debug)]
pub struct MappingView<'a> {
    pub function: &'a str,
    pub reason: &'a str,
    pub args: ReasonBindings<'a>,
}

impl<'a> From<availability_reason::MappingView<'a>> for MappingView<'a> {
    fn from(row: availability_reason::MappingView<'a>) -> Self {
        Self {
            function: row.function,
            reason: row.reason,
            args: ReasonBindings::flat(row.args),
        }
    }
}

impl<'a> DialogueRef<'a> {
    pub fn effects(self) -> Rows<'a, EffectView<'a>> {
        let len = self.0.read(
            |asset| asset.effects.len(),
            |scene| scene.effects.len() as usize,
        );
        Rows::new(self, "effect", 0..len, |asset, index| {
            asset.effect(EffectIndex::new(index))
        })
    }

    pub fn effect(self, index: EffectIndex) -> Read<EffectView<'a>> {
        self.0.rows().effect(index)
    }

    #[inline]
    pub fn metadata(self, range: MetadataRange) -> Read<Rows<'a, MetadataView<'a>>> {
        let len = self.0.read(
            |asset| asset.metadata.len(),
            |scene| scene.metadata.len() as usize,
        );
        let window = bounds("metadata", len, range, MetadataIndex::as_u32)?;
        Ok(Rows::new(self, "metadata", window, |asset, index| {
            asset.metadata_entry(MetadataIndex::new(index))
        }))
    }

    /// Copy the emitted metadata in a checked range, including its source spans.
    pub fn materialize_metadata(self, range: MetadataRange) -> Read<Vec<MetadataEntry>> {
        self.0.read(
            |asset| {
                let window = bounds(
                    "metadata",
                    asset.metadata.len(),
                    range,
                    MetadataIndex::as_u32,
                )?;
                let mut entries = Vec::with_capacity(window.len());
                for (ordinal, row) in window.clone().zip(&asset.metadata[window]) {
                    super::ordinal(ordinal, "metadata")?;
                    let key = row.key.clone();
                    let value = row.value.clone();
                    let source_span = if let Some(source) = row.source_map {
                        Some(
                            at(
                                asset.source_maps.get(source.as_u32() as usize),
                                "source map",
                                source.as_u32() as usize,
                            )?
                            .span
                            .clone(),
                        )
                    } else {
                        None
                    };
                    entries.push(MetadataEntry {
                        key,
                        value,
                        source_span,
                        key_span: None,
                        value_span: None,
                    });
                }
                Ok(entries)
            },
            |scene| {
                let window = bounds(
                    "metadata",
                    scene.metadata.len() as usize,
                    range,
                    MetadataIndex::as_u32,
                )?;
                scene
                    .metadata
                    .output(window, &scene.source_map)
                    .map_err(|_| DialogueReadError::InvalidRow("metadata"))
            },
        )
    }

    #[inline(always)]
    pub fn metadata_entry(self, index: MetadataIndex) -> Read<MetadataView<'a>> {
        self.0.rows().metadata_entry(index)
    }

    pub fn availability_reason(self, id: &str) -> Option<ReasonView<'a>> {
        self.0.read(
            |asset| {
                asset
                    .availability_reasons
                    .iter()
                    .find(|row| row.id.as_str() == id)
                    .map(|row| ReasonView {
                        id: row.id.as_str(),
                        template: &row.template,
                    })
            },
            |scene| scene.reasons.find_reason(id),
        )
    }

    pub fn condition_availability_reason(self, function: &str) -> Option<MappingView<'a>> {
        self.0.read(
            |asset| {
                asset
                    .condition_availability_reasons
                    .iter()
                    .find(|row| row.function == function)
                    .map(|row| MappingView {
                        function: &row.function,
                        reason: row.reason.as_str(),
                        args: ReasonBindings::owned(&row.args),
                    })
            },
            |scene| scene.reasons.find_mapping(function).map(Into::into),
        )
    }
}

impl<'a> RowSource<'a> {
    #[inline]
    pub(in crate::compiled) fn effect(self, index: EffectIndex) -> Read<EffectView<'a>> {
        let ordinal = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.effects.get(ordinal), "effect", ordinal).map(|row| EffectView {
                    id: row.id.as_str(),
                    mode: row.mode,
                    function: &row.function,
                    args: Arguments::owned(&row.args),
                    source_map: row.source_map,
                })
            },
            |scene| {
                scene
                    .effects
                    .get(index)
                    .map(|row| EffectView {
                        id: row.id,
                        mode: row.mode,
                        function: row.function,
                        args: Arguments::flat(row.args),
                        source_map: row.source_map,
                    })
                    .map_err(|_| DialogueReadError::Index {
                        table: "effect",
                        index: ordinal,
                    })
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn metadata_entry(
        self,
        index: MetadataIndex,
    ) -> Read<MetadataView<'a>> {
        let ordinal = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.metadata.get(ordinal), "metadata", ordinal).map(|row| MetadataView {
                    key: &row.key,
                    source_map: row.source_map,
                    value: match &row.value {
                        Value::Scalar(value) => MetadataValueView::Scalar(scalar(value)),
                        Value::Array(values) => MetadataValueView::Array(Scalars::owned(values)),
                    },
                })
            },
            |scene| {
                scene
                    .metadata
                    .get(index)
                    .map(|row| MetadataView {
                        key: row.key,
                        source_map: row.source_map,
                        value: match row.value {
                            metadata::MetadataValueView::Scalar(value) => {
                                MetadataValueView::Scalar(value)
                            }
                            metadata::MetadataValueView::Array(values) => {
                                MetadataValueView::Array(Scalars::flat(values))
                            }
                        },
                    })
                    .map_err(|_| DialogueReadError::Index {
                        table: "metadata",
                        index: ordinal,
                    })
            },
        )
    }
}
