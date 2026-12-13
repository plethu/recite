use super::*;

#[test]
fn extensions_name_the_format_unless_they_disagree() {
    let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
    assert_eq!(
        Family::resolve(None, &paths(&["a.yarn", "b/C.YARN"])),
        Ok(Family::Yarn)
    );
    assert_eq!(Family::resolve(None, &paths(&["a.tw"])), Ok(Family::Twee));
    assert_eq!(
        Family::resolve(Some(Family::Ink), &paths(&["story.txt"])),
        Ok(Family::Ink)
    );
    assert_eq!(
        Family::resolve(None, &paths(&["story.txt"])),
        Err(ImportInputError::FormatUnknown {
            path: PathBuf::from("story.txt")
        })
    );
    assert_eq!(
        Family::resolve(None, &paths(&["a.ink", "b.yarn"])),
        Err(ImportInputError::FormatsMixed {
            first: PathBuf::from("a.ink"),
            second: PathBuf::from("b.yarn"),
        })
    );
}
