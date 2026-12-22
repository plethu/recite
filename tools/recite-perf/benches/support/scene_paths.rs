//! Proving what a scene can reach, then planning the plays that cover it. Compiling is untimed.
use std::fmt::Write as _;

use recite_compiler::authoring::{CoverageReport, ScenePaths, coverage_report};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::BlockId;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};

const TOPIC_BLOCKS: usize = 10;

pub(super) struct Input {
    dialogue: CompiledDialogue,
    entry: BlockId,
    report: CoverageReport,
    findings: usize,
    plays: usize,
}

pub(super) struct Explored {
    input: Input,
    findings: usize,
    plays: usize,
}

/// A hub whose choices each lead through ten blocks and back. Each block has a branch that never
/// runs.
pub(super) fn hub(topics: usize) -> Input {
    let mut source = String::from(
        ":: start default\n> @menu\n  What now?\n  ? @leave\n    Leave.\n    -> END\n",
    );
    for topic in 0..topics {
        let _ = write!(source, "  ? @ask{topic}\n    Ask.\n    -> t{topic}_0\n");
    }
    for topic in 0..topics {
        for block in 0..TOPIC_BLOCKS {
            let next = if block + 1 == TOPIC_BLOCKS {
                "start".to_owned()
            } else {
                format!("t{topic}_{}", block + 1)
            };
            let _ = write!(
                source,
                ":: t{topic}_{block}\n:if met()\n  :if not met()\n    > @t{topic}_{block}_dead\n      Never.\n  > @t{topic}_{block}_old\n    Again.\n:else\n  > @t{topic}_{block}_new\n    Hello.\n-> {next}\n"
            );
        }
    }
    prepare(&source, topics * TOPIC_BLOCKS, 2)
}

/// One block of lines that can each be skipped, so play can go from any to any later one.
pub(super) fn optional(lines: usize) -> Input {
    let mut source = String::from(":: start default\n");
    for line in 0..lines {
        let _ = write!(source, ":if met({line})\n  > @l{line}\n    Hello.\n");
    }
    prepare(&source, 0, 3)
}

fn prepare(source: &str, findings: usize, plays: usize) -> Input {
    let report = compile_inputs(
        [CompileInput::new("scenes/paths.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").unwrap_or_else(|error| panic!("version: {error}")),
            CompiledAssetId::new("build/paths.recitec")
                .unwrap_or_else(|error| panic!("id: {error}")),
            SourceMapId::new("build/paths.recitec.map")
                .unwrap_or_else(|error| panic!("map: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("compile: {error}"));
    let dialogue = report
        .asset
        .unwrap_or_else(|| panic!("asset: {:?}", report.diagnostics))
        .dialogue;
    let entry = BlockId::new("start").unwrap_or_else(|error| panic!("block id: {error}"));
    let report =
        coverage_report(&dialogue, &entry, &[]).unwrap_or_else(|error| panic!("coverage: {error}"));
    Input {
        dialogue,
        entry,
        report,
        findings,
        plays,
    }
}

pub(super) fn run(input: Input) -> Explored {
    let paths = ScenePaths::new(&input.dialogue, &input.entry, None)
        .unwrap_or_else(|error| panic!("paths: {error}"));
    let findings = paths.findings(&input.report).len();
    let plays = paths
        .plays(input.report.items().iter().map(|item| &item.unit))
        .len();
    drop(paths);
    Explored {
        input,
        findings,
        plays,
    }
}

pub(super) fn validate(
    Explored {
        input,
        findings,
        plays,
    }: Explored,
) {
    assert_eq!(findings, input.findings);
    assert_eq!(plays, input.plays);
}
