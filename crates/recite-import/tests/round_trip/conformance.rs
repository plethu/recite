use recite_core::compiled::CompiledDialoguePayload;
use recite_core::schema::ProjectSchema;
use recite_import::{ExportIssue, ExportReport};

use super::{
    ExportCatalog, ExportFamily, ExportRequest, ExportSource, ImportFile, ImportReport,
    ImportRequest, ImportStatus, PoDocument, SourceFamily, TranslationTable, compiled, export,
    import, schema,
};

const PATH: &str = "src/quay.recite";
const SCENE: &str = include_str!("../fixtures/conformance.recite");
const SCHEMA: &str = r#"{
    "schema_version": 1,
    "inputs": { "passenger": { "type": "string" }, "name": { "type": "string" } },
    "conditions": { "ready": {} },
    "effects": {
        "ring": { "modes": ["immediate"], "params": [{ "name": "bell", "type": "string" }] }
    }
}"#;
const FRENCH: &str = r#"msgid ""
msgstr ""
"Language: fr\n"

msgctxt "greet"
msgid "Hello, {name}."
msgstr "Bonjour, {name}."
"#;

#[test]
fn import_only_formats_explain_why_they_cannot_be_exported() {
    for (family, text) in [
        (SourceFamily::Json, "[]"),
        (SourceFamily::Csv, "line,text"),
        (
            SourceFamily::Articy,
            include_str!("../../../../fixtures/import/articy/manifest.json"),
        ),
    ] {
        let files = [ImportFile::new("records", PATH, text)];
        let reason = ImportRequest::new(family, &files)
            .export_target()
            .expect_err("import only");
        assert_ne!(reason, "");
    }
}

#[test]
fn authored_scene_conforms_across_formats() {
    let schema = schema(SCHEMA);
    let sources = [ExportSource::new(PATH, SCENE)];
    let french = PoDocument::parse(FRENCH).expect("French catalog");
    let catalogs = [ExportCatalog::new("locales/fr.po", &french)];
    for (target, family, path) in [
        (ExportFamily::Yarn, SourceFamily::Yarn, "quay.yarn"),
        (ExportFamily::Ink, SourceFamily::Ink, "quay.ink"),
        (ExportFamily::Twee, SourceFamily::Twee, "quay.twee"),
        (ExportFamily::Json, SourceFamily::Json, "quay.json"),
    ] {
        let mut request = ExportRequest::new(target, "quay", &sources);
        request.schema = Some(&schema);
        request.catalogs = &catalogs;
        let exported = export(&request).expect("export");
        let imported = reimport(&exported, target, family, path, &schema);

        let expected = if target == ExportFamily::Twee {
            SCENE.replace(" bind=(name:string=$passenger)", "")
        } else if matches!(target, ExportFamily::Yarn | ExportFamily::Ink) {
            SCENE
                .replace(" bind=(name:string=$passenger)", "")
                .replace("{name}", "{passenger}")
        } else {
            SCENE.to_owned()
        };
        let compare = |report: &ImportReport, expected: &str| {
            assert_import_findings(target, report);
            let [file] = report.files.as_slice() else {
                panic!("{target:?}: expected one source file: {report:#?}");
            };
            let mut actual = compiled(&[(PATH, &file.source)], Some(&schema));
            let expected = compiled(&[(PATH, expected)], Some(&schema));
            if target == ExportFamily::Twee {
                account_for_generated_ids(&mut actual, &expected);
            }
            assert_eq!(actual, expected, "{target:?}:\n{}", file.source);
        };
        compare(&imported, &expected);
        assert_export_losses(target, &exported);

        let translated_script = match target {
            ExportFamily::Ink => Some("locales/fr/quay.ink"),
            ExportFamily::Twee => Some("quay.fr.twee"),
            ExportFamily::Yarn | ExportFamily::Json => None,
            _ => panic!("unhandled target: {target:?}"),
        };
        if let Some(path) = translated_script {
            let translated = reimport(&exported, target, family, path, &schema);
            assert!(
                translated
                    .project
                    .as_ref()
                    .is_none_or(|project| project.catalogs.is_empty())
            );
            compare(&translated, &expected.replace("Hello,", "Bonjour,"));
        } else {
            let project = imported.project.expect("imported project");
            let [catalog] = project.catalogs.as_slice() else {
                panic!(
                    "{target:?}: expected the French catalog: {:?}",
                    project.catalogs
                );
            };
            let expected = if target == ExportFamily::Yarn {
                FRENCH.replace("{name}", "{passenger}")
            } else {
                FRENCH.to_owned()
            };
            assert_eq!(
                super::translation_texts(&catalog.contents),
                super::translation_texts(&expected),
                "{target:?}"
            );
        }
    }
}

