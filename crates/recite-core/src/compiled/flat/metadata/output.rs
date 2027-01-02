use std::ops::Range;

use crate::{MetadataEntry, SourceSpan, Value};

use super::super::source_map::SourceMap;
use super::{METADATA_WIDTH, MetadataError, MetadataRows, ValueKind, scalar};

impl MetadataRows<'_> {
    pub(in crate::compiled::flat) fn output(
        &self,
        range: Range<usize>,
        sources: &SourceMap<'_>,
    ) -> Result<Vec<MetadataEntry>, MetadataError> {
        let rows = self
            .entries
            .rows
            .as_chunks::<{ METADATA_WIDTH as usize }>()
            .0
            .get(range)
            .ok_or(MetadataError::Table)?;
        let mut entries = Vec::with_capacity(rows.len());
        for bytes in rows {
            let row = self.decode::<false>(bytes)?;
            let start = row.scalars.start as usize;
            let key = row.key.to_owned();
            let value = match row.kind {
                ValueKind::Scalar => {
                    Value::Scalar(scalar::validated(self.pool, &self.scalars[start]).into())
                }
                ValueKind::Array => Value::Array(
                    self.scalars[start..row.scalars.end as usize]
                        .iter()
                        .map(|bytes| scalar::validated(self.pool, bytes).into())
                        .collect(),
                ),
            };
            let source_span = if let Some(source) = row.source_map {
                let span = sources.get(source).map_err(|_| MetadataError::SourceMap)?;
                Some(SourceSpan::new(span.file, span.start, span.end))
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
    }
}
