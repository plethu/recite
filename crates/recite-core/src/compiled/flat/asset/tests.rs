use crate::compiled::{
    CompiledAssetId, CompiledAvailabilityReason, SourceFileIndex, SourceMapIndex,
    encode_compiled_dialogue_messagepack,
};

use super::super::{
    ENTRY_LEN, Envelope, PREFIX_LEN,
    availability_reason::{AvailabilityReasonError, REASON_TABLE},
    identity::expansion_limit,
    lookup::LookupError,
    metadata::{METADATA_TABLE, MetadataError},
    scene_header::SceneHeaderError,
    schema::{TABLE_COUNT, WIDTHS},
    source_files::{SOURCE_FILE_TABLE, SOURCE_MAP_TABLE},
    statements::ARM_TABLE,
    tests::{
        fixture::{all_tables, repeated_rows, string_bytes},
        packing::{set_row_word as set, set_table_word},
    },
    text_rows::CHOICE_TABLE,
    word, write,
};
use super::*;

#[test]
fn repeated_paths_and_mapped_reasons_receive_only_the_required_padding() {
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
        assert_eq!(
            FlatDialogue::read(&crafted).unwrap_err(),
            FlatAssetError::ExpansionLimit { limit }
        );

        let owned = CompiledDialogue::new(owned);
        let flat = encode_compiled_dialogue(&owned).unwrap();
        assert_eq!(flat.len(), exact.div_ceil(32));
        assert_eq!(&flat[..crafted.len()], crafted);
        assert!(flat[crafted.len()..].iter().all(|&byte| byte == 0));

        let view = FlatDialogue::read(&flat).unwrap();
        assert_view_contract(&view);
        let mut canonical = Vec::new();
        view.scene.write_canonical(&mut canonical).unwrap();
        assert_eq!(
            canonical,
            encode_compiled_dialogue_messagepack(&owned).unwrap()
        );
        assert_eq!(
            view.content_fingerprint(),
            owned.content_fingerprint().unwrap()
        );
        let materialized = view.materialize_dialogue().unwrap();
        assert_eq!(materialized, owned);
        assert_eq!(encode_compiled_dialogue(&materialized).unwrap(), flat);

        if paths && reasons {
            assert_padding_rejected_when_malformed(flat);
            let mut renamed = (*owned).clone();
            let extra = (exact.div_ceil(32) - crafted.len()) + 1;
            renamed.header.asset_id = CompiledAssetId::new(format!(
                "{}{}",
                "a".repeat(extra),
                renamed.header.asset_id.as_str()
            ))
            .unwrap();
            let flat = encode_compiled_dialogue(&CompiledDialogue::new(renamed)).unwrap();
            assert!(flat.len() > exact.div_ceil(32));
            assert!(Envelope::read(&flat, &WIDTHS).is_ok());
            FlatDialogue::read(&flat).unwrap();
        }
    }
}

