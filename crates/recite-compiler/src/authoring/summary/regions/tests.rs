use super::super::AuthoringSummary;
use std::fmt::Write as _;
use std::sync::Arc;

fn summary(source: &str) -> Arc<AuthoringSummary> {
    let lowered = recite_parser::parse("a.recite", source).lower_source_file();
    Arc::new(AuthoringSummary::from_source_file(
        &lowered.source_file,
        None,
    ))
}

#[test]
fn end_badge_changes_keep_the_previous_summary_and_share_unchanged_block_data() {
    let source: String = (0..400).fold(String::new(), |mut out, index| {
        let _ = write!(out, ":: beat_{index}\n-> END\n");
        out
    });
    let previous = summary(&source);
    let mut changed = previous.as_ref().clone();
    let blocks = Arc::make_mut(&mut changed.blocks);
    Arc::make_mut(&mut blocks[399].data).has_end_destination = false;
    let joined =
        AuthoringSummary::join_regions(&[(&changed, &changed.region_ranges())], Some(&previous));
    assert!(previous.blocks[399].has_end_destination());
    assert!(!joined.blocks[399].has_end_destination());
    assert_eq!(joined.as_ref(), &changed);
    for (old, new) in previous.blocks[..399].iter().zip(&joined.blocks[..399]) {
        assert!(Arc::ptr_eq(&old.data, &new.data));
        assert_eq!(old.span(), new.span());
    }
}

#[test]
fn reference_changes_share_all_unchanged_record_families() {
    let source = ":: a default\n> @ffee6p8\n  One.\n-> b\n:: b\n> @rthh7ab\n  Two.\n-> END\n";
    let previous = summary(source);
    let original = previous.as_ref().clone();
    let reference_edit = summary(&source.replace("-> b", "-> a"));
    let joined = AuthoringSummary::join_regions(
        &[(&reference_edit, &reference_edit.region_ranges())],
        Some(&previous),
    );
    assert_eq!(joined, reference_edit);
    assert!(!Arc::ptr_eq(&joined, &previous));
    assert!(Arc::ptr_eq(&joined.stable_ids, &previous.stable_ids));
    assert!(Arc::ptr_eq(&joined.blocks, &previous.blocks));
    assert!(Arc::ptr_eq(&joined.metadata, &previous.metadata));
    assert!(Arc::ptr_eq(
        &joined.condition_functions,
        &previous.condition_functions
    ));
    assert!(Arc::ptr_eq(
        &joined.effect_functions,
        &previous.effect_functions
    ));
    assert!(!Arc::ptr_eq(
        &joined.block_references,
        &previous.block_references
    ));
    for edited in [
        source.replace("ffee6p8", "bqyvpqq"),
        source.replace("> @ffee6p8", "? @ffee6p8"),
        source.replace("One.", "One.\n  More."),
        source.replace(":: b", ":: c"),
        source.replace("> @rthh7ab", "> speaker=rhea @rthh7ab"),
    ] {
        let fresh = summary(&edited);
        let joined =
            AuthoringSummary::join_regions(&[(&fresh, &fresh.region_ranges())], Some(&previous));
        assert_eq!(joined, fresh);
        assert!(!Arc::ptr_eq(&joined.stable_ids, &previous.stable_ids));
        assert_eq!(previous.as_ref(), &original);
    }
}

#[test]
fn changing_one_family_preserves_the_others_and_relocation_separates_every_span_owner() {
    let source = ":: a default tag=old tags=[one,two]\n> @ffee6p8\n  One.\n:if condition()\n  ! immediate effect()\n-> missing\n";
    let previous = summary(source);
    assert!(!previous.metadata.is_empty());
    assert!(
        previous
            .metadata
            .iter()
            .any(|item| !item.value_element_spans.is_empty())
    );
    assert!(!previous.condition_functions.is_empty());
    assert!(!previous.effect_functions.is_empty());
    for (from, to, metadata, condition, effect) in [
        ("tag=old", "tag=new", true, false, false),
        ("condition()", "renamed()", false, true, false),
        ("effect()", "renamed()", false, false, true),
    ] {
        let fresh = summary(&source.replace(from, to));
        let joined =
            AuthoringSummary::join_regions(&[(&fresh, &fresh.region_ranges())], Some(&previous));
        assert_eq!(joined, fresh);
        assert_eq!(Arc::ptr_eq(&joined.metadata, &previous.metadata), !metadata);
        assert_eq!(
            Arc::ptr_eq(&joined.condition_functions, &previous.condition_functions),
            !condition
        );
        assert_eq!(
            Arc::ptr_eq(&joined.effect_functions, &previous.effect_functions),
            !effect
        );
        assert!(Arc::ptr_eq(&joined.blocks, &previous.blocks));
        assert!(Arc::ptr_eq(&joined.stable_ids, &previous.stable_ids));
        assert!(Arc::ptr_eq(
            &joined.block_references,
            &previous.block_references
        ));
    }
    let original = previous.as_ref().clone();
    let mut relocated = original.clone();
    let ranges = relocated.region_ranges();
    relocated.relocate_region(&ranges, |span| {
        span.start =
            recite_core::SourcePosition::new(span.start.line() + 1, span.start.column()).unwrap();
        span.end = span
            .end
            .map(|end| recite_core::SourcePosition::new(end.line() + 1, end.column()).unwrap());
    });
    assert_eq!(&relocated, summary(&format!("\n{source}")).as_ref());
    assert_eq!(previous.as_ref(), &original);
    assert!(!Arc::ptr_eq(&relocated.blocks, &previous.blocks));
    assert!(!Arc::ptr_eq(
        &relocated.block_references,
        &previous.block_references
    ));
    assert!(!Arc::ptr_eq(&relocated.metadata, &previous.metadata));
    assert!(!Arc::ptr_eq(
        &relocated.condition_functions,
        &previous.condition_functions
    ));
    assert!(!Arc::ptr_eq(
        &relocated.effect_functions,
        &previous.effect_functions
    ));
}

#[test]
fn relocation_of_a_shared_summary_preserves_old_coordinates() {
    let previous = summary(":: a default\n> @ffee6p8\n  One.\n-> END\n");
    let original = previous.as_ref().clone();
    let mut relocated = previous.as_ref().clone();
    let ranges = relocated.region_ranges();
    relocated.relocate_region(&ranges, |span| {
        span.start =
            recite_core::SourcePosition::new(span.start.line() + 1, span.start.column()).unwrap();
        span.end = span
            .end
            .map(|end| recite_core::SourcePosition::new(end.line() + 1, end.column()).unwrap());
    });
    assert_eq!(previous.as_ref(), &original);
    assert!(!Arc::ptr_eq(&relocated.stable_ids, &previous.stable_ids));
    assert_eq!(
        relocated.stable_ids[0].span.start.line(),
        original.stable_ids[0].span.start.line() + 1
    );
}
