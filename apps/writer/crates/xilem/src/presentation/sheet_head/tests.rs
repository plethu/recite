use super::*;

#[test]
fn a_caption_s_separators_break_only_before_their_dot() {
    let caption = "New entries: 43 · Changed source entries: 1 · Removed entries: 0";
    let bound = bind_separators(caption);
    // The only break left at a separator is the space before its dot.
    assert_eq!(
        bound,
        "New entries: 43 ·\u{a0}Changed source entries: 1 ·\u{a0}Removed entries: 0"
    );
    assert!(!bound.contains("· "));
    // The words read the same.
    assert_eq!(bound.replace('\u{a0}', " "), caption);
    assert_eq!(
        bind_separators("Coverage of one scene"),
        "Coverage of one scene"
    );
}
