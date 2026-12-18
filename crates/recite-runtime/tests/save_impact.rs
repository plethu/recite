#![cfg(test)]
//! Save-impact analysis classifies every save point of a shipped asset.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompiledMatchPattern, CompilerVersion, SchemaFingerprint,
    SourceMapId,
};
use recite_runtime::DialogueError;
use recite_runtime::resume::{
    PromptResume, ResumeFallbackReason, ResumeLevel, SaveImpactReport, SavePointKind,
    SavePointOutcome, analyze_save_impact, analyze_save_impact_until,
};
use recite_runtime::snapshot::DialogueSessionSnapshotError;

const BASE: &str = concat!(
    ":: start default\n",
    "> @l_one\n",
    "  One.\n",
    "! blocking wait(door)\n",
    "> @l_two\n",
    "  Two.\n",
    "  ? @c_go\n",
    "    Go.\n",
    "    -> next\n",
    "\n",
    ":: next\n",
    "> @l_three\n",
    "  Three.\n",
    "-> END\n",
);

fn compile(source: &str) -> CompiledDialogue {
    compile_files("dialogue/main.recitec", &[("dialogue/a.recite", source)])
}

fn compile_files(asset: &str, files: &[(&str, &str)]) -> CompiledDialogue {
    compile_inputs(
        files
            .iter()
            .map(|(path, source)| CompileInput::new(*path, *source)),
        CompileOptions::new(
            CompilerVersion::new("0.0.1").expect("compiler"),
            CompiledAssetId::new(asset).expect("asset id"),
            SourceMapId::new(format!("{asset}.map")).expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compiles")
    .asset
    .expect("asset")
    .dialogue
}

#[test]
fn identical_assets_resume_every_point_exactly() {
    let base = compile(BASE);
    let report = analyze_save_impact(&base, &compile(BASE)).expect("analyses");
    assert!(report.identical);
    let summary = report.summary();
    // Two block starts, two lines, one blocking effect, one prompt.
    assert_eq!(summary.total, 6);
    assert_eq!(summary.exact, 6);
    assert_eq!(report.fallbacks().count(), 0);
}

#[test]
fn a_stopped_analysis_returns_nothing() {
    let base = compile(BASE);
    let checks = std::cell::Cell::new(0);
    // Stop before the second of the two blocks.
    let stopped = analyze_save_impact_until(&base, &base, || {
        checks.set(checks.get() + 1);
        checks.get() > 1
    })
    .expect("analyses");
    assert_eq!(stopped, None);
    assert_eq!(checks.get(), 2);
    let report = analyze_save_impact_until(&base, &base, || false).expect("analyses");
    assert_eq!(
        report,
        Some(analyze_save_impact(&base, &base).expect("analyses"))
    );
}

#[test]
fn assets_with_different_ids_are_not_compared() {
    let other = compile_files("dialogue/other.recitec", &[("dialogue/a.recite", BASE)]);
    assert!(matches!(
        analyze_save_impact(&compile(BASE), &other),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetMismatch { .. }
        ))
    ));
}

#[test]
fn other_source_files_do_not_change_how_a_save_point_resumes() {
    let quiet = (0..40)
        .map(|n| {
            (
                format!("dialogue/q{n}.recite"),
                format!(":: q{n}\n> @q{n}\n  Quiet.\n"),
            )
        })
        .collect::<Vec<_>>();
    let edited = BASE.replace("  Two.", "  Two, then.");
    let alone = analyze_save_impact(&compile(BASE), &compile(&edited)).expect("analyses");
    let among_many = analyze_save_impact(
        &compile_files("dialogue/main.recitec", &beside(BASE, &quiet)),
        &compile_files("dialogue/main.recitec", &beside(&edited, &quiet)),
    )
    .expect("analyses");
    assert_eq!(outside_quiet(&among_many), outside_quiet(&alone));
    // Each quiet file adds a block start and a line.
    assert_eq!(among_many.summary().total, alone.summary().total + 40 * 2);
}

