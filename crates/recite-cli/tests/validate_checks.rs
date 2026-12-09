#![cfg(test)]

use tempfile::TempDir;

use crate::support;
use support::*;

#[test]
fn validate_reports_diagnostics_and_success() {
    let temp = TempDir::new().expect("tempdir");
    let valid = write_recite(
        temp.path(),
        "valid.recite",
        ":: start default\n> @ffee6p8\n  Hello.\n-> END\n",
    );
    recite()
        .arg("validate")
        .arg(&valid)
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");

    let invalid = write_recite(
        temp.path(),
        "invalid.recite",
        ":: start default\n>\n  Missing id.\n",
    );
    let output = run(recite().arg("validate").arg(&invalid));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("error[RECITE_ID001]");
    output.assert_stderr_contains("invalid.recite:2:1");
}

#[test]
fn validate_preserves_structured_parser_help_in_cli_output() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "trailing-choice-if.recite",
        ":: tavern\n? if trust_gte(hazel, rhea, 3) @hcpcvvy\n  What's the news?\n",
    );

    let output = run(recite().arg("validate").arg(&source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_PARSE018");
    output.assert_stderr_contains(
        "help: Use Recite's supported `requires` availability clause instead.",
    );
}

#[test]
fn validate_renders_structured_compiler_related_diagnostics() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "duplicate.recite",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  First.\n",
            "> @ffee6p8\n",
            "  Second.\n",
        ),
    );

    let output = run(recite().arg("validate").arg(&source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_ID003");
    output.assert_stderr_contains(&format!(
        "= related: first localisable ID is here ({}:2:1)",
        source.display()
    ));
    output.assert_stderr_contains("help: rename one of the duplicate localisable IDs");
}

#[test]
fn operational_failures_keep_error_prefix() {
    let temp = TempDir::new().expect("tempdir");
    let output = run(recite().arg("validate").arg(temp.path()));

    output.assert_failure();
    output.assert_exit_code(1);
    output.assert_stderr("error: no .recite inputs found\n");
}

#[test]
fn validate_only_metadata_requires_a_schema() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "metadata.recite",
        ":: start default\n> @ffee6p8\n  Hello.\n-> END\n",
    );

    let output = run(recite()
        .args(["validate", "--only", "metadata"])
        .arg(source));
    output.assert_failure().assert_exit_code(1);
    output.assert_stderr_contains("--only metadata needs a schema");
}

