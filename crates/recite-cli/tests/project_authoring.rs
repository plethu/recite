#![cfg(test)]

use tempfile::TempDir;

use crate::support;
use support::*;

#[test]
fn validate_project_reports_discovered_source_diagnostics_with_project_key() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        "dialogue/malformed.recite",
        ":: start\n:if broken(\n  prose without a statement header\n",
    );

    let output = run(recite().args(["project", "validate"]).arg(temp.path()));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("[RECITE_PARSE013]");
    output.assert_stderr_contains("--> dialogue/malformed.recite:2:12");
    output.assert_stderr_contains("[RECITE_PARSE001]");
    output.assert_stderr_contains("--> dialogue/malformed.recite:3:3");
}

#[test]
fn validate_project_reports_deterministic_cross_file_diagnostics() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  Start.\n",
            "-> target.recite::missing\n",
        ),
    );
    write_recite(temp.path(), "dialogue/target.recite", ":: known\n");

    let first = run(recite().args(["project", "validate"]).arg(temp.path()));
    let second = run(recite().args(["project", "validate"]).arg(temp.path()));
    assert_diagnostic_failure(&first);
    assert_eq!(stderr(&first), stderr(&second));
    first.assert_stderr_contains("[RECITE_VALIDATE007]");
    first.assert_stderr_contains("--> dialogue/start.recite:4:1");
    first.assert_stderr_contains(
        "[RECITE_VALIDATE007]: unknown block reference `target.recite::missing`",
    );
}

#[test]
fn validate_project_stops_project_checks_after_non_utf8_source_discovery() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  Start.\n",
            "-> target.recite::missing\n",
        ),
    );
    let unreadable = temp.path().join("dialogue/target.recite");
    std::fs::write(&unreadable, [0xff, 0xfe]).expect("non-UTF-8 source");
    let unreadable = std::fs::canonicalize(unreadable).expect("canonical source path");

    let output = run(recite().args(["project", "validate"]).arg(temp.path()));
    assert_diagnostic_failure(&output);
    let stderr = stderr(&output);
    assert!(stderr.contains("error[RECITE_CONFIG115]"), "{stderr}");
    assert!(
        stderr.contains(&format!("{}:1:1", unreadable.display())),
        "{stderr}"
    );
    let message = format!(
        "{} isn't saved as UTF-8. Reopen it with its original encoding, then save it as UTF-8.",
        unreadable.display()
    );
    assert_eq!(stderr.matches(&message).count(), 1, "{stderr}");
    assert!(
        !stderr.contains("RECITE_VALIDATE007"),
        "partial discovery must not run project-wide reference checks: {stderr}"
    );
}

#[test]
fn validate_project_keeps_readable_parse_diagnostics_with_non_utf8_discovery() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        "dialogue/malformed.recite",
        ":: start\n:if broken(\n  prose without a statement header\n",
    );
    let unreadable = temp.path().join("dialogue/unreadable.recite");
    std::fs::write(&unreadable, [0xff, 0xfe]).expect("non-UTF-8 source");
    let unreadable = std::fs::canonicalize(unreadable).expect("canonical source path");

    let output = run(recite().args(["project", "validate"]).arg(temp.path()));
    assert_diagnostic_failure(&output);
    let stderr = stderr(&output);
    assert!(
        (stderr.contains("[RECITE_PARSE013]")
            && stderr.contains("--> dialogue/malformed.recite:2:12")),
        "{stderr}"
    );
    assert!(
        (stderr.contains("[RECITE_PARSE001]")
            && stderr.contains("--> dialogue/malformed.recite:3:3")),
        "{stderr}"
    );
    assert!(
        stderr.contains("[RECITE_CONFIG115]")
            && stderr.contains(&format!("--> {}:1:1", unreadable.display())),
        "{stderr}"
    );
}

#[test]
fn validate_project_ignores_malformed_excluded_source() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "[discovery]\nexcludes = [\"excluded/**\"]\n");
    write_recite(
        temp.path(),
        "included.recite",
        ":: start default\n> @ffee6p8\n  Included.\n",
    );
    write_recite(
        temp.path(),
        "excluded/malformed.recite",
        ":: start\n:if broken(\n  malformed\n",
    );

    recite()
        .args(["project", "validate"])
        .arg(temp.path())
        .assert_success()
        .assert_stderr("ok  project, no diagnostics\n");
}

#[test]
fn check_fresh_does_not_emit_discovered_source_diagnostics() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        "dialogue/malformed.recite",
        ":: start\n:if broken(\n  malformed\n",
    );

    let validate = run(recite().args(["project", "validate"]).arg(temp.path()));
    assert_diagnostic_failure(&validate);
    validate.assert_stderr_contains("[RECITE_PARSE013]");
    validate.assert_stderr_contains("--> dialogue/malformed.recite:2:12");

    recite()
        .args(["project", "validate", "--fresh"])
        .arg(temp.path())
        .assert_success()
        .assert_stderr("ok  project, no diagnostics\n");
}

#[test]
fn directory_inputs_skip_manifest_excluded_sources_but_not_named_ones() {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(
        temp.path(),
        "[discovery]\nsource_roots = [\"dialogue\"]\nexcludes = [\"dialogue/drafts\"]\n",
    );
    write_recite(
        temp.path(),
        "dialogue/included.recite",
        ":: start default\n> @ffee6p8\n  Included.\n",
    );
    let draft = write_recite(
        temp.path(),
        "dialogue/drafts/broken.recite",
        ":: draft\n>\n  Missing id.\n",
    );

    recite()
        .arg("validate")
        .arg(temp.path().join("dialogue"))
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");
    let output = run(recite().arg("validate").arg(&draft));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_ID001");

    // A link inside an excluded directory is skipped even when its target is kept.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(
            temp.path().join("dialogue/included.recite"),
            temp.path().join("dialogue/drafts/linked.recite"),
        )
        .expect("source symlink");
        recite()
            .arg("validate")
            .arg(temp.path().join("dialogue"))
            .assert_success()
            .assert_stderr("ok  1 file, no diagnostics\n");
    }

    // Source roots scope discovery, not a directory the author names.
    write_recite(
        temp.path(),
        "tools/fixture.recite",
        ":: fixture\n> @a7kq3m9\n  Fixture.\n",
    );
    recite()
        .arg("validate")
        .arg(temp.path().join("tools"))
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");
}
