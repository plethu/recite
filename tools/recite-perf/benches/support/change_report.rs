//! What `recite report` does once both builds exist: the candidate built once for every scene,
//! lines and choices matched by ID, saves carried across, and each scene's fixture run once.
//! Writing and discovering the project are untimed.
use std::fmt::Write as _;
use std::path::Path;

use recite_build::build_dialogue;
use recite_compiler::authoring::{
    BuildControl, DialogueChanges, FixtureIdentity, Reached, reached,
};
use recite_config::ProjectDiscoveryReport;
use recite_core::compiled::{CompiledDialogue, canonical_source_fingerprint};
use recite_fixture::{RuntimeFixture, observe_coverage};
use recite_runtime::resume::{SaveImpactSummary, analyze_save_impact};

/// What the candidate changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Revision {
    /// Two lines of every scene reworded.
    Reworded,
    /// Nothing, so every save resumes exactly.
    Unchanged,
}

pub(super) struct Input {
    revision: Revision,
    baseline: CompiledDialogue,
    candidate: ProjectDiscoveryReport,
    fixtures: Vec<(String, RuntimeFixture, FixtureIdentity)>,
    scenes: usize,
    lines: usize,
    _directory: tempfile::TempDir,
}

pub(super) struct Compared {
    input: Input,
    changes: DialogueChanges,
    saves: SaveImpactSummary,
    reached: Reached,
}

/// A project of `scenes` scenes of `lines` lines, one file each, built as the baseline, then
/// changed by `revision` as the candidate. Each scene's fixture names its own start block.
pub(super) fn prepare(scenes: usize, lines: usize, revision: Revision) -> Input {
    let directory = tempfile::tempdir().unwrap_or_else(|error| panic!("project: {error}"));
    let root = directory.path();
    let mut manifest = String::from("format_version = 1\n");
    for scene in 0..scenes {
        let _ = write!(
            manifest,
            "[[scenes]]\nid = \"scene_{scene}\"\nasset = \"build/scene_{scene}.recitec\"\nblock = \"scene_{scene}\"\nparticipants = [\"narrator\"]\n"
        );
    }
    write(root, "recite.project.toml", &manifest);
    for scene in 0..scenes {
        write(
            root,
            &format!("scene_{scene}.recite"),
            &source(scene, lines, "The lamps are low."),
        );
    }
    let baseline = build_dialogue(&discover(root), &BuildControl::new())
        .unwrap_or_else(|error| panic!("baseline: {error}"))
        .unwrap_or_else(|| panic!("baseline has no scenes"))
        .into_dialogue();
    if revision == Revision::Reworded {
        for scene in 0..scenes {
            write(
                root,
                &format!("scene_{scene}.recite"),
                &source(scene, lines, "The lamps burn bright."),
            );
        }
    }
    let fixtures = (0..scenes)
        .map(|scene| {
            let text = format!(
                "[dialogue]\nscene = \"scene_{scene}\"\n\n[conditions]\n\"lit()\" = true\n\n[choices]\ns{scene}_ask = \"s{scene}_stay\"\n"
            );
            let path = format!("tests/scene_{scene}.toml");
            let fixture = RuntimeFixture::parse(Path::new(&path), &text)
                .unwrap_or_else(|error| panic!("fixture: {error}"));
            let identity = FixtureIdentity {
                path,
                fingerprint: canonical_source_fingerprint(&text),
                locale: None,
                catalogues: Vec::new(),
            };
            (format!("scene_{scene}"), fixture, identity)
        })
        .collect();
    Input {
        revision,
        baseline,
        candidate: discover(root),
        fixtures,
        scenes,
        lines,
        _directory: directory,
    }
}

fn source(scene: usize, lines: usize, reworded: &str) -> String {
    let mut source = format!(
        ":: scene_{scene}{}\n",
        if scene == 0 { " default" } else { "" }
    );
    for line in 0..lines {
        let text = if line % 4 == 0 {
            reworded
        } else {
            "A courier waits by the café door."
        };
        let _ = write!(source, "> @s{scene}_l{line}\n  {text}\n");
    }
    let _ = write!(
        source,
        ":if lit()\n  > @s{scene}_lit\n    The hall is warm.\n> @s{scene}_ask\n  Stay or go?\n  ? @s{scene}_stay\n    Stay.\n    -> END\n  ? @s{scene}_go\n    Go.\n    -> END\n"
    );
    source
}

fn write(root: &Path, name: &str, text: &str) {
    std::fs::write(root.join(name), text).unwrap_or_else(|error| panic!("{name}: {error}"));
}

fn discover(root: &Path) -> ProjectDiscoveryReport {
    recite_config::discover_project(root).unwrap_or_else(|error| panic!("discovery: {error}"))
}

pub(super) fn run(input: Input) -> Compared {
    let candidate = build_dialogue(&input.candidate, &BuildControl::new())
        .unwrap_or_else(|error| panic!("candidate: {error}"))
        .unwrap_or_else(|| panic!("candidate has no scenes"))
        .into_comparable(&input.baseline)
        .unwrap_or_else(|error| panic!("candidate: {error}"));
    let changes = DialogueChanges::between(Some(&input.baseline), Some(&candidate));
    let saves = analyze_save_impact(&input.baseline, &candidate)
        .unwrap_or_else(|error| panic!("saves: {error}"))
        .summary();
    let runs = input
        .fixtures
        .iter()
        .map(|(block, fixture, identity)| {
            observe_coverage(&candidate, block, fixture, identity.clone(), None, 10_000)
                .unwrap_or_else(|error| panic!("fixture: {error}"))
        })
        .collect::<Vec<_>>();
    Compared {
        reached: reached(&candidate, &runs),
        input,
        changes,
        saves,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the benchmark harness hands each setup value to its teardown by value"
)]
pub(super) fn validate(compared: Compared) {
    let scenes = compared.input.scenes;
    let revised = scenes * compared.input.lines.div_ceil(4);
    let lines = &compared.changes.lines;
    match compared.input.revision {
        Revision::Reworded => {
            assert_eq!(lines.revised.len(), revised);
            assert!(lines.added.is_empty() && lines.removed.is_empty());
            assert!(compared.changes.choices.is_empty());
            assert_eq!(compared.saves.fallback, 0);
        }
        Revision::Unchanged => {
            assert!(compared.changes.is_empty());
            assert_eq!(compared.saves.exact, compared.saves.total);
        }
    }
    assert!(compared.saves.total > scenes);
    for id in lines.revised.iter() {
        assert!(compared.reached.delivered(id), "{id}");
    }
    let arms = compared.reached.arms();
    assert_eq!((arms.visited, arms.total), (scenes, scenes * 2));
}