fn reimport(
    report: &ExportReport,
    target: ExportFamily,
    family: SourceFamily,
    path: &str,
    schema: &ProjectSchema,
) -> ImportReport {
    let mut files = vec![ImportFile::new(path, PATH, contents(report, path))];
    let main = (family == SourceFamily::Ink).then(|| {
        path.rsplit_once('/').map_or_else(
            || "main.ink".to_owned(),
            |(folder, _)| format!("{folder}/main.ink"),
        )
    });
    if let Some(main) = &main {
        files.push(ImportFile::new(
            main,
            "src/main.recite",
            contents(report, main),
        ));
    }
    let tables = if family == SourceFamily::Yarn {
        let csv = "locales/fr.csv";
        vec![TranslationTable::new("fr", csv, contents(report, csv))]
    } else {
        Vec::new()
    };
    let mut request = ImportRequest::new(family, &files);
    request.schema = (family != SourceFamily::Json).then_some(schema);
    request.translations = &tables;
    assert_eq!(request.export_target(), Ok(target));
    import(&request).expect("reimport")
}

fn contents<'a>(report: &'a ExportReport, path: &str) -> &'a str {
    &report
        .files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("missing {path}"))
        .contents
}

fn assert_import_findings(target: ExportFamily, report: &ImportReport) {
    if target == ExportFamily::Ink {
        assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
        let [hidden] = report.items.as_slice() else {
            panic!("expected one hidden option: {report:#?}");
        };
        assert!(
            hidden
                .diagnostic
                .compatibility_message()
                .expect("message")
                .contains("locked option")
        );
    } else {
        assert_eq!(
            report.status,
            ImportStatus::Complete,
            "{target:?}: {report:#?}"
        );
        assert!(report.items.is_empty(), "{target:?}: {report:#?}");
    }
}

fn assert_export_losses(target: ExportFamily, report: &ExportReport) {
    let changes = report
        .items
        .iter()
        .filter(|item| item.issue == ExportIssue::Changed)
        .map(|item| item.diagnostic.compatibility_message().expect("message"))
        .collect::<Vec<_>>();
    let expected: &[&str] = match target {
        ExportFamily::Ink => &["Ink hides this choice when it's unavailable."],
        ExportFamily::Twee => &["`{name}` is now `$name`, for your story to set."],
        ExportFamily::Yarn | ExportFamily::Json => &[],
        _ => panic!("unhandled target: {target:?}"),
    };
    assert_eq!(changes, expected, "{target:?}");
    let losses = report
        .items
        .iter()
        .filter(|item| item.issue == ExportIssue::LeftOut)
        .map(|item| item.diagnostic.compatibility_message().expect("message"))
        .collect::<Vec<_>>();
    if target == ExportFamily::Twee {
        assert_eq!(
            losses,
            [
                "Twee has no effects. This is a comment.",
                "Twee has no effects. This is a comment.",
                "Twee can't keep the binding of `{name}` to `$passenger`.",
                "Twee can't check conditions, so this always shows.",
            ]
        );
    } else {
        assert!(losses.is_empty(), "{target:?}: {losses:?}");
    }
}

// Twee has passage identity but assigns fresh line and choice IDs on import.
fn account_for_generated_ids(
    actual: &mut CompiledDialoguePayload,
    expected: &CompiledDialoguePayload,
) {
    for (actual, expected) in actual.lines.iter_mut().zip(&expected.lines) {
        assert_ne!(actual.id, expected.id);
        actual.id.clone_from(&expected.id);
    }
    for (actual, expected) in actual.choices.iter_mut().zip(&expected.choices) {
        assert_ne!(actual.id, expected.id);
        actual.id.clone_from(&expected.id);
    }
    actual.line_lookup.clone_from(&expected.line_lookup);
    actual.choice_lookup.clone_from(&expected.choice_lookup);
}
