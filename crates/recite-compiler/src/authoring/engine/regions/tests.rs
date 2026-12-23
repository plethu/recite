use std::cell::Cell;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::authoring::{
    AuthoringKernel, AuthoringRequest, Interrupted, SavedDocument, WorkControl,
};
use crate::validation::state::SchemaEvidence;
use recite_core::{DocumentKey, StableIdGenerator, StatementHeader};

fn request(kernel: &AuthoringKernel, source: &str) -> AuthoringRequest {
    AuthoringRequest::new(
        kernel.snapshot().generation(),
        [SavedDocument::new(
            DocumentKey::new("a.recite").unwrap(),
            source,
        )],
        [],
    )
}

#[test]
fn metadata_line_counts_exclude_only_the_synthetic_empty_line() {
    for (source, lines) in [
        ("", 0),
        ("\n", 1),
        ("\r", 1),
        ("\r\n", 1),
        ("a", 1),
        ("a\n", 1),
        ("a\rb", 2),
        ("a\r\nb\r\n", 2),
        ("\n\n", 2),
    ] {
        let mut kernel = AuthoringKernel::new();
        kernel.apply(request(&kernel, source)).unwrap();
        assert_eq!(
            kernel.snapshot().documents()[0].metadata().line_count(),
            lines,
            "{source:?}"
        );
    }
}

#[test]
fn relocation_shares_spanless_bindings_without_mutating_retained_snapshots() {
    let mut ids = StableIdGenerator::seeded(0);
    let mut source = String::from(":: a default\n-> b\n:: b\n");
    for index in 0..1_000 {
        let header = StatementHeader::line()
            .field("bind", format_args!("(name:string=$value_{index})"))
            .id(&ids.next_id());
        let _ = write!(source, "{header}\n  Hello {{name}}.\n");
    }
    let key = DocumentKey::new("a.recite").unwrap();
    let mut kernel = AuthoringKernel::new();
    kernel.apply(request(&kernel, &source)).unwrap();
    let before = kernel.snapshot().clone();
    let edited = format!("\n{source}");
    kernel.apply(request(&kernel, &edited)).unwrap();
    let old = before.document(&key).unwrap();
    let next = kernel.snapshot().document(&key).unwrap();
    assert_eq!(old.summary().interpolation_bindings().len(), 1_000);
    assert!(std::ptr::eq(
        old.summary().interpolation_bindings(),
        next.summary().interpolation_bindings()
    ));
    assert_eq!(old.source_text(), source);
    let mut cold = AuthoringKernel::new();
    cold.apply(request(&cold, &edited)).unwrap();
    assert_eq!(
        next.summary(),
        cold.snapshot().document(&key).unwrap().summary()
    );
    assert_eq!(
        next.diagnostics(),
        cold.snapshot().document(&key).unwrap().diagnostics()
    );
}

#[test]
fn invalid_cached_coordinates_fall_back_to_cold_analysis() {
    use super::EffectiveDocument;
    use crate::authoring::{CancellationToken, DocumentLayer};
    use std::sync::Arc;

    let key = DocumentKey::new("a.recite").unwrap();
    let text: Arc<str> = Arc::from(":: a default\n-> END\n:: b\n-> missing\n");
    let control = CancellationToken::new();
    let document = EffectiveDocument {
        key: &key,
        text: &text,
        layer: DocumentLayer::Saved,
        version: None,
    };
    let mut old = super::analyze(&document, None, SchemaEvidence::Absent, &control).unwrap();
    let ranges = old.summary.region_ranges();
    Arc::make_mut(&mut old.summary).relocate_region(&ranges, |span| {
        span.start = recite_core::SourcePosition::new(u32::MAX, 1).unwrap();
        span.end = None;
    });
    let edited: Arc<str> = Arc::from(format!("\n{text}"));
    let next = EffectiveDocument {
        text: &edited,
        ..document
    };
    let warm = super::analyze(&next, Some(&old), SchemaEvidence::Absent, &control).unwrap();
    let cold = super::analyze(&next, None, SchemaEvidence::Absent, &control).unwrap();
    assert_eq!(warm.summary, cold.summary);
    assert_eq!(warm.project_facts, cold.project_facts);
    assert_eq!(warm.parse_diagnostics, cold.parse_diagnostics);
    assert_eq!(warm.local_diagnostics, cold.local_diagnostics);
}

