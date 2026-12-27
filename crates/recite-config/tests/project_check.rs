use std::fs;

use recite_config::{DeclaredSchema, ProjectSchemaError, discover_project};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const OVERLAPPING_ROOTS: &str = "RECITE_CONFIG111";
const NON_UTF8_SOURCE: &str = "RECITE_CONFIG115";
const MISSING_PARTICIPANTS: &str = "RECITE_PROJECT005";
const SCHEMA_SYNTAX: &str = "RECITE_SCHEMA001";
const REFUSED_LATER: &str = "RECITE_VALIDATE061";

/// A project with one warning about its folders and, in `scenes`, whatever the test adds.
fn project(schema: Option<&str>, scenes: &str) -> Result<TempDir> {
    let directory = TempDir::new()?;
    fs::create_dir_all(directory.path().join("dialogue/act"))?;
    fs::write(directory.path().join("dialogue/start.recite"), ":: start\n")?;
    let mut declared = "";
    if let Some(schema) = schema {
        fs::write(directory.path().join("schema.json"), schema)?;
        declared = "[project]\nschema = \"schema.json\"\n";
    }
    fs::write(
        directory.path().join("recite.project.toml"),
        format!(
            "format_version = 1\n{declared}[discovery]\nsource_roots = [\"dialogue\", \"dialogue/act\"]\n{scenes}"
        ),
    )?;
    Ok(directory)
}

fn codes(diagnostics: &[recite_core::Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|found| found.code.as_str())
        .collect()
}

#[test]
fn a_check_returns_what_every_file_of_the_project_says() -> Result {
    let scene =
        "[[scenes]]\nid = \"a\"\nasset = \"a.recitec\"\nblock = \"start\"\nparticipants = []\n";
    let warned = r#"{"schema_version":1,"types":{"mood":{"kind":"enum","values":["1st"]}}}"#;

    let directory = project(Some(warned), "")?;
    let check = discover_project(directory.path())?.check()?;
    assert_eq!(
        codes(check.diagnostics()),
        [OVERLAPPING_ROOTS, REFUSED_LATER]
    );
    assert_eq!(
        check.schema_key().map(|key| key.as_str()),
        Some("schema.json")
    );
    let (schema, warnings) = check.into_result().map_err(|_| "only warnings")?;
    assert!(schema.is_some());
    assert_eq!(codes(&warnings), [OVERLAPPING_ROOTS, REFUSED_LATER]);

    let directory = project(Some(warned), scene)?;
    let refused = discover_project(directory.path())?.check()?.into_result();
    let expected = [OVERLAPPING_ROOTS, REFUSED_LATER, MISSING_PARTICIPANTS];
    assert_eq!(codes(&refused.err().ok_or("refused")?), expected);

    let directory = project(Some("{"), scene)?;
    fs::write(directory.path().join("dialogue/other.recite"), [0xff])?;
    let (schema, diagnostics) = discover_project(directory.path())?.check()?.into_parts();
    assert!(matches!(schema, DeclaredSchema::Invalid));
    let expected = [
        NON_UTF8_SOURCE,
        OVERLAPPING_ROOTS,
        SCHEMA_SYNTAX,
        MISSING_PARTICIPANTS,
    ];
    assert_eq!(codes(&diagnostics), expected);
    Ok(())
}

#[test]
fn a_missing_schema_is_an_error_and_no_schema_is_not() -> Result {
    let directory = project(None, "")?;
    let check = discover_project(directory.path())?.check()?;
    assert!(matches!(check.schema(), DeclaredSchema::Absent));

    let directory = project(Some("{}"), "")?;
    fs::remove_file(directory.path().join("schema.json"))?;
    let report = discover_project(directory.path())?;
    assert!(matches!(
        report.check(),
        Err(ProjectSchemaError::Read { .. })
    ));
    assert!(report.manifest().schema_if_valid().is_none());
    Ok(())
}
