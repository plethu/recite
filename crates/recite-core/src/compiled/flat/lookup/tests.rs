use crate::compiled::flat::tests::encode::encode_lookup as encode;
use crate::compiled::flat::tests::packing::body_pool_offset;
use std::{error::Error, ptr};

use crate::compiled::{
    BlockIndex, BlockLookupEntry, BlockLookupTable, ChoiceIndex, ChoiceLookupEntry,
    ChoiceLookupTable, CompiledAssetHeader, CompiledAssetId, CompilerVersion, ContentFingerprint,
    FingerprintAlgorithm, FingerprintDigest, LineIndex, LineLookupEntry, LineLookupTable,
    SchemaFingerprint, SourceMapId,
};
use crate::{BlockId, ChoiceId, LineId};

use super::super::scene_header::{CompiledAssetHeaderView, EncodedSceneHeader};
use super::super::write;
use super::{
    BLOCK_LOOKUP_TABLE, CHOICE_LOOKUP_TABLE, Envelope, EnvelopeError, LINE_LOOKUP_TABLE,
    LOOKUP_WIDTH, Lookup, LookupError, SCENE_HEADER_WIDTHS, append_body_string, index,
    lookup_byte_len, validate_disjoint_ids, word,
};

const WIDTHS: &[u32] = &[
    SCENE_HEADER_WIDTHS[0],
    SCENE_HEADER_WIDTHS[1],
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
];

fn scene(choice_id: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let header = CompiledAssetHeader::messagepack_v0(
        CompilerVersion::new("compiler")?,
        CompiledAssetId::new("scène")?,
        SourceMapId::new("source")?,
        SchemaFingerprint::Fingerprint(ContentFingerprint::new(
            FingerprintAlgorithm::new("custom")?,
            FingerprintDigest::new([1, 2, 3])?,
        )?),
    );
    let Ok(header) = EncodedSceneHeader::encode(&header, BlockIndex::new(0)) else {
        panic!("fixture header rejected");
    };
    let [record, digest] = header.tables();
    let blocks = BlockLookupTable::new(vec![BlockLookupEntry {
        id: BlockId::new("entrée")?,
        index: BlockIndex::new(0),
    }])?;
    let lines = LineLookupTable::new(vec![
        LineLookupEntry {
            id: LineId::new("alpha")?,
            index: LineIndex::new(2),
        },
        LineLookupEntry {
            id: LineId::new("beta")?,
            index: LineIndex::new(0),
        },
        LineLookupEntry {
            id: LineId::new("語")?,
            index: LineIndex::new(1),
        },
    ])?;
    let choices = ChoiceLookupTable::new(vec![
        ChoiceLookupEntry {
            id: ChoiceId::new("aardvark")?,
            index: ChoiceIndex::new(1),
        },
        ChoiceLookupEntry {
            id: ChoiceId::new(choice_id)?,
            index: ChoiceIndex::new(0),
        },
    ])?;

    let lengths = [blocks.len(), lines.len(), choices.len()].map(lookup_byte_len);
    let [Ok(block_len), Ok(line_len), Ok(choice_len)] = lengths else {
        panic!("fixture lookup lengths rejected: {lengths:?}");
    };
    let Ok(pool_offset) = body_pool_offset(
        WIDTHS,
        &[record.len(), digest.len(), block_len, line_len, choice_len],
    ) else {
        panic!("fixture layout rejected");
    };
    let mut pool = String::from("α\0");
    let blocks = encode(
        blocks
            .as_slice()
            .iter()
            .map(|e| (e.id.as_str(), e.index.as_u32())),
        &mut pool,
        pool_offset,
    );
    let lines = encode(
        lines
            .as_slice()
            .iter()
            .map(|e| (e.id.as_str(), e.index.as_u32())),
        &mut pool,
        pool_offset,
    );
    let choices = encode(
        choices
            .as_slice()
            .iter()
            .map(|e| (e.id.as_str(), e.index.as_u32())),
        &mut pool,
        pool_offset,
    );
    let (Ok(blocks), Ok(lines), Ok(choices)) = (blocks, lines, choices) else {
        panic!("fixture lookups rejected");
    };
    let bytes = write(
        WIDTHS,
        &[record, digest, &blocks, &lines, &choices],
        &pool,
        &header.header_strings,
    );
    let Ok(bytes) = bytes else {
        panic!("fixture envelope rejected: {bytes:?}");
    };
    Ok(bytes)
}

fn read_envelope(bytes: &[u8]) -> Envelope<'_> {
    let result = Envelope::read(bytes, WIDTHS);
    let Ok(envelope) = result else {
        panic!("fixture envelope rejected: {result:?}");
    };
    envelope
}

