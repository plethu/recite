//! Moving dialogue typed on a header into the statement's body.

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, SavedDocument, SnapshotGeneration,
    SourceRange,
};
use recite_core::Indent;

use super::{apply_plan, key, position, saved_sources};

#[test]
fn header_prose_plan_moves_the_words_into_the_body() {
    let source = concat!(
        ":: station\n",
        "> mood=tired The clerk looks up. @a2\n",
        "  ? Ask about the train. @c1\n",
        "    -> END\n",
    );
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    let snapshot = kernel.snapshot();
    let line = snapshot
        .plan_move_header_prose_in_range(
            &key("main.recite"),
            SourceRange::point(position(2, 1)),
            Indent::default(),
        )
        .expect("the line header's prose is planable");
    assert!(matches!(
        line.operation(),
        recite_compiler::authoring::AuthoringEditOperation::MoveHeaderProse { line: 2, .. }
    ));
    let applied = apply_plan(&line, &saved_sources(&[("main.recite", source)]));
    let rewritten = applied.get(&key("main.recite")).expect("rewritten source");
    assert_eq!(
        rewritten,
        concat!(
            ":: station\n",
            "> mood=tired @a2\n",
            "  The clerk looks up.\n",
            "  ? Ask about the train. @c1\n",
            "    -> END\n",
        )
    );

    let choice = snapshot
        .plan_move_header_prose_in_range(
            &key("main.recite"),
            SourceRange::point(position(3, 5)),
            Indent::default(),
        )
        .expect("the choice header's prose is planable");
    let applied = apply_plan(&choice, &saved_sources(&[("main.recite", source)]));
    let rewritten = applied.get(&key("main.recite")).expect("rewritten source");
    assert!(rewritten.contains("  ? @c1\n    Ask about the train.\n    -> END\n"));

    assert!(
        snapshot
            .plan_move_header_prose_in_range(
                &key("main.recite"),
                SourceRange::point(position(1, 1)),
                Indent::default(),
            )
            .is_err(),
        "a range without the diagnostic plans nothing"
    );
}

#[test]
fn header_prose_takes_the_project_indent_only_when_the_statement_has_no_body() {
    let source = ":: station\n> The clerk looks up. @a2\n? Ask about it. @c1\n    -> END\n";
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    let snapshot = kernel.snapshot();
    let moved = |line| {
        let plan = snapshot
            .plan_move_header_prose_in_range(
                &key("main.recite"),
                SourceRange::point(position(line, 1)),
                Indent::Tab,
            )
            .expect("planable");
        apply_plan(&plan, &saved_sources(&[("main.recite", source)]))
            .remove(&key("main.recite"))
            .expect("rewritten source")
    };
    assert!(moved(2).contains("> @a2\n\tThe clerk looks up.\n? Ask about it. @c1\n"));
    assert!(moved(3).contains("? @c1\n    Ask about it.\n    -> END\n"));
}

#[test]
fn header_prose_plan_keeps_whitespace_the_parser_reads_as_part_of_a_value() {
    let source = ":: station\n> mood=tired\u{a0} The clerk looks up. @a2\n-> END\n";
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    let plan = kernel
        .snapshot()
        .plan_move_header_prose_in_range(
            &key("main.recite"),
            SourceRange::point(position(2, 1)),
            Indent::default(),
        )
        .expect("the line header's prose is planable");
    let applied = apply_plan(&plan, &saved_sources(&[("main.recite", source)]));
    assert_eq!(
        applied.get(&key("main.recite")).map(String::as_str),
        Some(":: station\n> mood=tired\u{a0} @a2\n  The clerk looks up.\n-> END\n")
    );
}

#[test]
fn header_prose_is_found_only_where_a_range_touches_it() {
    let source = ":: station\n> mood=tired The clerk looks up. @a2\n-> END\n";
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    let snapshot = kernel.snapshot();
    let control = CancellationToken::new();
    let query = snapshot.query(&control);
    let found = |line| {
        query.has_header_prose_in_range(&key("main.recite"), SourceRange::point(position(line, 1)))
    };
    assert!(found(2));
    assert!(!found(1));
    assert!(!found(3));
    assert!(
        !query.has_header_prose_in_range(&key("other.recite"), SourceRange::point(position(2, 1)))
    );
}
