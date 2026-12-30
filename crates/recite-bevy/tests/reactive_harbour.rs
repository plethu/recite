use std::path::Path;

#[path = "../examples/reactive_harbour/scenario.rs"]
mod scenario;

#[test]
fn reactive_harbour_preserves_presented_dialogue_and_saved_game_outcomes() -> scenario::Result<()> {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/realistic/reactive-harbour");
    scenario::run(&root)
}