fn assert_padding_rejected_when_malformed(mut bytes: Vec<u8>) {
    let (envelope, tail) = Envelope::read_prefix(&bytes, &WIDTHS).unwrap();
    let start = bytes.len() - tail.len();
    let pad = u32::try_from(start).unwrap();
    let source = envelope.table(SOURCE_FILE_TABLE).unwrap().row(1).unwrap();
    let (offset, len) = (word(source, 0).unwrap(), word(source, 4).unwrap());
    let key_len = word(envelope.table(METADATA_TABLE).unwrap().row(0).unwrap(), 4).unwrap();

    let short = &bytes[..bytes.len() - 1];
    assert_eq!(
        FlatDialogue::read(short).unwrap_err(),
        FlatAssetError::ExpansionLimit {
            limit: expansion_limit(short.len())
        }
    );

    bytes.push(0);
    assert_eq!(
        Scene::read(&bytes).unwrap_err(),
        EnvelopeError::Padding.into()
    );
    bytes.pop();
    *bytes.last_mut().unwrap() = 1;
    assert_eq!(
        Scene::read(&bytes).unwrap_err(),
        EnvelopeError::Padding.into()
    );
    *bytes.last_mut().unwrap() = 0;

    let mut forged = bytes.clone();
    let pool_offset = word(&forged, 20).unwrap();
    let forged_len = u32::try_from(forged.len()).unwrap() - pool_offset;
    forged[24..28].copy_from_slice(&forged_len.to_le_bytes());
    assert_eq!(
        Scene::read(&forged).unwrap_err(),
        SceneError::Header(SceneHeaderError::Strings)
    );
    forged[28..32].copy_from_slice(&pad.to_le_bytes());
    assert_eq!(
        Scene::read(&forged).unwrap_err(),
        SceneError::Header(SceneHeaderError::Strings)
    );

    let mut bad_ref = bytes.clone();
    set_table_word(&mut bad_ref, METADATA_TABLE, 0, pad);
    set_table_word(&mut bad_ref, METADATA_TABLE, 4, 1);
    assert_eq!(
        Scene::read(&bad_ref).unwrap_err(),
        SceneError::Metadata(MetadataError::Key)
    );
    let shift = len - key_len;
    let without_alias = move_header(&bytes, shift);

    set_table_word(&mut bytes, METADATA_TABLE, 0, offset);
    set_table_word(&mut bytes, METADATA_TABLE, 4, len);
    assert_eq!(
        Scene::read(&bytes).unwrap_err(),
        SceneError::Reasons(AvailabilityReasonError::Lookup(LookupError::String))
    );
    let mut relocated = move_header(&bytes, shift);
    assert_eq!(relocated.len(), bytes.len());
    assert_eq!(
        Scene::read(&relocated).unwrap_err(),
        SceneError::BodyPoolCoverage
    );
    // The empty requirement text is valid at the body end, but covers no bytes.
    let header_start = word(&relocated, 28).unwrap();
    set(&mut relocated, CHOICE_TABLE, 0, 28, header_start);
    assert_eq!(
        Scene::read(&relocated).unwrap_err(),
        SceneError::BodyPoolCoverage
    );
    assert_eq!(
        Scene::read(&without_alias).unwrap_err(),
        SceneError::BodyPoolCoverage
    );
}

fn move_header(bytes: &[u8], shift: u32) -> Vec<u8> {
    let start = word(bytes, 28).unwrap();
    let pool_len = word(bytes, 24).unwrap();
    let end = word(bytes, 20).unwrap() + pool_len;
    let mut relocated = bytes.to_vec();
    relocated.resize(relocated.len().max((end + shift) as usize), 0);
    relocated.copy_within(start as usize..end as usize, (start + shift) as usize);
    relocated[start as usize..(start + shift) as usize].fill(0);
    relocated[24..28].copy_from_slice(&(pool_len + shift).to_le_bytes());
    relocated[28..32].copy_from_slice(&(start + shift).to_le_bytes());
    relocated
}

#[test]
fn ordinary_asset_bytes_end_at_the_header_pool() {
    let bytes = encode_compiled_dialogue(&CompiledDialogue::new(all_tables())).unwrap();
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let tables: [&[u8]; TABLE_COUNT] =
        std::array::from_fn(|ordinal| envelope.table(ordinal).unwrap().rows);
    assert_eq!(
        bytes,
        write(
            &WIDTHS,
            &tables,
            envelope.body_strings,
            envelope.header_strings
        )
        .unwrap()
    );

    assert_eq!(
        Scene::read(&move_header(&bytes, 4)).unwrap_err(),
        SceneError::BodyPoolCoverage
    );
    let mut uncharged = bytes.clone();
    set(&mut uncharged, CHOICE_TABLE, 1, 32, 0);
    assert_eq!(
        Scene::read(&uncharged).unwrap_err(),
        SceneError::BodyPoolCoverage
    );
    let mut extra = bytes;
    extra.push(0);
    assert_eq!(
        Scene::read(&extra).unwrap_err(),
        EnvelopeError::Padding.into()
    );
    extra[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        FlatDialogue::read(&extra),
        Err(FlatAssetError::CorruptFlat(_))
    ));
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
