//! What `recite export` and `recite stats` share: a compiled asset read back as a script, and its
//! word counts and longest stretches. Compiling is untimed.
use std::fmt::Write as _;

use recite_compiler::authoring::{Script, ScriptSources, ScriptStats, script};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};

/// How many blocks jump round in each loop.
const LOOP: usize = 10;

pub(super) struct Input {
    dialogue: CompiledDialogue,
    blocks: usize,
    lines: usize,
}

pub(super) struct Read {
    input: Input,
    script: Script,
    stats: ScriptStats,
}

/// `blocks` blocks of `lines` lines, each a choice's target. Their jumps make loops of ten blocks,
/// and the last block of each loop also jumps on to the next loop.
pub(super) fn prepare(blocks: usize, lines: usize) -> Input {
    assert_eq!(blocks % LOOP, 0, "whole loops");
    let mut source = String::new();
    for block in 0..blocks {
        let closes_loop = block % LOOP == LOOP - 1;
        let round = if closes_loop {
            block + 1 - LOOP
        } else {
            block + 1
        };
        let _ = writeln!(
            source,
            ":: b{block}{}",
            if block == 0 { " default" } else { "" }
        );
        for line in 0..lines {
            let _ = write!(
                source,
                "> @b{block}_l{line}\n  A courier waits by the café door.\n"
            );
        }
        let _ = write!(source, ":if far()\n  -> b{round}\n");
        if closes_loop && block + 1 < blocks {
            let _ = write!(source, ":if near()\n  -> b{}\n", block + 1);
        }
        let _ = write!(
            source,
            "? @b{block}_on\n  On.\n  -> b{}\n? @b{block}_stay\n  Stay.\n  -> END\n",
            (block + 1) % blocks
        );
    }
    let report = compile_inputs(
        [CompileInput::new("scenes/script.recite", &source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").unwrap_or_else(|error| panic!("version: {error}")),
            CompiledAssetId::new("build/script.recitec")
                .unwrap_or_else(|error| panic!("id: {error}")),
            SourceMapId::new("build/script.recitec.map")
                .unwrap_or_else(|error| panic!("map: {error}")),
            SchemaFingerprint::NoSchema,
        ),
    )
    .unwrap_or_else(|error| panic!("compile: {error}"));
    let dialogue = report
        .asset
        .unwrap_or_else(|| panic!("asset: {:?}", report.diagnostics))
        .dialogue;
    Input {
        dialogue,
        blocks,
        lines,
    }
}

pub(super) fn run(input: Input) -> Read {
    let script = script(&input.dialogue, ScriptSources::default());
    let stats = script.stats(5);
    Read {
        input,
        script,
        stats,
    }
}

pub(super) fn validate(
    Read {
        input,
        script,
        stats,
    }: Read,
) {
    let Input { blocks, lines, .. } = input;
    assert_eq!(script.blocks.len(), blocks);
    assert_eq!(stats.total.lines, blocks * (lines + 2));
    assert_eq!(stats.choices.lines, blocks * 2);
    // A jump back round its own loop adds nothing, so the longest stretch is a loop's last block
    // and the first block of the next loop.
    assert_eq!(stats.stretches.len(), 5);
    assert_eq!(stats.stretches[0].count.lines, 2 * lines);
}