fn beside<'a>(main: &'a str, others: &'a [(String, String)]) -> Vec<(&'a str, &'a str)> {
    std::iter::once(("dialogue/a.recite", main))
        .chain(
            others
                .iter()
                .map(|(path, source)| (path.as_str(), source.as_str())),
        )
        .collect()
}

fn outside_quiet(report: &SaveImpactReport) -> Vec<(SavePointKind, SavePointOutcome)> {
    report
        .points
        .iter()
        .filter(|point| !point.block_id.as_str().starts_with('q'))
        .map(|point| (point.kind.clone(), point.outcome.clone()))
        .collect()
}

#[test]
fn edits_are_classified_per_save_point() {
    let base = compile(BASE);
    let patched = compile(
        &BASE
            .replacen("! blocking wait(door)\n", "! blocking wait(gate)\n", 1)
            .replacen("  Three.\n", "  Three, edited.\n", 1)
            .replacen(
                "    -> next\n",
                "    -> next\n  ? @c_stay\n    Stay.\n    -> END\n",
                1,
            ),
    );
    let report = analyze_save_impact(&base, &patched).expect("analyses");
    assert!(!report.identical);
    let outcome = |kind: &SavePointKind| {
        report
            .points
            .iter()
            .find(|point| &point.kind == kind)
            .map(|point| point.outcome.clone())
            .expect("save point is reported")
    };

    assert!(matches!(
        outcome(&SavePointKind::BlockingEffect {
            function: "wait".to_owned()
        }),
        SavePointOutcome::Fallback {
            reason: ResumeFallbackReason::StatementsChanged { .. },
            block_available: true,
        }
    ));
    // The line before the changed effect relocates through its own ID.
    assert_eq!(
        outcome(&SavePointKind::AfterLine {
            line: recite_core::LineId::new("l_one").expect("id")
        }),
        SavePointOutcome::Resumes {
            level: ResumeLevel::Relocated,
            prompt: PromptResume::None,
        }
    );
    let prompt = report
        .points
        .iter()
        .find(|point| matches!(point.kind, SavePointKind::Prompt { .. }))
        .expect("prompt");
    assert_eq!(
        prompt.outcome,
        SavePointOutcome::Resumes {
            level: ResumeLevel::Relocated,
            prompt: PromptResume::Reevaluated,
        }
    );
    assert_eq!(prompt.baseline_span.start.line(), 5);
    assert_eq!(
        outcome(&SavePointKind::AfterLine {
            line: recite_core::LineId::new("l_three").expect("id")
        }),
        SavePointOutcome::Resumes {
            level: ResumeLevel::TextEdited,
            prompt: PromptResume::None,
        }
    );
    let summary = report.summary();
    assert_eq!(summary.fallback, 1);
    assert_eq!(summary.reevaluated_prompts, 1);
    let fallback = report.fallbacks().next().expect("one fallback");
    assert_eq!(fallback.block_id.as_str(), "start");
    assert!(fallback.candidate_block_span.is_some());
}

#[test]
fn removed_block_reports_no_candidate_span() {
    let base = compile(BASE);
    let patched = compile(&BASE.replacen(":: next\n", ":: later\n", 1).replacen(
        "-> next\n",
        "-> later\n",
        1,
    ));
    let report = analyze_save_impact(&base, &patched).expect("analyses");
    let removed = report
        .fallbacks()
        .filter(|point| point.block_id.as_str() == "next")
        .collect::<Vec<_>>();
    assert_eq!(removed.len(), 2);
    for point in removed {
        assert_eq!(point.candidate_block_span, None);
        assert!(matches!(
            point.outcome,
            SavePointOutcome::Fallback {
                reason: ResumeFallbackReason::BlockRemoved,
                block_available: false,
            }
        ));
    }
}

