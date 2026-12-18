#![cfg(test)]

use crate::preview_support;

use preview_support::asset;
use recite_core::compiled::{BlockIndex, BranchArm, CompiledStatementKind};
use recite_runtime::{
    ConditionValue, TraversalStep,
    preview::{
        PreviewConditionResult, PreviewEvent, PreviewInputs, PreviewOptions, PreviewSession,
    },
};

const SCENE: &str = concat!(
    ":: start default\n",
    ":if trusts(player)\n",
    "  :match mood()\n",
    "    :case ready\n",
    "      > @ready\n        Ready.\n",
    "    :case _\n",
    "      > @other\n        Other.\n",
    "-> next\n",
    ":: next\n",
    "> @pick\n",
    "  Pick.\n",
    "  ? @go\n",
    "    Go.\n",
    "    -> last\n",
    ":: last\n",
    "> @done\n",
    "  Done.\n",
    "-> END\n",
);

fn resolve(preview: &mut PreviewSession<'_>, value: ConditionValue) -> Vec<PreviewEvent> {
    let request = match preview.state().status() {
        recite_runtime::preview::PreviewStatus::WaitingForCondition { request } => request.clone(),
        status => panic!("expected a condition request, got {status:?}"),
    };
    preview
        .resolve(
            request.id(),
            PreviewConditionResult::Value(value),
            PreviewInputs::new(),
        )
        .events()
        .to_vec()
}

#[test]
fn trace_path_records_committed_branches_and_block_entries_once() {
    let asset = asset(SCENE);
    let mut preview = PreviewSession::new(&asset, None, PreviewOptions::new()).expect("start");

    preview.step(PreviewInputs::new());
    resolve(&mut preview, ConditionValue::Bool(true));
    // Resolving replays the trial from its boundary; only the committed traversal is recorded.
    assert_eq!(preview.trace().path(), []);
    resolve(
        &mut preview,
        ConditionValue::EnumVariant("ready".to_owned()),
    );
    preview.step(PreviewInputs::new());
    preview.choose(
        recite_core::ChoiceId::new("go").expect("choice"),
        PreviewInputs::new(),
    );
    let end = preview.step(PreviewInputs::new());
    assert!(matches!(end.events(), [PreviewEvent::End { .. }]));

    let path = preview.trace().path();
    let [
        TraversalStep::TookBranch {
            statement: if_statement,
            arm: BranchArm::Then,
        },
        TraversalStep::TookBranch {
            statement: match_statement,
            arm: BranchArm::Match(_),
        },
        TraversalStep::EnteredBlock(next),
        TraversalStep::EnteredBlock(last),
    ] = path
    else {
        panic!("unexpected path {path:?}");
    };
    assert!(matches!(
        asset.statements[if_statement.as_u32() as usize].kind,
        CompiledStatementKind::If { .. }
    ));
    let CompiledStatementKind::Match { arms, .. } =
        &asset.statements[match_statement.as_u32() as usize].kind
    else {
        panic!("expected a match statement");
    };
    assert_eq!(
        path[1],
        TraversalStep::TookBranch {
            statement: *match_statement,
            arm: BranchArm::Match(arms.start),
        }
    );
    assert_eq!((*next, *last), (BlockIndex::new(1), BlockIndex::new(2)));
}

#[test]
fn a_false_condition_without_else_records_the_else_arm() {
    let asset = asset(":: start default\n:if trusts(player)\n  > @kept\n    Kept.\n-> END\n");
    let mut preview = PreviewSession::new(&asset, None, PreviewOptions::new()).expect("start");

    preview.step(PreviewInputs::new());
    let events = resolve(&mut preview, ConditionValue::Bool(false));

    assert!(matches!(events.last(), Some(PreviewEvent::End { .. })));
    assert!(matches!(
        preview.trace().path(),
        [TraversalStep::TookBranch {
            arm: BranchArm::Else,
            ..
        }]
    ));
}