fn line_id(index: u32) -> Option<&'static str> {
    ["beta", "語", "alpha"]
        .get(usize::try_from(index).ok()?)
        .copied()
}

#[test]
fn reads_scene_header_and_searches_borrowed_sorted_lookup_tables() -> Result<(), Box<dyn Error>> {
    let bytes = scene("gamma")?;
    assert_borrowed_lookups(&bytes);
    Ok(())
}

fn assert_borrowed_lookups(bytes: &[u8]) {
    let envelope = read_envelope(bytes);
    assert_eq!(
        CompiledAssetHeaderView::read(&envelope).map(|header| header.asset_id),
        Ok("scène")
    );
    let Ok(blocks) = read_lookup(&envelope, BLOCK_LOOKUP_TABLE, 1, |_| Some("entrée")) else {
        panic!("valid block lookup rejected");
    };
    let Ok(lines) = read_lookup(&envelope, LINE_LOOKUP_TABLE, 3, line_id) else {
        panic!("valid line lookup rejected");
    };
    let Ok(choices) = read_lookup(&envelope, CHOICE_LOOKUP_TABLE, 2, |index| {
        ["gamma", "aardvark"]
            .get(usize::try_from(index).ok()?)
            .copied()
    }) else {
        panic!("valid choice lookup rejected");
    };
    assert_eq!(validate_disjoint_ids(&lines, &choices), Ok(()));
    assert_eq!(blocks.find("entrée"), Some(0));
    assert_eq!(lines.find("alpha"), Some(2));
    assert_eq!(lines.find("beta"), Some(0));
    assert_eq!(lines.find("語"), Some(1));
    assert_eq!(choices.find("aardvark"), Some(1));
    assert_eq!(choices.find("gamma"), Some(0));
    for missing in ["", "aardvark", "gamma", "𐀀"] {
        assert_eq!(lines.find(missing), None);
    }
    let Ok((id, target)) = lines.entry(2) else {
        panic!("valid line row rejected");
    };
    let Some(table) = envelope.table(LINE_LOOKUP_TABLE) else {
        panic!("valid line table missing");
    };
    let offset = table
        .row(2)
        .and_then(|row| word(row, 0))
        .and_then(|n| index(n).ok());
    let expected = offset
        .and_then(|offset| bytes.get(offset..offset + "語".len()))
        .and_then(|bytes| str::from_utf8(bytes).ok());
    assert!(expected.is_some_and(|expected| ptr::eq(id, expected)));
    assert_eq!((id, target), ("語", 1));
    assert_eq!(table.row(3), None);
    assert_eq!(table.row(u32::MAX), None);
    assert_eq!(lines.entry(3), Err(LookupError::Table));
}

#[test]
fn checks_body_string_bounds_and_utf8_boundaries() -> Result<(), Box<dyn Error>> {
    let bytes = scene("gamma")?;
    let envelope = read_envelope(&bytes);
    let start = envelope.pool_offset;
    let end = start + u32::try_from(envelope.body_strings.len())?;
    assert_eq!(envelope.body_pool().get(start, 3), Some("α\0"));
    assert_eq!(envelope.body_pool().get(start + 2, 1), Some("\0"));
    assert_eq!(envelope.body_pool().get(start, 0), Some(""));
    assert_eq!(envelope.body_pool().get(end, 0), Some(""));
    for (offset, len) in [
        (start - 1, 1),
        (start, 1),
        (start + 1, 0),
        (start + 1, 1),
        (end - 1, 2),
        (end, 1),
        (end + 1, 0),
        (u32::MAX, 1),
        (start, u32::MAX),
    ] {
        assert_eq!(
            envelope.body_pool().get(offset, len),
            None,
            "{offset}, {len}"
        );
    }

    let mut pool = String::from("α");
    assert_eq!(
        append_body_string(&mut pool, 256, ""),
        Ok([2, 1, 0, 0, 0, 0, 0, 0])
    );
    assert_eq!(
        append_body_string(&mut pool, 256, "語\0"),
        Ok([2, 1, 0, 0, 4, 0, 0, 0])
    );
    assert_eq!(
        append_body_string(&mut pool, u32::MAX, ""),
        Err(EnvelopeError::Size)
    );
    assert_eq!(pool, "α語\0");

    let mut pool = String::new();
    assert_eq!(
        encode([("a", 0), ("bc", 1)].into_iter(), &mut pool, u32::MAX - 1),
        Err(EnvelopeError::Size)
    );
    assert_eq!(pool, "");
    Ok(())
}

