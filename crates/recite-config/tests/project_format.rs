use recite_config::project_format;
use recite_core::Indent;
use tempfile::TempDir;

fn project(manifest: &str) -> TempDir {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    std::fs::write(temp.path().join("recite.project.toml"), manifest)
        .unwrap_or_else(|error| panic!("manifest: {error}"));
    std::fs::create_dir(temp.path().join("scratch"))
        .unwrap_or_else(|error| panic!("scratch: {error}"));
    temp
}

#[test]
fn a_folder_reads_the_format_of_the_nearest_manifest_above_it() {
    let temp = project(
        "format_version = 1\n\n[discovery]\nsource_roots = [\"dialogue\"]\n\n[format]\nindent = \"tab\"\n",
    );
    let format = project_format(temp.path().join("scratch"))
        .unwrap_or_else(|error| panic!("format: {error}"));
    assert_eq!(format.indent, Indent::Tab);
}

#[test]
fn a_folder_outside_any_project_takes_the_default_format() {
    let temp = TempDir::new().unwrap_or_else(|error| panic!("tempdir: {error}"));
    let format = project_format(temp.path()).unwrap_or_else(|error| panic!("format: {error}"));
    assert_eq!(format.indent, Indent::default());
}

#[test]
fn an_unreadable_manifest_is_an_error_rather_than_the_default() {
    for manifest in [
        "format_version = 1\n\n[format]\nindent = 3\n",
        "format_version = 99\n",
        "format_version = 1\n[format\n",
    ] {
        let temp = project(manifest);
        assert!(
            project_format(temp.path().join("scratch")).is_err(),
            "{manifest:?} was read"
        );
    }
}
