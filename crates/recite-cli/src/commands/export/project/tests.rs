use std::io::Cursor;

use tempfile::TempDir;

use super::run;
use crate::args::{ExportArgs, ExportTarget, OutputFormat, ScriptSelectionArgs};
use crate::error::CliError;
use crate::i18n::{Messages, UiLocale};
use recite_import::ExportFamily;

fn partial_project() -> (TempDir, ExportArgs) {
    let dir = TempDir::new().expect("tempdir");
    let project = dir.path().join("mill");
    std::fs::create_dir_all(project.join("src")).expect("source folder");
    std::fs::write(project.join("recite.project.toml"), "format_version = 1\n").expect("manifest");
    std::fs::write(
        project.join("src/main.recite"),
        ":: mill.road default\n> @shut\n  The road is shut.\n-> END\n",
    )
    .expect("source");

    let output = dir.path().join("new project");
    let args = ExportArgs {
        selection: ScriptSelectionArgs {
            project_root: project,
            locale: None,
            scenes: Vec::new(),
            blocks: Vec::new(),
        },
        to: Some(ExportTarget::Yarn),
        output: Some(output),
        accept_partial: false,
        game: None,
        format: OutputFormat::Human,
        invocation_id: None,
    };
    (dir, args)
}

#[test]
fn declining_partial_export_leaves_the_destination_absent() {
    let (_dir, args) = partial_project();
    let output = args.output.as_ref().expect("output");
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    for answer in ["n\n", "\n", ""] {
        let mut input = Cursor::new(answer);
        let mut stderr = Vec::new();
        let result = run(
            &args,
            ExportTarget::Yarn,
            ExportFamily::Yarn,
            Some(&mut input),
            &mut stderr,
            &messages,
        );
        assert!(matches!(result, Err(CliError::Diagnostics)));
        let stderr = String::from_utf8(stderr).expect("report");
        assert!(
            stderr.contains("write the project anyway? [no]"),
            "{stderr}"
        );
        assert!(stderr.contains("--accept-partial"), "{stderr}");
        assert!(!output.exists());
    }
}

#[test]
fn guided_export_waits_for_a_fresh_destination_after_the_preview() {
    let (dir, mut args) = partial_project();
    args.to = None;
    let output = args.output.take().expect("output");
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    let guide = |answer: &str| {
        let mut stderr = Vec::new();
        run(
            &args,
            ExportTarget::Yarn,
            ExportFamily::Yarn,
            Some(&mut Cursor::new(answer)),
            &mut stderr,
            &messages,
        )
        .expect("guided export");
        String::from_utf8(stderr).expect("output")
    };
    for answer in ["n\n", "y\n"] {
        let shown = guide(answer);
        assert!(shown.contains("--to yarn --accept-partial"), "{shown}");
        assert!(!output.exists());
    }
    let shown = guide(&format!(
        "y\n{}\n{}\n",
        dir.path().display(),
        output.display()
    ));
    assert!(shown.contains("already exists"), "{shown}");
    assert!(output.join("main.yarn").is_file(), "{shown}");
}
