//! Proving what a scene can reach, then planning the plays that cover it. Compiling is untimed.
use std::fmt::Write as _;

use recite_compiler::authoring::{CoverageScope, DialoguePaths};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::BlockId;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};

const TOPIC_BLOCKS: usize = 10;

pub(super) struct Input {
    dialogue: CompiledDialogue,
    entries: Vec<BlockId>,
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
    prepare(&source, &["start".to_owned()], topics * TOPIC_BLOCKS, 2)
}

/// One block of lines that can each be skipped, so play can go from any to any later one.
pub(super) fn optional(lines: usize) -> Input {
    let mut source = String::from(":: start default\n");
    for line in 0..lines {
        let _ = write!(source, ":if met({line})\n  > @l{line}\n    Hello.\n");
    }
    prepare(&source, &["start".to_owned()], 0, 3)
}

/// A project of scenes that share nothing, each followed on its own.
pub(super) fn separate(scenes: usize) -> Input {
    let mut source = String::new();
    let mut entries = Vec::new();
    for scene in 0..scenes {
        let default = if scene == 0 { " default" } else { "" };
        for block in 0..TOPIC_BLOCKS {
            let next = if block + 1 == TOPIC_BLOCKS {
                "END".to_owned()
            } else {
                format!("s{scene}_{}", block + 1)
            };
            let default = if block == 0 { default } else { "" };
            let _ = write!(
                source,
                ":: s{scene}_{block}{default}\n:if met()\n  > @s{scene}_{block}_old\n    Again.\n:else\n  > @s{scene}_{block}_new\n    Hello.\n-> {next}\n"
            );
        }
        entries.push(format!("s{scene}_0"));
    }
    prepare(&source, &entries, 0, scenes * 2)
}

fn prepare(source: &str, entries: &[String], findings: usize, plays: usize) -> Input {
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
    let entries = entries
        .iter()
        .map(|entry| BlockId::new(entry).unwrap_or_else(|error| panic!("block id: {error}")))
        .collect();
    Input {
        dialogue,
        entries,
        findings,
        plays,
    }
}

pub(super) fn run(input: Input) -> Explored {
    let whole = DialoguePaths::new(&input.dialogue, None);
    let mut findings = 0;
    let mut plays = 0;
    for entry in &input.entries {
        let paths = whole
            .scene(entry)
            .unwrap_or_else(|error| panic!("paths: {error}"));
        let report = paths
            .report(&[], CoverageScope::Scene)
            .unwrap_or_else(|error| panic!("coverage: {error}"));
        findings += paths.findings(&report).len();
        plays += paths
            .plays(report.items().iter().map(|item| &item.unit))
            .count();
    }
    drop(whole);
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
