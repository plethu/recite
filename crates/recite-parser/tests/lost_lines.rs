//! Lines the nesting rules can't place are reported, never dropped without a word.

use recite_core::ast::Statement;
use recite_parser::lower_source_file;

fn codes(source: &str) -> Vec<String> {
    lower_source_file("scene.recite", source)
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str().to_owned())
        .collect()
}

#[test]
fn a_badly_indented_line_after_a_nested_statement_is_reported() {
    let source = concat!(
        ":: start default\n",
        "> @a\n",
        "  Hello.\n",
        "  ? @c1\n",
        "    Yes.\n",
        "    -> END\n",
        " ? @c2\n",
        "   No.\n",
        "   -> END\n",
    );
    // Each line off the body's indentation is reported, as in any other body.
    assert_eq!(codes(source), ["RECITE_PARSE007"; 3]);
}

#[test]
fn prose_under_a_deeper_first_comment_is_reported() {
    let source = ":: start default\n> @x\n    # note\n  Hello.\n-> END\n";
    assert_eq!(codes(source), ["RECITE_PARSE007"]);
}

#[test]
fn stray_prose_in_a_block_body_is_reported() {
    let source = ":: a default\n  > @x\n    Hi.\n  Stray.\n  -> END\n";
    assert_eq!(codes(source), ["RECITE_PARSE001"]);
}

#[test]
fn a_block_header_inside_a_body_starts_a_block() {
    let source = ":: a default\n> @x\n  Hi.\n  :: b\n  -> END\n";
    let lowered = lower_source_file("scene.recite", source);
    assert_eq!(lowered.diagnostics, []);
    let blocks: Vec<&str> = lowered
        .source_file
        .blocks
        .iter()
        .map(|block| block.id.as_str())
        .collect();
    assert_eq!(blocks, ["a", "b"]);
    assert!(matches!(
        lowered.source_file.blocks[1].statements.as_slice(),
        [Statement::Divert(_)]
    ));
}
