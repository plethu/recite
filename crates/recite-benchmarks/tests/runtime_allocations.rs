use std::alloc::System;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

use recite_benchmarks::runtime_allocations::{
    RuntimeAllocationOptions, build_runtime_allocation_report,
};
use recite_benchmarks::{BenchmarkFixture, BenchmarkScale};
use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

static ALLOCATION_TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn tiny_runtime_allocation_report_covers_hot_path_operations()
-> Result<(), Box<dyn std::error::Error>> {
    let _guard = allocation_test_guard();
    let report = build_runtime_allocation_report(
        &RuntimeAllocationOptions::new(vec![BenchmarkFixture::Synthetic(BenchmarkScale::Tiny)]),
        GLOBAL,
    )?;

    let fixture = report.fixtures.first().expect("tiny fixture report");
    assert_eq!(fixture.fixture, "tiny");

    let operations = fixture
        .operations
        .iter()
        .map(|operation| operation.operation)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        operations,
        BTreeSet::from([
            "acknowledge_blocking",
            "asset_decode",
            "asset_fingerprint",
            "choose_first",
            "condition_dispatch",
            "effect_blocking",
            "effect_deferred",
            "effect_immediate",
            "full_traversal",
            "localised_next",
            "next_line",
            "next_prompt",
            "session_decode",
            "session_encode",
            "start_scene",
        ])
    );
    assert!(
        fixture
            .operations
            .iter()
            .any(|operation| operation.stats.allocations > 0)
    );
    assert!(
        fixture
            .operations
            .iter()
            .all(|operation| operation.stats.bytes_allocated >= operation.stats.allocations)
    );
    Ok(())
}

#[test]
fn runtime_allocation_markdown_contains_caveats_and_operation_table()
-> Result<(), Box<dyn std::error::Error>> {
    let _guard = allocation_test_guard();
    let report = build_runtime_allocation_report(
        &RuntimeAllocationOptions::new(vec![BenchmarkFixture::Synthetic(BenchmarkScale::Tiny)]),
        GLOBAL,
    )?;
    let markdown = report.to_markdown();

    assert!(markdown.contains("# Recite Runtime Allocation Pressure"));
    assert!(markdown.contains("| Operation | Allocations | Allocated bytes |"));
    assert!(markdown.contains("| start_scene |"));
    assert!(markdown.contains("Clone pressure is inferred"));
    assert!(markdown.contains("#109 establishes the release benchmark baseline profile"));
    Ok(())
}

fn allocation_test_guard() -> MutexGuard<'static, ()> {
    ALLOCATION_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn cold_fingerprint_does_not_allocate_a_second_asset_buffer()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_benchmarks::{compiler::CompilerProject, project::BenchmarkProject};
    use recite_core::compiled::{
        CompiledDialogue, FlatDialogue, canonical_compiled_dialogue_fingerprint,
        encode_compiled_dialogue_messagepack,
    };
    let _guard = allocation_test_guard();
    let project =
        BenchmarkProject::load_fixture(BenchmarkFixture::Synthetic(BenchmarkScale::Medium))?;
    let compiled = CompilerProject::load(&project)?.compile_with_schema()?;
    let expected = FlatDialogue::read(&compiled.asset().bytes)?
        .content_fingerprint()
        .clone();
    let canonical_len = encode_compiled_dialogue_messagepack(&compiled.asset().dialogue)?.len();
    let cold = CompiledDialogue::new(compiled.asset().dialogue.clone().into_payload());
    let region = stats_alloc::Region::new(GLOBAL);
    let fingerprint = canonical_compiled_dialogue_fingerprint(&cold)?;
    let cost = region.change();
    assert_eq!(fingerprint, expected);
    assert!(
        cost.bytes_allocated <= 100_000,
        "fingerprint allocation: {cost:?}"
    );
    assert_eq!(cost.reallocations, 0);
    assert!(canonical_len > cost.bytes_allocated * 5);
    Ok(())
}

#[test]
fn borrowed_first_use_allocations_are_independent_of_unreachable_rows_and_sources()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_adapter::LoadedDialogue;
    use recite_core::compiled::{
        CompiledDialogue, decode_compiled_dialogue_messagepack, encode_compiled_dialogue,
    };
    use recite_runtime::{EmptyDialogueContext, next, start_scene};

    let _guard = allocation_test_guard();
    let released = include_bytes!("../../../tests/support/literal_brackets_0_3_1.recitec");
    let baseline = decode_compiled_dialogue_messagepack(released)?;
    let mut with_rows = baseline.clone().into_payload();
    let last = with_rows.statements.last().expect("end statement").clone();
    with_rows.statements.extend(std::iter::repeat_n(last, 4096));
    let mut with_sources = baseline.clone().into_payload();
    let source = with_sources.sources[0].clone();
    with_sources.sources.extend((0..1024).map(|ordinal| {
        let mut source = source.clone();
        source.path = format!("unreferenced/{ordinal:04}.recite");
        source
    }));

    let measure = |asset: &CompiledDialogue| -> Result<_, Box<dyn std::error::Error>> {
        let bytes = encode_compiled_dialogue(asset)?;
        let flat = LoadedDialogue::from_vec(bytes)?;
        let borrow = stats_alloc::Region::new(GLOBAL);
        for _ in 0..128 {
            let dialogue = std::hint::black_box(flat.dialogue());
            std::hint::black_box(dialogue.header().asset_id());
        }
        assert_eq!(borrow.change(), stats_alloc::Stats::default());
        let start = stats_alloc::Region::new(GLOBAL);
        let mut session = start_scene(flat.dialogue(), None)?;
        let start_cost = start.change();
        let first = stats_alloc::Region::new(GLOBAL);
        let event = next(flat.dialogue(), &mut session, &EmptyDialogueContext)?;
        let first_cost = first.change();
        Ok((start_cost, first_cost, event))
    };
    let expected = measure(&baseline)?;
    for payload in [with_rows, with_sources] {
        assert_eq!(measure(&CompiledDialogue::new(payload))?, expected);
    }
    Ok(())
}

