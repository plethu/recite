use std::ops::Range;

use crate::{MetadataEntry, SourceSpan, Value, compiled::MetadataIndex};

use super::super::source_map::SourceMap;
use super::{MetadataError, MetadataRows, ValueKind, index, scalar, wire_size};

impl MetadataRows<'_> {
    pub(in crate::compiled::flat) fn output(
        &self,
        range: Range<usize>,
        sources: &SourceMap<'_>,
    ) -> Result<Vec<MetadataEntry>, MetadataError> {
        let mut entries = Vec::with_capacity(range.len());
        for ordinal in range {
            let row = self.row::<false>(MetadataIndex::new(wire_size(ordinal)?))?;
            let rows = &self.scalars[index(row.scalars.start)?..index(row.scalars.end)?];
            let key = row.key.to_owned();
            let value = match row.kind {
                ValueKind::Scalar => {
                    let [bytes] = rows else {
                        return Err(MetadataError::ScalarRange);
                    };
                    Value::Scalar(
                        scalar::read(self.pool, bytes)
                            .map_err(MetadataError::Scalar)?
                            .into(),
                    )
                }
                ValueKind::Array => {
                    let mut values = Vec::with_capacity(rows.len());
                    for bytes in rows {
                        values.push(
                            scalar::read(self.pool, bytes)
                                .map_err(MetadataError::Scalar)?
                                .into(),
                        );
                    }
                    Value::Array(values)
                }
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
