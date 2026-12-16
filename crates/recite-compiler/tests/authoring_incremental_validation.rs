#![cfg(test)]

//! Cached authoring diagnostics must equal the uncached batch validator, including locations.
use recite_compiler::{
    authoring::{AuthoringKernel, AuthoringRequest, SavedDocument},
    validation::{ProjectCompleteness, ValidationInput, validate_inputs},
};
use recite_core::{Diagnostic, DocumentKey, schema::ProjectSchema};

fn ordered(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by(|a, b| {
        a.span
            .file
            .cmp(&b.span.file)
            .then(a.span.start.cmp(&b.span.start))
            .then(a.span.end.cmp(&b.span.end))
            .then(a.code.as_str().cmp(b.code.as_str()))
            .then(a.message.cmp(&b.message))
    });
    diagnostics
}
fn compare(
    kernel: &mut AuthoringKernel,
    documents: &[(&str, &str)],
    schema: Option<&ProjectSchema>,
    complete: bool,
) {
    let saved: Vec<_> = documents
        .iter()
        .map(|(name, text)| SavedDocument::new(DocumentKey::new(*name).unwrap(), *text))
        .collect();
    kernel
        .apply(
            AuthoringRequest::new(kernel.snapshot().generation(), saved, [])
                .with_project_completeness(complete),
        )
        .unwrap();
    let parsed: Vec<_> = documents
        .iter()
        .map(|(name, text)| recite_parser::parse(*name, *text).lower_source_file())
        .collect();
    let inputs: Vec<_> = parsed
        .iter()
        .map(|p| {
            ValidationInput::new(
                &p.source_file,
                kernel
                    .snapshot()
                    .document(&DocumentKey::new(&p.source_file.path).unwrap())
                    .unwrap()
                    .participation(),
            )
        })
        .collect();
    let project = if complete {
        ProjectCompleteness::Complete
    } else {
        ProjectCompleteness::Incomplete
    };
    let report = validate_inputs(&inputs, schema, project);
    let expected = ordered(
        parsed
            .into_iter()
            .flat_map(|p| p.diagnostics)
            .chain(report.diagnostics)
            .collect(),
    );
    let actual = ordered(
        kernel
            .snapshot()
            .documents()
            .iter()
            .flat_map(|d| d.diagnostics().iter().cloned())
            .collect(),
    );
    assert_eq!(
        actual, expected,
        "complete={complete}, sources={documents:?}"
    );
}

#[test]
fn edits_recovery_removal_and_completeness_match_batch_validation() {
    let a = ":: start default\n> @ffee6p8\n  Hello.\n-> b.recite::there\n";
    let b = ":: there\n> @rthh7ab\n  Next.\n-> END\n";
    for schema in [None, Some(ProjectSchema::empty_v1())] {
        let mut kernel = schema.clone().map_or_else(AuthoringKernel::new, |schema| {
            AuthoringKernel::with_schema(schema).expect("valid schema")
        });
        for complete in [true, false, true] {
            for edited in [
                a.to_owned(),
                a.replace("Hello.", "A longer café sentence."),
                a.replace("Hello.", "[unknown]bad markup[/unknown]"),
                a.replace("Hello.", "Hello {unbound}."),
                a.replace("Hello.", "Hello.\n  Another paragraph."),
                a.replace("ffee6p8", "rthh7ab"),
                a.replace(":: start default", ":: there default"),
                a.replace(" default", ""),
                a.replace("b.recite::there", "b.recite::missing"),
                a.replace("ffee6p8", "bad"),
                a.replace("-> b.recite::there", ":if broken("),
                a.to_owned(),
            ] {
                compare(
                    &mut kernel,
                    &[("a.recite", &edited), ("b.recite", b)],
                    schema.as_ref(),
                    complete,
                );
            }
            compare(&mut kernel, &[("a.recite", a)], schema.as_ref(), complete);
            compare(
                &mut kernel,
                &[
                    ("a.recite", a),
                    ("b.recite", &b.replace(":: there", ":: relocated")),
                ],
                schema.as_ref(),
                complete,
            );
            compare(&mut kernel, &[], schema.as_ref(), complete);
        }
    }
}

#[test]
fn every_source_fixture_matches_the_batch_validator_after_a_previous_revision() {
    fn sources(path: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "recite") {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/recite"),
        &mut paths,
    );
    paths.sort();
    assert!(!paths.is_empty(), "expected some paths");
    let mut kernel = AuthoringKernel::with_schema(ProjectSchema::empty_v1()).expect("valid schema");
    let schema = ProjectSchema::empty_v1();
    for path in paths {
        let source = std::fs::read_to_string(path).unwrap();
        compare(
            &mut kernel,
            &[
                ("fixture.recite", &source),
                ("other.recite", ":: other\n-> fixture.recite::start\n"),
            ],
            Some(&schema),
            true,
        );
    }
}