#[test]
fn statements_no_player_can_reach_are_not_save_points() {
    let reachable = concat!(
        ":: start default\n",
        "> @l_one\n",
        "  One.\n",
        ":if ready()\n",
        "  -> END\n",
        "> @l_ask\n",
        "  Where?\n",
        "  ? @c_go\n",
        "    Go.\n",
        "    -> END\n",
    );
    let with_dead_code = reachable.replace(
        "  -> END\n> @l_ask",
        "  -> END\n  > @l_dead_branch\n    Dead.\n> @l_ask",
    ) + "> @l_dead\n  Dead.\n";
    let base = compile(&with_dead_code);
    let report = analyze_save_impact(&base, &compile(reachable)).expect("analyses");
    // A block start, a line, a prompt: nothing after the divert or the prompt.
    assert_eq!(report.summary().total, 3);
    assert_eq!(report.fallbacks().count(), 0);
}

#[test]
fn statements_after_a_branch_that_always_leaves_are_not_save_points() {
    for branch in [
        ":if ready()\n  -> work\n:else\n  -> END\n",
        ":match mood()\n  :case tired\n    -> work\n  :case _\n    -> END\n",
    ] {
        let reachable =
            format!(":: start default\n> @l_a\n  A.\n{branch}\n:: work\n> @l_work\n  W.\n-> END\n");
        let with_dead_code = reachable.replace(
            &format!("{branch}\n"),
            &format!("{branch}> @l_dead\n  Dead.\n! immediate dead_fx()\n\n"),
        );
        let report =
            analyze_save_impact(&compile(&with_dead_code), &compile(&reachable)).expect("analyses");
        // Two block starts and two lines: nothing after the branch.
        assert_eq!(report.summary().total, 4, "{branch}");
        assert_eq!(report.fallbacks().count(), 0, "{branch}");
    }
    // A branch that can fall through keeps the statements after it.
    let falls_through = concat!(
        ":: start default\n",
        ":if ready()\n",
        "  -> END\n",
        "> @l_after\n",
        "  After.\n",
        "-> END\n",
    );
    let report =
        analyze_save_impact(&compile(falls_through), &compile(falls_through)).expect("analyses");
    assert_eq!(report.summary().total, 2);
}

#[test]
fn match_arms_traversal_can_never_select_are_not_save_points() {
    let selectable = concat!(
        ":: start default\n",
        ":match mood()\n",
        "  :case tired\n",
        "    > @l_tired\n",
        "      Tired.\n",
        "  :case _\n",
        "    > @l_other\n",
        "      Other.\n",
        "> @l_after\n",
        "  After.\n",
        "-> END\n",
    );
    // Validation rejects such arms in source, so the baseline is patched
    // after compiling: an older compiler accepted them.
    let mut with_repeats = compile(concat!(
        ":: start default\n",
        ":match mood()\n",
        "  :case tired\n",
        "    > @l_tired\n",
        "      Tired.\n",
        "  :case calm\n",
        "    > @l_again\n",
        "      Again.\n",
        "  :case rested\n",
        "    > @l_other\n",
        "      Other.\n",
        "  :case _\n",
        "    > @l_second\n",
        "      Second.\n",
        "> @l_after\n",
        "  After.\n",
        "-> END\n",
    ))
    .into_payload();
    with_repeats.match_arms[1].pattern = CompiledMatchPattern::Variant("tired".to_owned());
    with_repeats.match_arms[2].pattern = CompiledMatchPattern::Wildcard;
    let with_repeats = CompiledDialogue::new(with_repeats);
    let report = analyze_save_impact(&with_repeats, &compile(selectable)).expect("analyses");
    // A block start, the first arm's line, the first wildcard's line and the
    // line after: the repeated arms are never entered.
    assert_eq!(report.summary().total, 4);
    assert_eq!(report.fallbacks().count(), 0);
}