#[test]
fn check_ids_reports_only_id_diagnostics() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "ids.recite",
        ":: start\n>\n  Missing id and missing default.\n> @Repeated\n  Uppercase IDs are malformed.\n> @rthh7ab\n  First.\n> @rthh7ab\n  Duplicate anchor.\n",
    );

    let output = run(recite().args(["id", "check"]).arg(&source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_ID001");
    output.assert_stderr_contains("RECITE_ID007");
    output.assert_stderr_contains("RECITE_ID003");
    output.assert_stderr_not_contains("RECITE_VALIDATE005");

    let unrelated = write_recite(
        temp.path(),
        "unrelated.recite",
        ":: start\n> @ffee6p8\n  IDs are present, but no default block.\n",
    );
    recite()
        .args(["id", "check"])
        .arg(unrelated)
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");
}

#[test]
fn check_markup_uses_schema_when_supplied_and_skips_schema_policy_without_one() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "markup.recite",
        ":: start default\n> @ffee6p8\n  [ghost]Hello[/ghost]\n-> END\n",
    );

    recite()
        .args(["validate", "--only", "markup"])
        .arg(&source)
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");

    let malformed = write_recite(
        temp.path(),
        "malformed.recite",
        ":: start default\n> @ffee6p8\n  Hello.\n    Mixed indent.\n",
    );
    let output = run(recite()
        .args(["validate", "--only", "markup"])
        .arg(malformed));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_PARSE007");

    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{"schema_version":1,"markup":{"em":{"requires_closing":true,"translatable":true,"allows_nesting":true}}}"#,
    );
    let output = run(recite()
        .args(["validate", "--only", "markup"])
        .arg("--schema")
        .arg(schema)
        .arg(source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_VALIDATE022");
}

#[test]
fn check_metadata_requires_schema_and_reports_schema_validation() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "metadata.recite",
        ":: start default\n> mood=\"angry\" @ffee6p8\n  Hello.\n-> END\n",
    );
    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{"schema_version":1,"metadata":{"mood":{"targets":["line"],"type":"string","repeatable":false}}}"#,
    );

    recite()
        .args(["validate", "--only", "metadata"])
        .arg("--schema")
        .arg(&schema)
        .arg(&source)
        .assert_success();

    let invalid_metadata = write_recite(
        temp.path(),
        "invalid-metadata.recite",
        ":: start default\n> unknown=flat @ffee6p8\n  Hello.\n-> END\n",
    );
    let output = run(recite()
        .args(["validate", "--only", "metadata"])
        .arg("--schema")
        .arg(&schema)
        .arg(invalid_metadata));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_VALIDATE026");

    let bad_schema = write_file(
        temp.path(),
        "bad-schema.json",
        r#"{"schema_version":"one"}"#,
    );
    let output = run(recite()
        .args(["validate", "--only", "metadata"])
        .arg("--schema")
        .arg(bad_schema)
        .arg(source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_SCHEMA001");
}

#[test]
fn check_metadata_reports_domain_diagnostics_without_unrelated_validation() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "metadata-domain.recite",
        ":: start\n> portrait=missing @ffee6p8\n  Hello.\n",
    );
    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{
  "schema_version": 1,
  "metadata_domains": {
    "portrait_values": {
      "kind": "flat",
      "values": ["flat"]
    }
  },
  "metadata": {
    "portrait": {
      "targets": ["line"],
      "type": "symbol",
      "domain": "portrait_values"
    }
  }
}"#,
    );

    let output = run(recite()
        .args(["validate", "--only", "metadata"])
        .arg("--schema")
        .arg(schema)
        .arg(source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_VALIDATE031");
    output.assert_stderr_not_contains("RECITE_VALIDATE005");
}

#[test]
fn check_metadata_reports_projection_schema_diagnostics_with_spans() {
    let temp = TempDir::new().expect("tempdir");
    let source = write_recite(
        temp.path(),
        "metadata.recite",
        ":: start default\n> @ffee6p8\n  Hello.\n-> END\n",
    );
    let schema = write_file(
        temp.path(),
        "projection-schema.json",
        r#"{
  "schema_version": 1,
  "metadata": {
    "skill": { "targets": ["line"], "type": "string" },
    "tag": { "targets": ["choice"], "type": "symbol" }
  },
  "projection_queries": {
    "actor_skill": {
      "params": [{ "name": "skill", "type": "string" }],
      "returns": "int"
    }
  },
  "presentation_projectors": {
    "choice_skill_prefix": {
      "candidates": { "kind": "metadata_key", "target": "choice", "key": "skill" },
      "inputs": [
        { "name": "skill", "source": { "kind": "candidate_metadata", "key": "skill" }, "type": "int" },
        { "name": "tags", "source": { "kind": "candidate_metadata", "key": "tag", "occurrence": "all" }, "type": "symbol" }
      ],
      "queries": {
        "current": { "function": "missing", "args": [{ "input": "skill" }] }
      },
      "outputs": {
        "prefix": {
          "target": "candidate",
          "kind": "badge",
          "slot": "prefix",
          "label": {
            "template_id": "skill_check_prefix",
            "source_text": "[{skill} {current}]",
            "args": {
              "skill": { "source": { "input": "skill" }, "type": "string" }
            }
          },
          "fields": {
            "current": { "source": { "kind": "query_result", "name": "current" }, "type": "int" }
          }
        }
      }
    }
  }
}"#,
    );

    let output = run(recite()
        .args(["validate", "--only", "metadata"])
        .arg("--schema")
        .arg(schema)
        .arg(source));
    assert_diagnostic_failure(&output);
    output.assert_stderr_contains("RECITE_SCHEMA001");
    output.assert_stderr_contains("projection-schema.json:15:");
    output.assert_stderr_contains("unknown projection query function 'missing'");
}

#[test]
fn watch_with_bad_ui_locale_falls_back_to_default() {
    let temp = TempDir::new().expect("tempdir");
    let bad_config = write_file(
        temp.path(),
        "config.toml",
        "[ui]\nlocale = \"not a locale\"\n",
    );

    let output = run(recite()
        .arg("watch")
        .arg(temp.path().join("nonexistent"))
        .env("RECITE_CONFIG", &bad_config));

    output.assert_failure();
    output.assert_stderr_contains("error:");
    output.assert_stderr_contains("does not exist");
}

#[test]
fn validate_directory_skips_excluded_folders_like_project_discovery() {
    let temp = TempDir::new().expect("tempdir");
    write_recite(
        temp.path(),
        "story/valid.recite",
        ":: start default\n> @ffee6p8\n  Hello.\n-> END\n",
    );
    let broken = ":: start default\n>\n  Missing id.\n";
    for excluded in [".hidden", "build", "node_modules", "target"] {
        write_recite(
            temp.path(),
            &format!("story/{excluded}/broken.recite"),
            broken,
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(temp.path().join("story"), temp.path().join("story/loop"))
            .expect("directory symlink");
    }

    recite()
        .arg("validate")
        .arg(temp.path().join("story"))
        .assert_success()
        .assert_stderr("ok  1 file, no diagnostics\n");
}