#[test]
fn rejects_lookup_rows_with_invalid_refs_order_or_targets() -> Result<(), Box<dyn Error>> {
    let bytes = scene("gamma")?;
    let envelope = read_envelope(&bytes);
    let (Some(table), Some(digest)) = (envelope.table(LINE_LOOKUP_TABLE), envelope.table(1)) else {
        panic!("fixture tables missing");
    };
    assert_eq!(
        read_lookup(&envelope, LINE_LOOKUP_TABLE, 2, line_id).err(),
        Some(LookupError::RowCount)
    );
    assert_eq!(
        read_lookup(&envelope, 1, digest.row_count, line_id).err(),
        Some(LookupError::Table)
    );
    assert_eq!(
        read_lookup(&envelope, LINE_LOOKUP_TABLE, 3, |_| None).err(),
        Some(LookupError::TargetId)
    );

    let first = table.rows.as_ptr().addr() - bytes.as_ptr().addr();
    let width = usize::try_from(LOOKUP_WIDTH)?;
    let second = first + width;
    let header_start =
        u32::try_from(envelope.header_strings.as_ptr().addr() - bytes.as_ptr().addr())?;
    for (row, field, value, expected) in [
        (first, 0, header_start, LookupError::String),
        (first, 0, envelope.pool_offset - 1, LookupError::String),
        (first, 0, envelope.pool_offset + 1, LookupError::String),
        (first, 4, u32::MAX, LookupError::String),
        (first, 8, 3, LookupError::TargetIndex),
        (first, 8, 0, LookupError::TargetId),
    ] {
        let mut broken = bytes.clone();
        broken[row + field..][..4].copy_from_slice(&value.to_le_bytes());
        let broken_envelope = read_envelope(&broken);
        assert_eq!(
            read_lookup(&broken_envelope, LINE_LOOKUP_TABLE, 3, line_id).err(),
            Some(expected)
        );
    }

    let mut duplicate = bytes.clone();
    duplicate.copy_within(first..second, second);
    let mut unsorted = bytes.clone();
    unsorted[first..second].copy_from_slice(&bytes[second..second + width]);
    unsorted[second..second + width].copy_from_slice(&bytes[first..second]);
    for broken in [duplicate, unsorted] {
        let broken_envelope = read_envelope(&broken);
        assert_eq!(
            read_lookup(&broken_envelope, LINE_LOOKUP_TABLE, 3, line_id).err(),
            Some(LookupError::Order)
        );
    }
    Ok(())
}

#[test]
fn rejects_line_and_choice_id_clash_after_validating_both_tables() -> Result<(), Box<dyn Error>> {
    let bytes = scene("語")?;
    let envelope = read_envelope(&bytes);
    let Ok(lines) = read_lookup(&envelope, LINE_LOOKUP_TABLE, 3, line_id) else {
        panic!("valid line lookup rejected");
    };
    let Ok(choices) = read_lookup(&envelope, CHOICE_LOOKUP_TABLE, 2, |index| {
        ["語", "aardvark"]
            .get(usize::try_from(index).ok()?)
            .copied()
    }) else {
        panic!("valid choice lookup rejected");
    };
    assert_eq!(
        validate_disjoint_ids(&lines, &choices),
        Err(LookupError::LineChoiceClash)
    );
    Ok(())
}

#[test]
fn lookup_cannot_expand_a_shared_prefix_into_unbounded_comparisons() {
    let widths = &[LOOKUP_WIDTH];
    let Ok(start) = body_pool_offset(widths, &[24]) else {
        panic!("fixture layout rejected");
    };
    let rows = [start, 2, 0, start, 3, 1].map(u32::to_le_bytes);
    let Ok(bytes) = write(widths, &[rows.as_flattened()], "abc", "") else {
        panic!("fixture envelope rejected");
    };
    let Ok(envelope) = Envelope::read(&bytes, widths) else {
        panic!("fixture envelope rejected");
    };
    let ids = ["ab", "abc"];
    assert_eq!(
        read_lookup(&envelope, 0, 2, |i| ids.get(index(i).ok()?).copied()).err(),
        Some(LookupError::String)
    );
}

fn read_lookup<'a, 'row>(
    envelope: &Envelope<'a>,
    ordinal: usize,
    count: u32,
    target_id: impl Fn(u32) -> Option<&'row str>,
) -> Result<Lookup<'a>, LookupError> {
    Lookup::read(
        envelope,
        ordinal,
        count,
        &mut envelope.string_budget(),
        target_id,
    )
}