#[test]
fn echo_targets_and_related_diagnostic_locations_are_invalidated() {
    let line = ":: first default\n> @ffee6p8\n  First.\n-> END\n";
    let choice = ":: second\n? echo=line(ffee6p8) @rthh7ab\n  Again.\n  -> END\n";
    let mut kernel = AuthoringKernel::new();
    compare(
        &mut kernel,
        &[("a.recite", line), ("b.recite", choice)],
        None,
        true,
    );
    assert!(
        kernel
            .snapshot()
            .documents()
            .iter()
            .all(|d| d.diagnostics().is_empty())
    );
    compare(
        &mut kernel,
        &[
            ("a.recite", &line.replace("ffee6p8", "bqyvpqq")),
            ("b.recite", choice),
        ],
        None,
        true,
    );
    assert_ne!(
        kernel
            .snapshot()
            .document(&DocumentKey::new("b.recite").unwrap())
            .unwrap()
            .diagnostics(),
        []
    );
    compare(
        &mut kernel,
        &[
            ("a.recite", line),
            (
                "b.recite",
                &choice.replace("echo=line(ffee6p8)", "echo=line(z0g6c80)"),
            ),
        ],
        None,
        true,
    );
    let duplicate = line.replace(":: first default", ":: second");
    compare(
        &mut kernel,
        &[("a.recite", line), ("b.recite", &duplicate)],
        None,
        true,
    );
    let before = kernel
        .snapshot()
        .document(&DocumentKey::new("b.recite").unwrap())
        .unwrap()
        .diagnostics()
        .to_vec();
    compare(
        &mut kernel,
        &[("a.recite", &format!("\n{line}")), ("b.recite", &duplicate)],
        None,
        true,
    );
    assert_ne!(
        before,
        kernel
            .snapshot()
            .document(&DocumentKey::new("b.recite").unwrap())
            .unwrap()
            .diagnostics()
    );
}

#[test]
fn joining_splitting_and_removing_components_matches_batch() {
    let variants = [
        ":: first default\n> @ffee6p8\n  Hello.\n-> END\n",
        ":: first\n> @rthh7ab\n  Hello.\n-> END\n",
        ":: second default\n> @ffee6p8\n  Hello.\n-> END\n",
        ":: first\n-> b.recite::second\n",
        ":: first\n* @bqyvpqq echo=line(rthh7ab)\n  Reply.\n  -> END\n",
        ":: first default\n> @Bad\n  Broken.\n",
        "",
    ];
    let b = ":: second\n> @rthh7ab\n  Other.\n-> END\n";
    let c = ":: third\n> @bqyvpqq\n  Independent.\n-> END\n";
    let mut kernel = AuthoringKernel::new();
    // Reuse one kernel across every transition, including removal of a target,
    // missing-default owner changes and global recovery/completeness changes.
    for a in variants {
        for next in variants {
            for complete in [true, false] {
                compare(
                    &mut kernel,
                    &[("a.recite", a), ("b.recite", b), ("c.recite", c)],
                    None,
                    complete,
                );
                compare(
                    &mut kernel,
                    &[("a.recite", next), ("b.recite", b), ("c.recite", c)],
                    None,
                    complete,
                );
                compare(
                    &mut kernel,
                    &[("b.recite", b), ("c.recite", c)],
                    None,
                    complete,
                );
            }
        }
    }
}

#[test]
fn context_only_diagnostics_are_never_published() {
    let a = ":: first default\n-> b.recite::second\n";
    let b = ":: second\n-> c.recite::third\n";
    let c = ":: third\n-> END\n";
    let mut kernel = AuthoringKernel::new();
    for next in [
        a.to_owned(),
        format!("\n{a}"),
        a.replace("second", "missing"),
        a.to_owned(),
    ] {
        compare(
            &mut kernel,
            &[("a.recite", &next), ("b.recite", b), ("c.recite", c)],
            None,
            true,
        );
        assert_eq!(
            kernel
                .snapshot()
                .document(&DocumentKey::new("b.recite").unwrap())
                .unwrap()
                .diagnostics(),
            []
        );
    }
}

#[path = "authoring_incremental_validation/regions.rs"]
mod regions;

#[path = "authoring_incremental_validation/inputs.rs"]
mod inputs;

#[path = "authoring_incremental_validation/full_changes.rs"]
mod full_changes;

#[path = "authoring_incremental_validation/export_membership.rs"]
mod export_membership;

#[path = "authoring_incremental_validation/references.rs"]
mod references;
