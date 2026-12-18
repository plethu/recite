#![cfg(test)]

use recite_compiler::authoring::DialogueChanges;
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};
use recite_core::{ChoiceId, LineId};

const BEFORE: &str = concat!(
    ":: start default\n",
    "> @greet\n",
    "  Morning.\n",
    "> @weather\n",
    "  Fog again.\n",
    "> @farewell\n",
    "  Off you go.\n",
    "  ? @stay\n",
    "    Stay a while.\n",
    "    -> END\n",
    "  ? @leave\n",
    "    Leave.\n",
    "    -> END\n",
);

/// `weather` moves below `farewell` unchanged, `greet` is reworded, `farewell` changes speaker,
/// `stay` is reworded, `leave` is removed, and `ask` and `wait` are new.
const AFTER: &str = concat!(
    ":: start default\n",
    "> @greet\n",
    "  Good morning.\n",
    "> speaker=nell @farewell\n",
    "  Off you go.\n",
    "> @weather\n",
    "  Fog again.\n",
    "> @ask\n",
    "  Coming?\n",
    "  ? @stay\n",
    "    Stay for tea.\n",
    "    -> END\n",
    "  ? @wait\n",
    "    Wait.\n",
    "    -> END\n",
);

fn compile(source: &str) -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new("scenes/dock.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("build/dock.recitec").expect("asset id"),
            SourceMapId::new("build/dock.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn lines(ids: &[&str]) -> Vec<LineId> {
    ids.iter().map(|id| LineId::new(*id).expect("id")).collect()
}

fn choices(ids: &[&str]) -> Vec<ChoiceId> {
    ids.iter()
        .map(|id| ChoiceId::new(*id).expect("id"))
        .collect()
}

#[test]
fn matches_lines_and_choices_by_stable_id() {
    let changes = DialogueChanges::between(Some(&compile(BEFORE)), Some(&compile(AFTER)));

    assert_eq!(changes.lines.added, lines(&["ask"]));
    assert_eq!(changes.lines.revised, lines(&["greet", "farewell"]));
    assert_eq!(changes.lines.removed, []);
    assert_eq!(changes.choices.added, choices(&["wait"]));
    assert_eq!(changes.choices.revised, choices(&["stay"]));
    assert_eq!(changes.choices.removed, choices(&["leave"]));
}

#[test]
fn the_same_build_has_no_changes() {
    let asset = compile(BEFORE);
    assert!(DialogueChanges::between(Some(&asset), Some(&asset)).is_empty());
}

#[test]
fn a_scene_on_one_side_only_is_wholly_added_or_removed() {
    let asset = compile(BEFORE);
    let added = DialogueChanges::between(None, Some(&asset));
    assert_eq!(added.lines.added, lines(&["greet", "weather", "farewell"]));
    assert_eq!(added.choices.added, choices(&["stay", "leave"]));
    assert_eq!(added.lines.removed, []);
    assert_eq!(added.lines.revised, []);

    let removed = DialogueChanges::between(Some(&asset), None);
    assert_eq!(
        removed.lines.removed,
        lines(&["greet", "weather", "farewell"])
    );
    assert_eq!(removed.choices.removed, choices(&["stay", "leave"]));
    assert_eq!(removed.lines.added, []);
}