#[test]
fn typing_and_line_insertion_parse_only_the_changed_region() {
    let source = ":: a default\n> @ffee6p8\n  Hello.\n:: b\n> @rthh7ab\n  Later.\n:: c\n-> END\n";
    let mut kernel = AuthoringKernel::new();
    kernel.apply(request(&kernel, source)).unwrap();
    for replacement in ["New prose.", "New\n  paragraph.", "Hello."] {
        super::PARSED_REGIONS.with(|count| count.set(0));
        kernel
            .apply(request(&kernel, &source.replace("Hello.", replacement)))
            .unwrap();
        assert_eq!(super::PARSED_REGIONS.with(Cell::get), 1);
    }
    super::PARSED_REGIONS.with(|count| count.set(0));
    kernel
        .apply(request(
            &kernel,
            &source.replace("Hello.", "Hello.\nbroken"),
        ))
        .unwrap();
    assert_eq!(
        super::PARSED_REGIONS.with(Cell::get),
        3,
        "file-wide recovery changes require local revalidation"
    );
}

struct Budget(AtomicUsize);
impl WorkControl for Budget {
    fn checkpoint(&self) -> Result<(), Interrupted> {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(1)
            })
            .map(drop)
            .map_err(|_| Interrupted)
    }
}

#[test]
fn interrupted_region_candidates_leave_committed_analysis_unchanged() {
    let mut ids = StableIdGenerator::seeded(0);
    let source: String = (0..20).fold(String::new(), |mut out, n| {
        let _ = write!(
            out,
            ":: block{n}\n{}\n  Hello.\n",
            StatementHeader::line().id(&ids.next_id())
        );
        out
    });
    let mut kernel = AuthoringKernel::new();
    kernel.apply(request(&kernel, &source)).unwrap();
    let snapshot = kernel.snapshot().clone();
    let edited = source.replace("Hello.", "New\n  paragraph.");
    let mut completed = false;
    for allowance in 0..300 {
        let result = kernel.apply_with_control(
            request(&kernel, &edited),
            &Budget(AtomicUsize::new(allowance)),
        );
        if result.is_ok() {
            completed = true;
            break;
        }
        assert_eq!(kernel.snapshot().generation(), snapshot.generation());
        assert_eq!(kernel.snapshot().documents(), snapshot.documents());
    }
    assert!(completed, "bounded candidate eventually completes");
    let mut cold = AuthoringKernel::new();
    cold.apply(request(&cold, &edited)).unwrap();
    for (warm, cold) in kernel
        .snapshot()
        .documents()
        .iter()
        .zip(cold.snapshot().documents())
    {
        assert_eq!(warm.summary(), cold.summary());
        assert_eq!(warm.diagnostics(), cold.diagnostics());
    }
}

#[test]
fn recovery_revalidates_echo_consumers_without_visiting_unrelated_files() {
    use crate::validation::incremental::VALIDATED_DOCUMENTS;
    let mut ids = StableIdGenerator::seeded(0);
    let mut saved: Vec<_> = (0..30)
        .map(|n| {
            SavedDocument::new(
                DocumentKey::new(format!("file{n:02}.recite")).unwrap(),
                format!(
                    ":: block{n}{}\n{}\n  Hello.\n",
                    if n == 0 { " default" } else { "" },
                    StatementHeader::line().id(&ids.next_id())
                ),
            )
        })
        .collect();
    let original = saved[0].text().to_owned();
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            kernel.snapshot().generation(),
            saved.clone(),
            [],
        ))
        .unwrap();
    for source in [format!("{original}stray text\n"), original] {
        VALIDATED_DOCUMENTS.with(|count| count.set(0));
        saved[0] = SavedDocument::new(saved[0].key().clone(), source);
        kernel
            .apply(AuthoringRequest::new(
                kernel.snapshot().generation(),
                saved.clone(),
                [],
            ))
            .unwrap();
        assert_eq!(VALIDATED_DOCUMENTS.with(Cell::get), 1);
    }
}
