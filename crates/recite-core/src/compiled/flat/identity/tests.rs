use std::{
    alloc::System,
    io::{self, Write},
    process::Command,
};

use serde_value::Value as WireValue;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

use crate::{
    ScalarValue, Value,
    compiled::{
        CompiledArgument, CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
        CompiledAvailabilityReasonArgValue, CompiledConditionExpression, CompiledDialogue,
        CompiledStatementKind, LineIndex, SourceFileIndex, SourceMapIndex, StatementIndex,
        canonical_compiled_dialogue_fingerprint, decode_compiled_dialogue_messagepack,
        encode_compiled_dialogue_messagepack,
    },
};

use super::super::tests::packing::set_row_word as set;
use super::super::{FlatAssetError, FlatDialogue, encode_compiled_dialogue};
use super::super::{
    availability_reason::REASON_TABLE,
    scene::{SceneError, encode},
    source_files::SOURCE_MAP_TABLE,
    tests::fixture::{all_tables, call, repeated_rows, string_bytes},
};
use super::{Scene, charge, expansion_limit};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn assert_identity(owned: &CompiledDialogue) {
    let flat = encode_compiled_dialogue(owned).unwrap();
    let expected_fingerprint = canonical_compiled_dialogue_fingerprint(owned).unwrap();
    let canonical = encode_compiled_dialogue_messagepack(owned).unwrap();
    let view = FlatDialogue::read(&flat).unwrap();
    let materialized = view.materialize_dialogue().unwrap();
    assert_eq!(&materialized, owned);
    assert_eq!(encode_compiled_dialogue(&materialized).unwrap(), flat);
    let fingerprint = view.content_fingerprint();
    let scene = Scene::read(&flat).unwrap();
    let mut bytes = Vec::new();
    scene.write_canonical(&mut bytes).unwrap();
    assert_eq!(bytes, canonical);
    assert_eq!(fingerprint, &expected_fingerprint);
    assert_eq!(
        fingerprint.digest().as_bytes(),
        blake3::hash(&canonical).as_bytes()
    );
}

#[test]
fn streams_v0_bytes_for_all_tables_and_nested_values() {
    use CompiledConditionExpression::{And, Call, Not, Or};

    let mut payload = all_tables();
    let original = payload.choices[0].availability_requirement.take().unwrap();
    payload.choices[0].availability_requirement = Some(And(vec![
        original,
        Not(Box::new(Or(vec![
            Call(call("locked")),
            Call(call("occupied")),
        ]))),
        Call(call("ready")),
    ]));
    let CompiledStatementKind::If { condition, .. } = &mut payload.statements[0].kind else {
        panic!("expected if");
    };
    *condition = Or(vec![
        Not(Box::new(Call(call("is_closed")))),
        Call(call("is_open")),
    ]);
    let scalars = [
        ScalarValue::from("鍵\0é"),
        ScalarValue::Integer(i64::MIN),
        ScalarValue::Integer(i64::MAX),
        ScalarValue::Float(-0.0),
        ScalarValue::Float(f64::MIN_POSITIVE),
        ScalarValue::Boolean(false),
        ScalarValue::Boolean(true),
    ];
    payload.effects[0]
        .args
        .extend(scalars.iter().cloned().map(CompiledArgument::Value));
    payload.metadata[0].value = Value::Array(scalars.to_vec());
    payload.condition_availability_reasons[0]
        .args
        .extend(scalars.into_iter().enumerate().map(|(ordinal, value)| {
            CompiledAvailabilityReasonArgBinding {
                name: format!("literal_{ordinal}"),
                value: CompiledAvailabilityReasonArgValue::Literal(value),
            }
        }));
    assert_identity(&CompiledDialogue::new(payload));
}

