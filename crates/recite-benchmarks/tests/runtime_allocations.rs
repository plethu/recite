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
    use recite_core::compiled::{CompiledDialogue, canonical_compiled_dialogue_fingerprint};
    let _guard = allocation_test_guard();
    let project =
        BenchmarkProject::load_fixture(BenchmarkFixture::Synthetic(BenchmarkScale::Medium))?;
    let compiled = CompilerProject::load(&project)?.compile_with_schema()?;
    let expected = blake3::hash(&compiled.asset().messagepack);
    let cold = CompiledDialogue::new(compiled.asset().dialogue.clone().into_payload());
    let region = stats_alloc::Region::new(GLOBAL);
    let fingerprint = canonical_compiled_dialogue_fingerprint(&cold)?;
    let cost = region.change();
    assert_eq!(fingerprint.digest().as_bytes(), expected.as_bytes());
    assert!(
        cost.bytes_allocated <= 100_000,
        "fingerprint allocation: {cost:?}"
    );
    assert_eq!(cost.reallocations, 0);
    assert!(compiled.asset().messagepack.len() > cost.bytes_allocated * 5);
    Ok(())
}

#[test]
fn borrowed_first_use_allocations_are_independent_of_unreachable_rows_and_sources()
-> Result<(), Box<dyn std::error::Error>> {
    use recite_core::compiled::{
        CompiledDialogue, FlatDialogue, decode_compiled_dialogue_messagepack,
        encode_compiled_dialogue,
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
        let flat = FlatDialogue::read(&bytes)?;
        let start = stats_alloc::Region::new(GLOBAL);
        let mut session = start_scene(&flat, None)?;
        let start_cost = start.change();
        let first = stats_alloc::Region::new(GLOBAL);
        let event = next(&flat, &mut session, &EmptyDialogueContext)?;
        let first_cost = first.change();
        Ok((start_cost, first_cost, event))
    };
    let expected = measure(&baseline)?;
    for payload in [with_rows, with_sources] {
        assert_eq!(measure(&CompiledDialogue::new(payload))?, expected);
    }
    Ok(())
}
