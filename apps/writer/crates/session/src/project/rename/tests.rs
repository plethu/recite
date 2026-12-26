use super::*;
use crate::recovery::{Recovery, RecoveryStore};
use recite_writer_model::View;
use std::{fs, io};
const SOURCE: &str = ":: start default\n> @ffee6p8\n  Hello.\n-> old\n\n:: old\n-> END\n";
fn fixture() -> (tempfile::TempDir, ProjectFiles, Workbench) {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("recite.project.toml"),
        "format_version=1\n",
    )
    .unwrap();
    fs::write(root.path().join("a.recite"), SOURCE).unwrap();
    fs::write(root.path().join("z.recite"), ":: other\n-> a.recite::old\n").unwrap();
    let mut files = ProjectFiles::open(root.path()).unwrap();
    let model = files.workbench().unwrap();
    (root, files, model)
}
#[test]
fn cold_recovered_changes_are_retained_and_refuse_the_reviewed_rename() {
    let (root, mut files, mut model) = fixture();
    files.review_rename(&mut model, "old", "new").unwrap();
    let path = root.path().join("z.recite");
    let baseline = read_regular(&path).unwrap();
    let changed = baseline.replace(":: other", ":: recovered");
    let recovered = Workbench::open("z.recite", &changed).unwrap();
    let mut store = RecoveryStore::open(&path).unwrap();
    store
        .persist(Some(Recovery::new(baseline.into(), recovered.recovery())))
        .unwrap();
    drop(store);
    assert!(matches!(
        files.apply_rename(&mut model),
        Err(FileError::RecoveredRenameInput(_))
    ));
    assert_eq!(model.document().source(), SOURCE);
    assert_eq!(files.retained[&path].model.document().source(), changed);
    assert!(!files.project_edit_recovery_pending());
    assert_eq!(files.current, root.path().join("a.recite"));
}
#[test]
fn final_grouped_cleanup_sync_failure_keeps_edit_navigation_and_save_excluded_until_retry() {
    let (root, mut files, mut model) = fixture();
    model.select(View::Passage("ffee6p8".into())).unwrap();
    files.review_rename(&mut model, "old", "new").unwrap();
    let blocked = root.path().join("a.recite.recite-editor-recovery.json");
    fs::create_dir(&blocked).unwrap();
    assert!(files.apply_rename(&mut model).is_err());
    assert!(files.project_edit_recovery_pending());
    assert!(model.document().source().contains(":: new"));
    fs::remove_dir(&blocked).unwrap();
    assert!(
        files
            .finish_project_edit_with_sync(&model, |_| Err(io::Error::other("final sync failed")))
            .is_err()
    );
    assert!(files.manifest.pending().is_empty());
    assert!(files.project_edit_recovery_pending());
    assert!(matches!(
        files.require_project_edit_ready(),
        Err(FileError::ProjectEditRecoveryPending)
    ));
    assert!(files.require_navigation_ready().is_err());
    assert!(files.require_idle_save().is_err());
    assert!(files.checkpoint(&model).is_err());
    files.finish_project_edit(&model).unwrap();
    assert!(!files.project_edit_recovery_pending());
    assert!(model.document().source().contains(":: new"));
}

const MANIFEST: &str = "format_version = 1\n\n[discovery]\nfixtures = [\"tests/*.toml\"]\n\n\
                        [[scenes]]\nid = \"a\"\nasset = \"build/a.recitec\"\nblock = \"old\"\n\
                        participants = [\"mara\"]\n";
const KEYED: &str = "[choices]\nold = \"go\" # onwards\n";

struct Project {
    root: tempfile::TempDir,
    files: ProjectFiles,
    model: Workbench,
}