#[test]
fn historical_seven_field_line_normalizes_to_canonical_nine_fields() {
    let mut payload = all_tables();
    payload.lines[0].plural_source_text = None;
    payload.lines[0].authored_plural_source_text = None;
    payload.lines[0].interpolation_bindings.clear();
    let canonical = encode_compiled_dialogue_messagepack(&CompiledDialogue::new(payload)).unwrap();
    let mut fields: Vec<WireValue> = rmp_serde::from_slice(&canonical).unwrap();
    let WireValue::Seq(lines) = &mut fields[6] else {
        panic!("line table");
    };
    let WireValue::Seq(line) = &mut lines[0] else {
        panic!("line row");
    };
    assert_eq!(line.len(), 9);
    line.truncate(7);
    let historical = rmp_serde::to_vec(&fields).unwrap();
    assert_ne!(historical, canonical);
    let owned = decode_compiled_dialogue_messagepack(&historical).unwrap();
    assert_eq!(
        encode_compiled_dialogue_messagepack(&owned).unwrap(),
        canonical
    );
    assert_identity(&owned);
}

#[test]
fn empty_tables_and_unguarded_legacy_rows_keep_their_identity() {
    let mut payload = all_tables();
    payload.header.schema_fingerprint = crate::compiled::SchemaFingerprint::NoSchema;
    payload.blocks[0].statements.len = 0;
    payload.blocks[0].default_speaker = None;
    payload.statements.clear();
    payload.match_arms.clear();
    payload.lines.clear();
    payload.choices.clear();
    payload.line_lookup = Default::default();
    payload.choice_lookup = Default::default();
    payload.effects.clear();
    payload.speakers.clear();
    payload.metadata.clear();
    payload.blocks[0].metadata =
        crate::compiled::MetadataRange::new(crate::compiled::MetadataIndex::new(0), 0);
    payload.availability_reasons.clear();
    payload.condition_availability_reasons.clear();
    assert_identity(&CompiledDialogue::new(payload));

    let mut payload = all_tables();
    for line in &mut payload.lines {
        line.interpolation_mode = crate::compiled::CompiledInterpolationMode::Legacy;
        line.authored_source_text.clone_from(&line.source_text);
        line.plural_source_text = None;
        line.authored_plural_source_text = None;
        line.interpolation_bindings.clear();
    }
    for choice in &mut payload.choices {
        choice.interpolation_mode = crate::compiled::CompiledInterpolationMode::Legacy;
        choice.authored_source_text.clone_from(&choice.source_text);
        choice.interpolation_bindings.clear();
    }
    assert_identity(&CompiledDialogue::new(payload));
}

#[test]
fn required_file_length_respects_floor_rounding_and_wire_ceiling() {
    use super::{EXPANSION_FLOOR, EXPANSION_RATIO, EnvelopeError, required_file_len};

    let floor = usize::try_from(EXPANSION_FLOOR).unwrap();
    let ratio = usize::try_from(EXPANSION_RATIO).unwrap();
    assert_eq!(required_file_len(100, floor), Ok(100));
    assert_eq!(required_file_len(100, floor + 1), Ok(floor / ratio + 1));
    let ordinary = floor / ratio + 37;
    assert_eq!(required_file_len(ordinary, ordinary * ratio), Ok(ordinary));
    assert_eq!(
        required_file_len(ordinary, ordinary * ratio + 1),
        Ok(ordinary + 1)
    );

    let cap = usize::try_from(u32::MAX).unwrap();
    assert_eq!(expansion_limit(usize::MAX), cap);
    assert_eq!(required_file_len(cap, cap), Ok(cap));
    assert_eq!(required_file_len(100, cap), Ok(cap.div_ceil(ratio)));
    if let Some(over) = cap.checked_add(1) {
        assert_eq!(required_file_len(100, over), Err(EnvelopeError::Size));
        assert_eq!(required_file_len(over, 100), Err(EnvelopeError::Size));
    }
}

#[test]
fn expansion_charges_the_exact_messagepack_string_width() {
    for len in [0, 31, 32, 255, 256, 65535, 65536] {
        let value = "x".repeat(len);
        let encoded = rmp_serde::to_vec(&value).unwrap();
        let mut exact = encoded.len();
        charge(&value, &mut exact).unwrap();
        assert_eq!(exact, 0);
        let mut short = encoded.len() - 1;
        assert_eq!(charge(&value, &mut short), None);
        assert_eq!(short, encoded.len() - 1);
    }
}

