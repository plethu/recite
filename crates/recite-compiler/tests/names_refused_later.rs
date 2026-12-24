//! Names that compile now and that Recite 0.4.0 refuses.

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, SavedDocument, SnapshotGeneration,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileReport, CompileRequest};
use recite_core::compiled::SchemaFingerprint;
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use recite_core::{Diagnostic, DiagnosticSeverity, DocumentKey};

const EVERY_KIND: &str = "\
:: l'été default speaker=🦊
> humeur!=calme speaker=1st @hello
  Hi.
:match mood()
  :case très-bien!
    -> END
  :case _
    -> l'été
";

fn compile(source: &str, schema: Option<&ProjectSchema>) -> CompileReport {
    let fingerprint = schema.map_or(
        SchemaFingerprint::NoSchema,
        ProjectSchema::canonical_fingerprint,
    );
    CompileRequest::new(
        [CompileInput::new("a.recite", source)],
        CompileOptions::for_asset("a.recitec", fingerprint).expect("valid asset ID"),
        schema,
    )
    .asset()
    .expect("compile runs")
}

fn found(diagnostics: &[Diagnostic]) -> Vec<(u32, u32, &str)> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code.as_str(), "RECITE_VALIDATE061");
            assert_eq!(diagnostic.severity, DiagnosticSeverity::Warning);
            let (_, reason) = diagnostic
                .message
                .split_once(", because ")
                .expect("a reason");
            (
                diagnostic.span.start.line(),
                diagnostic.span.start.column(),
                reason,
            )
        })
        .collect()
}

#[test]
fn each_kind_of_name_warns_where_it_is_written_and_still_compiles() {
    let report = compile(EVERY_KIND, None);
    assert!(report.is_ok());
    let expected = [
        (1, 4, "of the '''"),
        (1, 26, "of the '🦊'"),
        (2, 3, "of the '!'"),
        (2, 25, "of the '1'"),
        (5, 9, "of the '!'"),
    ];
    assert_eq!(found(&report.diagnostics), expected);

    let mut kernel = AuthoringKernel::new();
    let key = DocumentKey::new("a.recite").expect("key");
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key, EVERY_KIND)],
            [],
        ))
        .expect("source accepted");
    let snapshot = kernel.snapshot();
    let shown = snapshot.diagnostics().iter().cloned().collect::<Vec<_>>();
    assert_eq!(found(&shown), expected);
}

#[test]
fn a_name_stored_with_its_accent_apart_warns() {
    let source = ":: cafe\u{301} default\n-> END\n";
    let report = compile(source, None);
    assert!(report.is_ok());
    assert_eq!(
        found(&report.diagnostics),
        [(1, 4, "it is stored in an unusual form")]
    );
}

#[test]
fn names_the_rule_accepts_in_any_script_do_not_warn() {
    let source = "\
:: 開始 default speaker=Élodie
> humeur=calme @hello
  Hi.
-> می\u{200c}خواهم
:: می\u{200c}خواهم
-> END
";
    assert_eq!(compile(source, None).diagnostics, []);
}

#[test]
fn a_schema_value_warns_in_the_schema_and_where_dialogue_matches_it() {
    let loaded = load_schema_manifest_str(
        "schema.json",
        r#"{
  "schema_version": 1,
  "types": {"mood": {"kind": "enum", "values": ["calm", "très-bien!"]}},
  "conditions": {"mood": {"params": [], "returns": "enum:mood"}}
}"#,
    );
    assert_eq!(found(&loaded.diagnostics), [(3, 57, "of the '!'")]);
    let (schema, _) = loaded.into_result().expect("a warning doesn't stop it");
    let source = "\
:: start default
:match mood()
  :case calm
    -> END
  :case très-bien!
    -> END
";
    let report = compile(source, Some(&schema));
    assert!(report.is_ok());
    assert_eq!(found(&report.diagnostics), [(5, 9, "of the '!'")]);
}
