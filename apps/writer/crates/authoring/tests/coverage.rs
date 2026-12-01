use recite_compiler::authoring::{CoverageState, RunOutcome};
use recite_writer_model::{CoverageFailure, ProjectFixture, Workbench};

const SCENE: &str = concat!(
    ":: start default\n",
    "> @ffee6p8\n",
    "  Where to?\n",
    "  ? @rthh7ab\n",
    "    The dock.\n",
    "    -> END\n",
    "  ? @kq3mz8a\n",
    "    Home.\n",
    "    -> END\n",
);

fn fixture(dir: &std::path::Path, key: &str, source: &str) -> ProjectFixture {
    let path = dir.join(key);
    std::fs::write(&path, source).unwrap();
    ProjectFixture {
        key: key.to_owned(),
        path,
    }
}

#[test]
fn coverage_runs_project_fixtures_against_the_current_revision() {
    let dir = tempfile::tempdir().unwrap();
    let model = Workbench::new(SCENE).unwrap();
    let fixtures = vec![
        fixture(dir.path(), "dock.toml", "[choices]\nffee6p8 = \"rthh7ab\"\n"),
        fixture(dir.path(), "broken.toml", "[choices\n"),
    ];

    let coverage = model
        .coverage_request("start".to_owned(), fixtures)
        .unwrap()
        .run()
        .unwrap();

    assert_eq!(coverage.revision, model.document().revision());
    assert_eq!(coverage.unreadable.len(), 1);
    assert_eq!(coverage.unreadable[0].0.key, "broken.toml");
    let runs = coverage.report.runs().collect::<Vec<_>>();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].0, &RunOutcome::Completed);
    assert_eq!(coverage.report.identity().fixtures[0].path, "dock.toml");
    let state = |key: &str| {
        coverage
            .report
            .items()
            .iter()
            .find(|item| item.unit.key() == key)
            .unwrap()
            .state
    };
    assert_eq!(state("rthh7ab"), CoverageState::Visited);
    assert_eq!(state("kq3mz8a"), CoverageState::OfferedOnly);
}

#[test]
fn an_unknown_start_block_is_reported() {
    let model = Workbench::new(SCENE).unwrap();
    let failure = model
        .coverage_request("cellar".to_owned(), Vec::new())
        .unwrap()
        .run()
        .err()
        .unwrap();
    assert!(matches!(failure, CoverageFailure::UnknownBlock(block) if block == "cellar"));
}