#[test]
fn crafted_filename_and_reason_expansion_fail_before_the_first_write() {
    const ROWS: usize = 64;
    let mut payload = repeated_rows(ROWS);
    let path = format!("scenes/{}.recite", "鍵".repeat(1024));
    let reason = format!("missing_{}", "é".repeat(1024));
    let mut extra = payload.sources[0].clone();
    extra.path.clone_from(&path);
    payload.sources.push(extra);
    payload
        .availability_reasons
        .push(CompiledAvailabilityReason {
            id: reason.as_str().try_into().unwrap(),
            template: "Missing".into(),
        });
    let bytes = encode(&CompiledDialogue::new(payload.clone())).unwrap();
    for (expand_paths, expand_reasons) in [(true, false), (false, true), (true, true)] {
        let mut crafted = bytes.clone();
        let mut owned = payload.clone();
        for ordinal in 0..ROWS {
            if expand_paths {
                set(&mut crafted, SOURCE_MAP_TABLE, ordinal, 0, 1);
                owned.source_maps[ordinal].source_file = SourceFileIndex::new(1);
                owned.source_maps[ordinal].span.file.clone_from(&path);
            }
            if expand_reasons {
                set(&mut crafted, REASON_TABLE + 1, ordinal, 8, 1);
                owned.condition_availability_reasons[ordinal].reason =
                    reason.as_str().try_into().unwrap();
            }
        }
        let owned = CompiledDialogue::new(owned);
        let exact = ROWS
            * (string_bytes(&owned.source_maps[0].span.file)
                + string_bytes(owned.condition_availability_reasons[0].reason.as_str()));
        let scene = Scene::read(&crafted).unwrap();
        let mut sink = CountWrites::default();
        assert_eq!(
            write_at_limit(&scene, exact - 1, &mut sink),
            Err(SceneError::ExpansionLimit { limit: exact - 1 })
        );
        assert_eq!(sink.total, 0);
        assert_eq!(sink.writes, 0);
        assert_eq!(scene.check_expansion(exact).unwrap(), exact);
        let view = FlatDialogue::read(&crafted).unwrap();
        let fingerprint = view.content_fingerprint();
        let mut canonical = Vec::new();
        write_at_limit(&scene, exact, &mut canonical).unwrap();
        assert_eq!(
            canonical,
            encode_compiled_dialogue_messagepack(&owned).unwrap()
        );
        assert_eq!(
            fingerprint.digest().as_bytes(),
            blake3::hash(&canonical).as_bytes()
        );
    }
}

fn write_at_limit(
    scene: &Scene<'_>,
    limit: usize,
    writer: &mut impl Write,
) -> Result<(), SceneError> {
    scene.check_expansion(limit)?;
    scene.write_canonical(writer).unwrap();
    Ok(())
}

#[test]
fn unsupported_features_fail_before_identity() {
    let mut bytes = encode(&CompiledDialogue::new(all_tables())).unwrap();
    bytes[12] = 1;
    assert!(matches!(
        FlatDialogue::read(&bytes),
        Err(FlatAssetError::UnsupportedFormat)
    ));
}

#[derive(Default)]
struct CountWrites {
    total: usize,
    writes: usize,
    largest: usize,
}

