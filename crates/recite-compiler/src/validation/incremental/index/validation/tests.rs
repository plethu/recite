use super::{MAX_CONTEXT_PASSAGES, MAX_VALIDATED_PASSAGES};
use crate::authoring::{AuthoringKernel, AuthoringRequest, SavedDocument};
use recite_core::{DocumentKey, StableIdGenerator, StatementHeader};
use std::fmt::Write as _;

#[test]
fn independent_large_files_do_not_materialize_one_project_sized_context() {
    let mut ids = StableIdGenerator::seeded(0);
    let files = (0..17).map(|file| {
        let mut text = format!(
            ":: scene_{file}{}\n",
            if file == 0 { " default" } else { "" }
        );
        for _ in 0..1000 {
            let _ = write!(
                text,
                "{}\n  Hello.\n",
                StatementHeader::line().id(&ids.next_id())
            );
        }
        SavedDocument::new(
            DocumentKey::new(format!("scene-{file}.recite")).unwrap(),
            text,
        )
    });
    MAX_VALIDATED_PASSAGES.with(|count| count.set(0));
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            kernel.snapshot().generation(),
            files,
            [],
        ))
        .unwrap();
    assert!(
        kernel
            .snapshot()
            .documents()
            .iter()
            .all(|document| document.diagnostics().is_empty())
    );
    let largest = MAX_VALIDATED_PASSAGES.with(std::cell::Cell::get);
    assert!(largest > 0 && largest <= MAX_CONTEXT_PASSAGES);
}

#[test]
fn oversized_shared_provider_is_validated_once_with_bounded_dependent_work() {
    use super::VALIDATED_BATCHES;
    const PASSAGES: usize = 4_096;
    let mut ids = StableIdGenerator::seeded(0);
    let mut provider = String::from(":: provider default\n");
    for _ in 0..PASSAGES {
        let _ = write!(
            provider,
            "{}\n  Provider prose.\n",
            StatementHeader::line().id(&ids.next_id())
        );
    }
    let users = (0..128).map(|_| ids.next_id()).collect::<Vec<_>>();
    provider.push_str("-> END\n");
    let mut kernel = AuthoringKernel::new();
    for header in ["provider", "renamed", "provider"] {
        let mut files = vec![SavedDocument::new(
            DocumentKey::new("provider.recite").unwrap(),
            provider.replacen(":: provider", &format!(":: {header}"), 1),
        )];
        for (n, id) in users.iter().enumerate() {
            files.push(SavedDocument::new(
                DocumentKey::new(format!("user-{n:03}.recite")).unwrap(),
                format!(
                    ":: user_{n}\n{}\n  User prose.\n-> provider.recite::provider\n",
                    StatementHeader::line().id(id)
                ),
            ));
        }
        let lowered = files
            .iter()
            .map(|file| {
                recite_parser::lower_source_file(file.key().as_str(), file.text()).source_file
            })
            .collect::<Vec<_>>();
        let expected = crate::validation::validate_source_files(&lowered).diagnostics;
        VALIDATED_BATCHES.with(|count| count.set(0));
        MAX_VALIDATED_PASSAGES.with(|count| count.set(0));
        kernel
            .apply(AuthoringRequest::new(
                kernel.snapshot().generation(),
                files,
                [],
            ))
            .unwrap();
        let actual = kernel
            .snapshot()
            .diagnostics()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        assert_eq!(VALIDATED_BATCHES.with(std::cell::Cell::get), 1);
        let largest = MAX_VALIDATED_PASSAGES.with(std::cell::Cell::get);
        assert!((PASSAGES..=PASSAGES + MAX_CONTEXT_PASSAGES).contains(&largest));
    }
    let saved = kernel
        .snapshot()
        .documents()
        .iter()
        .filter(|file| file.key().as_str() != "provider.recite")
        .map(|file| SavedDocument::new(file.key().clone(), file.source_text()))
        .collect::<Vec<_>>();
    VALIDATED_BATCHES.with(|count| count.set(0));
    kernel
        .apply(AuthoringRequest::new(
            kernel.snapshot().generation(),
            saved,
            [],
        ))
        .unwrap();
    assert_eq!(VALIDATED_BATCHES.with(std::cell::Cell::get), 1);
    let remaining = kernel
        .snapshot()
        .documents()
        .iter()
        .map(|file| {
            recite_parser::lower_source_file(file.key().as_str(), file.source_text()).source_file
        })
        .collect::<Vec<_>>();
    assert_eq!(
        kernel
            .snapshot()
            .diagnostics()
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        crate::validation::validate_source_files(&remaining).diagnostics
    );
}

#[test]
fn opening_one_more_document_beside_many_namesakes_gathers_each_shared_symbol_once() {
    use super::GATHERED_MEMBERS;
    // An editor restoring a session opens many small standalone documents that all
    // define the same default block, so every one collides with every other.
    const OPEN: usize = 200;
    let document = |n: usize| {
        crate::authoring::OpenDocument::new(
            DocumentKey::new(format!("untitled-{n:03}.recite")).unwrap(),
            crate::authoring::DocumentVersion::new(1),
            ":: start default\n-> END\n".to_owned(),
        )
    };
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply_with_incomplete_project(AuthoringRequest::new(
            kernel.snapshot().generation(),
            [],
            (0..OPEN).map(document),
        ))
        .unwrap();
    GATHERED_MEMBERS.with(|count| count.set(0));
    kernel
        .apply_with_incomplete_project(AuthoringRequest::new(
            kernel.snapshot().generation(),
            [],
            (0..=OPEN).map(document),
        ))
        .unwrap();
    // Each document's definitions are gathered for a handful of shared symbols, not once
    // for every namesake: 602 for 201 documents when measured, against 40,401 before.
    let gathered = GATHERED_MEMBERS.with(std::cell::Cell::get);
    assert!(
        gathered <= 3 * (OPEN + 1),
        "{gathered} definitions gathered for {} documents",
        OPEN + 1
    );

    // Incremental revalidation agrees with analysing all of them from scratch.
    let mut fresh = AuthoringKernel::new();
    fresh
        .apply_with_incomplete_project(AuthoringRequest::new(
            fresh.snapshot().generation(),
            [],
            (0..=OPEN).map(document),
        ))
        .unwrap();
    assert_eq!(kernel.snapshot().documents().len(), OPEN + 1);
    assert_eq!(
        kernel
            .snapshot()
            .diagnostics()
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        fresh
            .snapshot()
            .diagnostics()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    );
}
