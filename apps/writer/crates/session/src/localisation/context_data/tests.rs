use super::*;
use std::fmt::Write as _;

#[test]
fn wording_variants_do_not_become_duplicate_nearby_source_passages() {
    let mut source = String::new();
    for (context, text) in [
        ("ffee6p8", "Before"),
        ("rthh7ab", "Current"),
        ("rthh7ab&formal", "Current"),
        ("bqyvpqq", "After"),
        ("bqyvpqq&formal", "After"),
    ] {
        let _ = write!(
            source,
            "#. file: scene.recite\n#. block: start\nmsgctxt \"{context}\"\nmsgid \"{text}\"\nmsgstr \"\"\n\n"
        );
    }
    let document = PoDocument::parse(source).unwrap();
    let nearby = Nearby::new(&document);
    for context in ["rthh7ab", "rthh7ab&formal"] {
        let entry = document
            .entries()
            .iter()
            .find(|entry| entry.context() == Some(context))
            .unwrap();
        let texts: Vec<_> = nearby
            .lines_for(entry)
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert_eq!(texts, ["Before", "After"]);
    }
}
