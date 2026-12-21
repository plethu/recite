use super::*;

#[test]
fn the_rest_of_the_manifest_is_left_as_written() -> Result<(), FileError> {
    let manifest = "# Ours\nformat_version = 1\n\n[[scenes]]\nid = \"a\" # first\n";
    let named = compare_with(manifest, "v1")?;
    assert_eq!(named, format!("{manifest}\n[saves]\nbaseline = \"v1\"\n"));
    assert_eq!(added(manifest, &named), "[saves]\nbaseline = \"v1\"");
    let renamed = compare_with(&named, "v2")?;
    assert_eq!(renamed, named.replace("v1", "v2"));
    assert_eq!(added(&named, &renamed), "baseline = \"v2\"");
    Ok(())
}