impl Write for CountWrites {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.total += bytes.len();
        self.writes += 1;
        self.largest = self.largest.max(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn load_stream_hash_and_first_access_have_fixed_allocation_cost() {
    const CHILD: &str = "RECITE_FLAT_IDENTITY_ALLOC_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let (_, module) = module_path!().split_once("::").unwrap();
        let name =
            format!("{module}::load_stream_hash_and_first_access_have_fixed_allocation_cost");
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    let mut observed_hash_cost = None;
    for count in [4, 4096] {
        let owned = CompiledDialogue::new(repeated_rows(count));
        let flat = encode(&owned).unwrap();
        let canonical_len = encode_compiled_dialogue_messagepack(&owned).unwrap().len();

        let reading = Region::new(ALLOCATOR);
        let scene = Scene::read(&flat).unwrap();
        let span = scene.source_map.get(SourceMapIndex::new(0)).unwrap();
        let line = scene.text.line(LineIndex::new(0)).unwrap();
        assert_eq!(span.file, "scenes/door.recite");
        assert_eq!(line.id, "鍵");
        let statement = scene.statements.statement(StatementIndex::new(0)).unwrap();
        let super::super::statements::StatementKind::If { root, .. } = statement.kind else {
            panic!("expected first branch");
        };
        assert!(matches!(
            scene.conditions.root(root),
            Ok(super::super::condition::RootView::Expression(_))
        ));
        assert_eq!(reading.change().allocations, 0);
        assert_eq!(reading.change().reallocations, 0);

        let streaming = Region::new(ALLOCATOR);
        let mut sink = CountWrites::default();
        scene.write_canonical(&mut sink).unwrap();
        assert_eq!(streaming.change().allocations, 0);
        assert_eq!(streaming.change().reallocations, 0);
        assert_eq!(sink.total, canonical_len);
        assert!(sink.largest <= 64);

        let hashing = Region::new(ALLOCATOR);
        let asset = FlatDialogue::read(&flat).unwrap();
        let cost = hashing.change();
        let first_access = Region::new(ALLOCATOR);
        let source = asset.line_source_text(LineIndex::new(0)).unwrap();
        assert!(std::ptr::eq(source, line.interpolation.singular.decoded));
        assert_eq!(
            asset.block_index("door"),
            Some(asset.header().default_block())
        );
        for _ in 0..64 {
            use crate::compiled::{
                DialogueRef,
                views::{ConditionView, StatementKindView},
            };

            let view = std::hint::black_box(DialogueRef::from(&asset));
            let block = view.block_index("door").unwrap().unwrap();
            assert_eq!(block, view.default_block());
            let row = view.line_index("鍵").unwrap().unwrap();
            let line = view.line(row).unwrap();
            assert!(std::ptr::eq(line.interpolation.singular.decoded, source));
            assert_eq!(
                line.interpolation
                    .bindings
                    .iter()
                    .next()
                    .unwrap()
                    .unwrap()
                    .name,
                "count"
            );
            let statements = view
                .statements_in(view.block(block).unwrap().statements)
                .unwrap();
            let StatementKindView::If { condition, .. } = statements.get(0).unwrap().kind else {
                panic!("expected first branch");
            };
            let ConditionView::Call(call) = condition.view().unwrap() else {
                panic!("expected a call");
            };
            assert_eq!(call.function, "is_open");
            assert!(view.condition_availability_reason("has_key").is_some());
            assert!(std::ptr::eq(
                view.content_fingerprint().unwrap(),
                asset.content_fingerprint()
            ));
        }
        assert_eq!(first_access.change().allocations, 0);
        assert_eq!(first_access.change().reallocations, 0);
        assert_eq!(
            asset.content_fingerprint(),
            owned.content_fingerprint().unwrap()
        );
        assert_eq!(cost.reallocations, 0);
        assert!(cost.allocations <= 3);
        assert!(cost.bytes_allocated <= 8 * 1024 + 64);
        let cost = (cost.allocations, cost.bytes_allocated);
        if let Some(previous) = observed_hash_cost {
            assert_eq!(previous, cost);
        }
        observed_hash_cost = Some(cost);
    }
}

#[test]
fn released_asset_keeps_canonical_bytes_and_identity_after_conversion() {
    let released = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/support/literal_brackets_0_3_1.recitec"
    ));
    let legacy = decode_compiled_dialogue_messagepack(released).unwrap();
    let flat = encode(&legacy).unwrap();
    let scene = Scene::read(&flat).unwrap();
    let identity = FlatDialogue::read(&flat).unwrap();
    let limit = expansion_limit(flat.len());
    let expanded = scene.check_expansion(limit).unwrap();
    eprintln!(
        "released: flat={} expansion={expanded} limit={limit}",
        flat.len()
    );
    let mut canonical = Vec::new();
    scene.write_canonical(&mut canonical).unwrap();
    assert_eq!(canonical.as_slice(), released);
    assert_eq!(
        identity.content_fingerprint().digest().as_bytes(),
        blake3::hash(released).as_bytes()
    );
}
