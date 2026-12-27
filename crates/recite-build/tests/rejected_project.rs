use recite_build::ProjectBuildRequest;

use super::support;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The codes a build is rejected with when one source isn't text and another is malformed.
fn rejected(
    break_schema: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
) -> Result<Vec<String>> {
    let (directory, _) = support::project(true, 1)?;
    std::fs::write(directory.path().join("dialogue/bytes.recite"), [0xff])?;
    break_schema(&directory.path().join("schema.json"))?;
    std::fs::write(
        directory.path().join("dialogue/other.recite"),
        ":: other\n:if broken(\n",
    )?;
    let preparation = ProjectBuildRequest::prepare(directory.path())?;
    assert!(!preparation.is_ready());
    let mut codes: Vec<_> = preparation
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str().to_owned())
        .collect();
    codes.sort();
    Ok(codes)
}

#[test]
fn unreadable_sources_and_an_invalid_schema_are_reported_together() -> Result {
    let codes = rejected(|schema| std::fs::write(schema, "{"))?;
    assert_eq!(
        codes,
        ["RECITE_CONFIG115", "RECITE_PARSE013", "RECITE_SCHEMA001"]
    );
    Ok(())
}

#[test]
fn a_missing_schema_does_not_hide_unreadable_sources() -> Result {
    let codes = rejected(|schema| std::fs::remove_file(schema))?;
    assert_eq!(codes, ["RECITE_CONFIG115", "RECITE_PARSE013"]);
    Ok(())
}