#[test]
fn saved_landmarks_are_found_by_their_ids() {
    let base = compile(concat!(
        ":: start default\n",
        "> @l_a\n  A.\n",
        "> @l_b\n  B.\n",
        "> @l_c\n  C.\n",
        "> @l_d\n  D.\n",
        "> @l_ask\n  Pick.\n",
        "  ? @c_x\n    X.\n    -> END\n",
        "  ? @c_y\n    Y.\n    -> END\n",
    ));
    let patched = compile(concat!(
        ":: start default\n",
        "> @l_b\n  B.\n",
        "> @l_d\n  D.\n",
        "  ? @c_d\n    On.\n    -> other\n",
        "> @l_ask\n  Pick.\n",
        "  ? @c_x\n    X.\n    -> END\n",
        "> @l_again\n  Again.\n",
        "  ? @c_y\n    Y.\n    -> END\n",
        "\n",
        ":: other\n",
        "> @l_c\n  C.\n",
        "-> END\n",
    ));
    let report = analyze_save_impact(&base, &patched).expect("analyses");
    let after = |line: &str| {
        let line = recite_core::LineId::new(line).expect("id");
        report
            .points
            .iter()
            .find(|point| point.kind == SavePointKind::AfterLine { line: line.clone() })
            .map(|point| point.outcome.clone())
            .expect("save point is reported")
    };
    let reason = |outcome: SavePointOutcome| match outcome {
        SavePointOutcome::Fallback { reason, .. } => Some(reason),
        _ => None,
    };
    assert!(matches!(
        reason(after("l_a")),
        Some(ResumeFallbackReason::LandmarkRemoved { .. })
    ));
    assert!(matches!(after("l_b"), SavePointOutcome::Resumes { .. }));
    assert!(matches!(
        reason(after("l_c")),
        Some(ResumeFallbackReason::LandmarkMoved { .. })
    ));
    // Now a prompt's line: still here, but no longer a line to resume after.
    assert!(matches!(
        reason(after("l_d")),
        Some(ResumeFallbackReason::LandmarkRemoved { .. })
    ));
    let prompt = report
        .points
        .iter()
        .find(|point| matches!(point.kind, SavePointKind::Prompt { .. }))
        .expect("prompt");
    // Its line is in one prompt and one of its choices in the other.
    assert!(matches!(
        reason(prompt.outcome.clone()),
        Some(ResumeFallbackReason::LandmarkAmbiguous { .. })
    ));
}

/// Enough blocks that the analysis spreads them over several threads.
fn many_blocks(removed: impl Fn(usize) -> bool) -> String {
    (0..200).fold(String::new(), |mut source, block| {
        let opening = if block == 0 { " default" } else { "" };
        let _ = writeln!(source, ":: b{block}{opening}");
        if !removed(block) {
            let _ = write!(source, "> @l{block}\n  Line {block}.\n");
        }
        source.push_str("-> END\n\n");
        source
    })
}

#[test]
fn points_of_many_blocks_come_back_in_block_order() {
    let base = compile(&many_blocks(|_| false));
    let report = analyze_save_impact(&base, &compile(&many_blocks(|block| block % 7 == 3)))
        .expect("analyses");
    let order = base
        .blocks
        .iter()
        .flat_map(|block| [block.id.as_str(), block.id.as_str()])
        .collect::<Vec<_>>();
    assert_eq!(
        report
            .points
            .iter()
            .map(|point| point.block_id.as_str())
            .collect::<Vec<_>>(),
        order
    );
    let fallbacks = report
        .fallbacks()
        .map(|point| point.block_id.as_str().to_owned())
        .collect::<Vec<_>>();
    let removed = (0..200)
        .filter(|block| block % 7 == 3)
        .map(|block| format!("b{block}"))
        .collect::<BTreeSet<_>>();
    assert_eq!(fallbacks.iter().cloned().collect::<BTreeSet<_>>(), removed);
    assert_eq!(fallbacks.len(), removed.len());
}

#[test]
fn stopping_an_analysis_of_many_blocks_returns_nothing() {
    let base = compile(&many_blocks(|_| false));
    let checks = AtomicUsize::new(0);
    let stopped = analyze_save_impact_until(&base, &base, || {
        checks.fetch_add(1, Ordering::Relaxed) + 1 >= 5
    })
    .expect("analyses");
    assert_eq!(stopped, None);
    assert_eq!(checks.load(Ordering::Relaxed), 5);
}
