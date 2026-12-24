use super::*;

fn small() -> (FixtureProfile, FixtureSummary) {
    let workspace = workspace_root();
    let profiles = FixtureConfigSet::load_path(&workspace.join("fixtures/synthetic/profiles.toml"))
        .expect("profiles");
    let profile = profiles.profile("small").expect("profile").clone();
    let summary = read_summary(&workspace, BenchmarkScale::Small).expect("summary");
    (profile, summary)
}

#[test]
fn a_project_with_missing_or_stray_files_is_generated_again() {
    let (profile, summary) = small();
    let folder = tempfile::tempdir().expect("folder");
    let root = folder.path().join("small");
    ensure_generated(&profile, &summary, &root).expect("generate");
    assert!(is_complete(&root, &summary));

    // Rust-cache keeps the folders under `target` and deletes the files in them.
    for file in &summary.files {
        fs::remove_file(root.join(&file.path)).expect("remove");
    }
    ensure_generated(&profile, &summary, &root).expect("replace emptied project");
    assert!(is_complete(&root, &summary));

    let stray = root.join("src/stray.recite");
    fs::write(&stray, ":: stray\n>\n").expect("write");
    ensure_generated(&profile, &summary, &root).expect("replace stale project");
    assert!(!stray.exists());
    assert!(is_complete(&root, &summary));
}
