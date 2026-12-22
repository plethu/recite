#![cfg(test)]

use recite_compiler::authoring::{CoverageScope, DialoguePaths, coverage_report};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::BlockId;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};

fn compile(source: &str) -> CompiledDialogue {
    compile_inputs(
        [CompileInput::new("quay.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("quay.recitec").expect("asset id"),
            SourceMapId::new("quay.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail")
    .asset
    .expect("asset")
    .dialogue
}

#[test]
fn scenes_of_one_dialogue_are_followed_and_reported_apart() {
    let dialogue = compile(concat!(
        ":: start default\n> @one\n  One.\n-> shared\n\n",
        ":: other\n> @two\n  Two.\n-> shared\n\n",
        ":: shared\n> @both\n  Both.\n-> END\n\n",
        ":: nowhere\n> @lost\n  Lost.\n-> END\n",
    ));
    let whole = DialoguePaths::new(&dialogue, None);
    let keys = |entry: &str, scope| {
        let entry = BlockId::new(entry).expect("block id");
        let report = whole
            .scene(&entry)
            .and_then(|scene| scene.report(&[], scope))
            .expect("report");
        report
            .items()
            .iter()
            .map(|item| item.unit.key().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys("start", CoverageScope::Scene),
        ["start", "shared", "one", "both"]
    );
    assert_eq!(
        keys("other", CoverageScope::Scene),
        ["other", "shared", "two", "both"]
    );
    let all =
        coverage_report(&dialogue, &BlockId::new("start").expect("block id"), &[]).expect("report");
    assert_eq!(
        whole
            .scene(&all.identity().entry_block)
            .and_then(|scene| scene.report(&[], CoverageScope::Dialogue))
            .as_ref(),
        Ok(&all),
        "a dialogue-wide report is the one coverage_report gives"
    );
}
