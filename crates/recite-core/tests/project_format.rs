//! `[format] indent` in `recite.project.toml`.

use recite_core::Indent;
use recite_core::project::ProjectManifest;

fn indent(manifest: &str) -> Result<Indent, String> {
    let report = ProjectManifest::load_str("recite.project.toml", manifest);
    report.manifest.map_or_else(
        || Err(report.diagnostics[0].message.clone()),
        |manifest| Ok(manifest.format.indent),
    )
}

#[test]
fn indent_is_two_spaces_four_spaces_or_a_tab() {
    assert_eq!(indent(""), Ok(Indent::TwoSpaces));
    assert_eq!(indent("[format]\n"), Ok(Indent::TwoSpaces));
    assert_eq!(indent("[format]\nindent = 2\n"), Ok(Indent::TwoSpaces));
    assert_eq!(indent("[format]\nindent = 4\n"), Ok(Indent::FourSpaces));
    assert_eq!(indent("[format]\nindent = \"tab\"\n"), Ok(Indent::Tab));
    assert_eq!(Indent::Tab.levels(2), "\t\t");
}

#[test]
fn any_other_indent_names_the_values_it_accepts() {
    for value in ["3", "\"tabs\"", "true"] {
        let message = indent(&format!("[format]\nindent = {value}\n")).expect_err(value);
        assert!(message.contains("2, 4 or \"tab\""), "{value}: {message}");
    }
}
