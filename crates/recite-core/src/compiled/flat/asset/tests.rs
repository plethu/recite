use crate::{
    ScalarValue, Value,
    compiled::{CompiledAvailabilityReason, SourceFileIndex, SourceMapIndex},
};

use super::super::{
    ENTRY_LEN, PREFIX_LEN,
    availability_reason::REASON_TABLE,
    identity::expansion_limit,
    source_files::SOURCE_MAP_TABLE,
    statements::ARM_TABLE,
    tests::{
        fixture::{all_tables, repeated_rows, string_bytes},
        packing::set_row_word as set,
    },
};
use super::*;

#[test]
fn admission_uses_flat_file_size_and_a_nontruncating_cap() {
    assert_eq!(expansion_limit(1), 1024 * 1024);
    assert_eq!(expansion_limit(65536), 2 * 1024 * 1024);
    assert_eq!(
        expansion_limit(usize::MAX),
        usize::try_from(u32::MAX).unwrap_or(usize::MAX)
    );

    const ROWS: usize = 1024;
    let mut payload = repeated_rows(ROWS);
    let path = format!("scenes/{}.recite", "鍵".repeat(8192));
    let reason = format!("long_{}", "é".repeat(8192));
    let mut extra = payload.sources[0].clone();
    extra.path.clone_from(&path);
    payload.sources.push(extra);
    payload
        .availability_reasons
        .push(CompiledAvailabilityReason {
            id: reason.as_str().try_into().unwrap(),
            template: "Missing".into(),
        });
    let base = encode_compiled_dialogue(&CompiledDialogue::new(payload.clone())).unwrap();
    let limit = expansion_limit(base.len());
    for (paths, reasons) in [(true, false), (false, true), (true, true)] {
        let mut crafted = base.clone();
        let mut owned = payload.clone();
        for ordinal in 0..ROWS {
            if paths {
                set(&mut crafted, SOURCE_MAP_TABLE, ordinal, 0, 1);
                owned.source_maps[ordinal].source_file = SourceFileIndex::new(1);
                owned.source_maps[ordinal].span.file.clone_from(&path);
            }
            if reasons {
                set(&mut crafted, REASON_TABLE + 1, ordinal, 8, 1);
                owned.condition_availability_reasons[ordinal].reason =
                    reason.as_str().try_into().unwrap();
            }
        }
        let exact = ROWS
            * (string_bytes(&owned.source_maps[0].span.file)
                + string_bytes(owned.condition_availability_reasons[0].reason.as_str()));
        assert!(exact > limit);
        eprintln!(
            "synthetic over-limit paths={paths} reasons={reasons}: flat={} expansion={exact} limit={limit}",
            base.len()
        );
        assert!(
            matches!(FlatDialogue::read(&crafted), Err(FlatAssetError::ExpansionLimit { limit: actual }) if actual == limit)
        );
        assert_eq!(
            encode_compiled_dialogue(&CompiledDialogue::new(owned)),
            Err(FlatAssetError::ExpansionLimit { limit })
        );
    }

    let rows = 64;
    let mut accepted = repeated_rows(rows);
    for span in &mut accepted.source_maps {
        span.source_file = SourceFileIndex::new(1);
        span.span.file.clone_from(&path);
    }
    for mapping in &mut accepted.condition_availability_reasons {
        mapping.reason = reason.as_str().try_into().unwrap();
    }
    // Use the same long operands under the flat-size rule, with enough unrelated table bytes
    // that the ratio admits this smaller workload.
    accepted.sources.push(payload.sources[1].clone());
    accepted
        .availability_reasons
        .push(payload.availability_reasons[1].clone());
    accepted.metadata[0].value = Value::Scalar(ScalarValue::from("x".repeat(96 * 1024)));
    let bytes = encode_compiled_dialogue(&CompiledDialogue::new(accepted)).unwrap();
    let limit = expansion_limit(bytes.len());
    let view = FlatDialogue::read(&bytes).unwrap();
    assert_view_contract(&view);
    let used = view.scene.check_expansion(limit).unwrap();
    assert_eq!(used, rows * (string_bytes(&path) + string_bytes(&reason)));
    assert!(used > 1024 * 1024);
    eprintln!(
        "synthetic admitted: flat={} expansion={used} limit={limit}",
        bytes.len()
    );
}

#[test]
fn public_reader_distinguishes_flat_corruption_and_format_errors() {
    let bytes = encode_compiled_dialogue(&CompiledDialogue::new(all_tables())).unwrap();
    let mut old_arm_width = bytes.clone();
    let field = PREFIX_LEN + ENTRY_LEN * ARM_TABLE + 12;
    old_arm_width[field..field + 4].copy_from_slice(&28u32.to_le_bytes());
    assert!(matches!(
        FlatDialogue::read(&old_arm_width),
        Err(FlatAssetError::CorruptFlat(_))
    ));
    assert!(matches!(
        FlatDialogue::read(&bytes[..9]),
        Err(FlatAssetError::CorruptFlat(_))
    ));
    assert!(matches!(
        FlatDialogue::read(b"unknown format"),
        Err(FlatAssetError::UnsupportedFormat)
    ));

    let mut invalid = all_tables();
    invalid.lines[0].source_map = SourceMapIndex::new(u32::MAX);
    assert!(matches!(
        encode_compiled_dialogue(&CompiledDialogue::new(invalid)),
        Err(FlatAssetError::InvalidDialogue(_))
    ));
}

fn assert_view_contract<'short, 'bytes: 'short>(view: &'short FlatDialogue<'bytes>) {
    fn send_sync<T: Send + Sync>(_: &T) {}
    let shortened: &'short FlatDialogue<'short> = view;
    send_sync(shortened);
    assert_eq!(shortened.header().asset_id(), "door.recitec");
    assert_eq!(shortened.header().source_map_id(), "door.recitec.map");
    assert_eq!(
        shortened.block_index("door"),
        Some(shortened.header().default_block())
    );
    assert_eq!(shortened.block_index("missing"), None);
}

#[test]
fn oversized_flat_tables_report_the_wire_limit_without_allocating() {
    use super::super::{row_bytes, scalar::SCALAR_WIDTH};

    let last = u32::MAX / SCALAR_WIDTH;
    assert!(row_bytes(last, SCALAR_WIDTH).is_ok());
    let error = row_bytes(last + 1, SCALAR_WIDTH).unwrap_err();
    assert_eq!(encoding_error(error.into()), FlatAssetError::AssetTooLarge);
    assert!(matches!(
        encoding_error(EnvelopeError::Allocation.into()),
        FlatAssetError::Encoding(_)
    ));
}
