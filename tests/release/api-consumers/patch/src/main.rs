use recite_core::ast::SourceFile;
use recite_parser::parse;

fn main() {
    let parsed = parse("start.recite", ":: start default\n-> END\n");
    assert!(parsed.diagnostics().is_empty());
    let lowered = parsed.lower_source_file();
    assert!(lowered.diagnostics.is_empty());
    let source: SourceFile = lowered.source_file;
    assert_eq!(source.blocks[0].id.as_str(), "start");
}
