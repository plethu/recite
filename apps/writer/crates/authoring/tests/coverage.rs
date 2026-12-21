use recite_compiler::authoring::{CoverageKind, CoverageState, RunOutcome};
use recite_core::project::ProjectManifest;
use recite_writer_model::{CoverageFailure, FixtureProblem, ProjectFixture, Workbench};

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
    "  ? @w4nb2tc\n",
    "    Down.\n",
    "    -> cellar\n",
    ":: cellar\n",
    "> @m2xq7cd\n",
    "  It is dark.\n",
    "-> END\n",
    ":: attic\n",
    "> @p9vd3ke\n",
    "  Only another scene comes here.\n",
    "-> END\n",
);

fn fixture(dir: &std::path::Path, key: &str, source: &str) -> std::io::Result<ProjectFixture> {
    let path = dir.join(key);
    std::fs::write(&path, source)?;
    Ok(ProjectFixture {
        key: key.to_owned(),
        path,
    })
}

#[test]
fn coverage_runs_project_fixtures_against_the_current_revision() {
    let dir = tempfile::tempdir().unwrap();
    let model = Workbench::new(SCENE).unwrap();
    let fixtures = vec![
        fixture(
            dir.path(),
            "dock.toml",
            "[dialogue]\nchoices = [\"rthh7ab\"]\n",
        )
        .unwrap(),
        fixture(dir.path(), "broken.toml", "[dialogue\n").unwrap(),
    ];

    let coverage = model
        .coverage_request()
        .unwrap()
        .run("start", &[], &fixtures)
        .unwrap();

    assert_eq!(coverage.revision, model.document().revision());
    assert_eq!(coverage.not_run.len(), 1);
    assert_eq!(coverage.not_run[0].0.key, "broken.toml");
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
    let gaps = coverage
        .gaps
        .iter()
        .map(|gap| (gap.item.unit.key(), gap.text.as_deref()))
        .collect::<Vec<_>>();
    let lines = coverage.counts(CoverageKind::Line);
    assert_eq!(
        (lines.visited, lines.total),
        (1, 2),
        "the attic's line is out of reach"
    );
    // The unentered cellar stands for its line, and the attic is out of this scene's reach.
    assert_eq!(
        gaps,
        [
            ("kq3mz8a", Some("Home.")),
            ("w4nb2tc", Some("Down.")),
            ("cellar", None)
        ]
    );
}

#[test]
fn an_unknown_start_block_is_reported() {
    let model = Workbench::new(SCENE).unwrap();
    let failure = model
        .coverage_request()
        .unwrap()
        .run("vault", &[], &[])
        .err()
        .unwrap();
    assert!(matches!(failure, CoverageFailure::UnknownBlock(block) if block == "vault"));
}

#[test]
fn a_fixture_runs_only_from_the_scene_it_names() {
    let dir = tempfile::tempdir().unwrap();
    let model = Workbench::new(SCENE).unwrap();
    let scenes = ProjectManifest::load_str(
        "recite.project.toml",
        "format_version = 1\n\
         [[scenes]]\nid = \"arrival\"\nasset = \"a.recitec\"\nblock = \"start\"\n\
         [[scenes]]\nid = \"attic\"\nasset = \"a.recitec\"\nblock = \"attic\"\n",
    )
    .manifest
    .unwrap()
    .scenes;
    let fixtures = [
        ("any.toml", "[dialogue]\nchoices = [\"kq3mz8a\"]\n"),
        ("attic.toml", "[dialogue]\nscene = \"attic\"\n"),
        (
            "dock.toml",
            "[dialogue]\nscene = \"arrival\"\nchoices = [\"rthh7ab\"]\n",
        ),
        ("gone.toml", "[dialogue]\nscene = \"cellar\"\n"),
    ]
    .map(|(key, source)| fixture(dir.path(), key, source).unwrap());

    let coverage = model
        .coverage_request()
        .unwrap()
        .run("start", &scenes, &fixtures)
        .unwrap();

    let ran = coverage.report.identity().fixtures.iter();
    assert_eq!(
        ran.map(|fixture| fixture.path.as_str()).collect::<Vec<_>>(),
        ["any.toml", "dock.toml"]
    );
    assert!(
        coverage
            .report
            .runs()
            .all(|(outcome, _)| outcome.is_completed())
    );
    assert!(matches!(
        coverage.not_run.as_slice(),
        [(fixture, FixtureProblem::UnknownScene(id))] if fixture.key == "gone.toml" && id == "cellar"
    ));
}