#[test]
fn wide_effect_and_metadata_outputs_do_not_grow_their_vectors()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
    use recite_core::compiled::{
        DialogueRef, FlatDialogue, SchemaFingerprint, encode_compiled_dialogue,
    };
    use recite_runtime::{DialogueEvent, EmptyDialogueContext, next, start_scene};

    let _guard = allocation_test_guard();
    let values = "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17";
    let fields = (1..=16)
        .map(|i| format!("key{i}={i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let source = format!(
        ":: start default\n! immediate record(1)\n! immediate record({values})\n> {fields} items=[{values}] @line\n  Hello.\n-> END\n"
    );
    let report = compile_inputs(
        [CompileInput::new("wide.recite", source)],
        CompileOptions::for_asset("wide.recitec", SchemaFingerprint::NoSchema)?,
    )?;
    let owned = report.asset.expect("valid wide event fixture").dialogue;
    let bytes = encode_compiled_dialogue(&owned)?;
    let flat = FlatDialogue::read(&bytes)?;
    for asset in [DialogueRef::from(&owned), (&flat).into()] {
        let mut session = start_scene(asset, None)?;
        // Isolate argument growth from the trace ID formatted for every effect.
        let mut emit = |count| -> Result<_, recite_runtime::DialogueError> {
            let region = stats_alloc::Region::new(GLOBAL);
            let event = next(asset, &mut session, &EmptyDialogueContext)?;
            let cost = region.change();
            assert!(matches!(event, DialogueEvent::Effect(request) if request.args.len() == count));
            Ok(cost.reallocations)
        };
        assert_eq!(emit(1)?, emit(17)?);
        let region = stats_alloc::Region::new(GLOBAL);
        let line = next(asset, &mut session, &EmptyDialogueContext)?;
        let line_cost = region.change();
        assert!(matches!(line, DialogueEvent::Line(line) if line.metadata.len() == 17));
        assert_eq!(line_cost.reallocations, 0);
    }
    Ok(())
}

#[test]
fn inline_line_and_speaker_ids_require_no_temporary_allocation()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
    use recite_core::compiled::{DialogueRef, FlatDialogue, SchemaFingerprint};
    use recite_runtime::{DialogueEvent, EmptyDialogueContext, next, start_scene};

    let _guard = allocation_test_guard();
    let source = ":: start default speaker=ada\n> @note\n  Hello.\n-> END\n";
    let asset = CompileRequest::new(
        [CompileInput::new("ids.recite", source)],
        CompileOptions::for_asset("ids.recitec", SchemaFingerprint::NoSchema)?,
        None,
    )
    .asset()?
    .asset
    .expect("valid dialogue");
    let flat = FlatDialogue::read(&asset.bytes)?;

    for view in [DialogueRef::from(&asset.dialogue), (&flat).into()] {
        let mut session = start_scene(view, None)?;
        let region = stats_alloc::Region::new(GLOBAL);
        let event = next(view, &mut session, &EmptyDialogueContext)?;
        let cost = region.change();
        let DialogueEvent::Line(line) = event else {
            panic!("expected a line");
        };
        assert_eq!(line.id.as_str(), "note");
        assert_eq!(
            line.speaker.as_ref().map(recite_core::SpeakerId::as_str),
            Some("ada")
        );
        assert_eq!(
            cost.allocations, 2,
            "one buffer for each output string: {cost:?}"
        );
        assert_eq!(cost.reallocations, 0);
    }
    Ok(())
}

#[test]
fn flat_encoder_writes_tables_without_a_second_table_buffer()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_benchmarks::{compiler::CompilerProject, project::BenchmarkProject};
    use recite_core::compiled::{FlatDialogue, encode_compiled_dialogue};
    let _guard = allocation_test_guard();
    let project = BenchmarkProject::load_fixture(BenchmarkFixture::RealisticV1Pack)?;
    let compiled = CompilerProject::load(&project)?.compile_with_schema()?;
    let region = stats_alloc::Region::new(GLOBAL);
    let output = encode_compiled_dialogue(&compiled.asset().dialogue)?;
    let cost = region.change();
    assert_eq!(output, compiled.asset().bytes);
    assert_eq!(
        FlatDialogue::read(&output)?.content_fingerprint(),
        compiled
            .asset()
            .dialogue
            .content_fingerprint()
            .expect("valid identity")
    );
    assert!(
        cost.bytes_allocated <= output.len() + output.len() * 4 / 5,
        "encoder allocations for {} bytes: {cost:?}",
        output.len()
    );
    assert_eq!(cost.reallocations, 0);
    Ok(())
}
