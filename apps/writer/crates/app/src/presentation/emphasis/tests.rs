use super::*;

#[test]
fn search_emphasis_keeps_unicode_expansions_whole_and_marks_each_term() {
    let text = "İstanbul café 🚋 café";
    let found = ranges(text, "i CAFÉ 🚋");
    assert_eq!(
        found
            .iter()
            .map(|range| &text[range.clone()])
            .collect::<Vec<_>>(),
        ["İ", "café", "🚋", "café"]
    );
    let found = ranges(text, "");
    assert!(found.is_empty(), "{found:?}");
    let overlapping = ranges("courier", "cour courier");
    assert_eq!(overlapping.len(), 1);
    assert_eq!(overlapping[0], 0..7);
}

#[test]
fn a_row_opens_near_its_match_at_a_word_boundary() {
    let text = "… take a number. If you're here about the smoke, take a bucket.";
    assert_eq!(
        from_match(text, "smoke", 12),
        "… about the smoke, take a bucket."
    );
    // A match near the start, or none, leaves the text whole.
    assert_eq!(from_match("Cut the chain.", "chain", 12), "Cut the chain.");
    assert_eq!(from_match("Cut the chain.", "gate", 12), "Cut the chain.");
    // Multi-byte text before the match cuts on character boundaries.
    let text = "Café au lait près du quai, où le brouillard attend la barque.";
    let opened = from_match(text, "barque", 12);
    assert!(
        opened.starts_with("… ") && opened.ends_with("la barque."),
        "{opened}"
    );
}

#[test]
fn a_row_opens_near_its_first_mark_and_keeps_every_mark_on_its_word() {
    let text = "… take a number. If you're here about the smoke, take a bucket.";
    let marks = |words: &[&str]| -> Vec<Range<usize>> {
        words
            .iter()
            .map(|word| {
                let start = text.find(word).unwrap();
                start..start + word.len()
            })
            .collect()
    };
    let (shown, kept) = from_marks(text, &marks(&["smoke", "bucket"]), 12);
    assert_eq!(shown, "… about the smoke, take a bucket.");
    assert_eq!(
        kept.iter()
            .map(|mark| &shown[mark.clone()])
            .collect::<Vec<_>>(),
        ["smoke", "bucket"]
    );
    assert_eq!(from_marks(text, &[], 12), (text.to_owned(), Vec::new()));
}