impl Project {
    fn renamed() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("tests")).unwrap();
        for (path, text) in [
            ("recite.project.toml", MANIFEST),
            ("a.recite", SOURCE),
            ("tests/keyed.toml", KEYED),
            ("tests/other.toml", "[choices]\nother = \"old\"\n"),
        ] {
            fs::write(root.path().join(path), text).unwrap();
        }
        let mut files = ProjectFiles::open(root.path()).unwrap();
        let mut model = files.workbench().unwrap();
        files.review_rename(&mut model, "old", "new").unwrap();
        let reviewed = &files.rename_review.as_ref().unwrap().plan.files;
        assert_eq!(
            reviewed
                .iter()
                .map(|change| change.document.as_str())
                .collect::<Vec<_>>(),
            ["recite.project.toml", "tests/keyed.toml"]
        );
        files.apply_rename(&mut model).unwrap();
        Self { root, files, model }
    }

    fn on_disk(&self) -> (String, String) {
        let read = |path| fs::read_to_string(self.root.path().join(path)).unwrap();
        (read("recite.project.toml"), read("tests/keyed.toml"))
    }

    fn save_all(&mut self) -> Result<(), FileError> {
        self.files.save_all(&mut self.model)
    }
}

fn before() -> (String, String) {
    (MANIFEST.to_owned(), KEYED.to_owned())
}

fn after() -> (String, String) {
    (
        MANIFEST.replace("block = \"old\"", "block = \"new\""),
        KEYED.replace("old =", "new ="),
    )
}

#[test]
fn saving_writes_them_and_undo_puts_them_back() {
    let mut project = Project::renamed();
    assert_eq!(project.on_disk(), before(), "a rename waits for a save");
    assert!(
        project
            .files
            .rename_history(&mut project.model, false)
            .unwrap()
    );
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), before());
    assert!(
        project
            .files
            .rename_history(&mut project.model, true)
            .unwrap()
    );
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), after());
    assert!(!project.files.project_edit_pending(&project.model));
    assert!(
        project
            .files
            .rename_history(&mut project.model, false)
            .unwrap()
    );
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), before());
}

#[test]
fn an_unsaved_rename_survives_closing_the_project() {
    let project = Project::renamed();
    let Project { root, files, model } = project;
    drop((files, model));
    let mut files = ProjectFiles::open(root.path()).unwrap();
    let model = files.workbench().unwrap();
    let mut project = Project { root, files, model };
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), after());
}

#[test]
fn a_second_rename_starts_from_the_unsaved_first() {
    let mut project = Project::renamed();
    project
        .files
        .review_rename(&mut project.model, "new", "newer")
        .unwrap();
    project.files.apply_rename(&mut project.model).unwrap();
    project.save_all().unwrap();
    assert_eq!(project.on_disk().1, KEYED.replace("old =", "newer ="));
}

#[test]
fn a_fixture_changed_elsewhere_is_never_overwritten() {
    let mut project = Project::renamed();
    let keyed = project.root.path().join("tests/keyed.toml");
    let theirs = "[choices]\nold = \"stay\"\n";
    fs::write(&keyed, theirs).unwrap();
    let error = project.save_all().unwrap_err();
    assert!(matches!(&error, FileError::Saving { path, .. } if *path == keyed));
    assert_eq!(project.on_disk(), (MANIFEST.to_owned(), theirs.to_owned()));

    fs::write(&keyed, KEYED).unwrap();
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), after());
    fs::write(&keyed, theirs).unwrap();
    assert!(matches!(
        project.files.rename_history(&mut project.model, false),
        Err(FileError::StaleRename)
    ));
}

#[test]
fn undo_after_a_half_finished_save_restores_the_fixture_it_wrote() {
    let mut project = Project::renamed();
    let manifest = project.root.path().join("recite.project.toml");
    let theirs = format!("{MANIFEST}# theirs\n");
    fs::write(&manifest, &theirs).unwrap();
    assert!(project.save_all().is_err());
    assert_eq!(project.on_disk(), (theirs, after().1));

    fs::write(&manifest, MANIFEST).unwrap();
    assert!(
        project
            .files
            .rename_history(&mut project.model, false)
            .unwrap()
    );
    project.save_all().unwrap();
    assert_eq!(project.on_disk(), before());
}
