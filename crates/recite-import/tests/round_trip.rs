#![cfg(test)]
//! Whether a project that goes to another format and back is the same dialogue.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{CompiledDialoguePayload, SchemaFingerprint};
use recite_core::po::{PlayableTranslations, PoDocument};
use recite_core::project::ProjectManifest;
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};
use recite_import::{
    ExportCatalog, ExportFamily, ExportRequest, ExportSource, ExportedFile, ImportFile,
    ImportReport, ImportRequest, ImportStatus, SourceFamily, TranslationTable, export, import,
};
use serde_json::Value;

const MANIFEST: &str = include_str!("fixtures/export/recite.project.toml");
const SCHEMA: &str = include_str!("fixtures/export/schema.json");
const CATALOGS: [(&str, &str); 2] = [
    (
        "locales/fr.po",
        include_str!("fixtures/export/locales/fr.po"),
    ),
    (
        "locales/pl.po",
        include_str!("fixtures/export/locales/pl.po"),
    ),
];
const SOURCES: [(&str, &str); 4] = [
    (
        "src/ferry.recite",
        include_str!("fixtures/export/src/ferry.recite"),
    ),
    (
        "src/harbour.recite",
        include_str!("fixtures/export/src/harbour.recite"),
    ),
    (
        "src/signals.recite",
        include_str!("fixtures/export/src/signals.recite"),
    ),
    (
        "src/town/market.recite",
        include_str!("fixtures/export/src/town/market.recite"),
    ),
];

#[test]
fn a_whole_project_comes_back_from_json() {
    let manifest = ProjectManifest::load_str("recite.project.toml", MANIFEST)
        .manifest
        .expect("manifest");
    let schema = schema(SCHEMA);
    let documents = CATALOGS.map(|(path, source)| {
        let document = PoDocument::parse(source).expect("catalogue");
        (path, document)
    });
    let catalogs = documents
        .iter()
        .map(|(path, document)| ExportCatalog::new(path, document))
        .collect::<Vec<_>>();
    let sources = SOURCES.map(|(path, source)| ExportSource::new(path, source));
    let mut request = ExportRequest::new(ExportFamily::Json, "harbour", &sources);
    request.schema = Some(&schema);
    request.scenes = &manifest.scenes;
    request.catalogs = &catalogs;
    let exported = export(&request).expect("export").files.remove(0).contents;

    let report = read(&exported);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let project = report.project.as_ref().expect("project");
    let back = project.schema.as_deref().map(self::schema);
    assert_eq!(
        compiled(
            &report
                .files
                .iter()
                .map(|file| (&*file.path, &*file.source))
                .collect::<Vec<_>>(),
            back.as_ref()
        ),
        compiled(&SOURCES, Some(&schema)),
        "{report:#?}"
    );

    let sources = report
        .files
        .iter()
        .map(|file| ExportSource::new(&file.path, &file.source))
        .collect::<Vec<_>>();
    let documents = project
        .catalogs
        .iter()
        .map(|catalog| PoDocument::parse(catalog.contents.as_str()).expect("catalogue"))
        .collect::<Vec<_>>();
    let catalogs = documents
        .iter()
        .map(|document| ExportCatalog::new("catalogue", document))
        .collect::<Vec<_>>();
    let mut request = ExportRequest::new(ExportFamily::Json, "harbour", &sources);
    request.schema = back.as_ref();
    request.scenes = &manifest.scenes;
    request.catalogs = &catalogs;
    let again = export(&request).expect("export").files.remove(0).contents;
    assert_eq!(json(&again), json(&exported));
}

const VALUES_SCHEMA: &str = r#"{
  "schema_version": 1,
  "inputs": { "who": { "type": "string" }, "left": { "type": "int" } },
  "conditions": { "over": { "params": [
    { "name": "small", "type": "float" }, { "name": "large", "type": "float" }
  ] } },
  "metadata": {
    "tone": { "targets": ["line"], "type": "float", "repeatable": true }
  }
}"#;

const SCRIPT: &str = concat!(
    "# On the quay.\n\n",
    ":: quay default weather=wet\n",
    "> speaker=hale tone=gruff tone=low @intro\n",
    "  [slow]Morning[/slow], {who}. [pause] Mind the ropes: \\[wet\\] #1 // 50%.\n",
    "> plural=left @left\n  One \"heavy\" crate.\n  | {left} crates.\n",
    "! immediate give(\"boat key\", 2)\n",
    ":if carries(\"lantern\") and (calm() or not late(3))\n",
    "  > @light\n    Mind: bright.\n",
    ":else\n",
    "  :match tide()\n",
    "    :case low\n      -> market\n",
    "    :case _\n      # Wait for it.\n      ! immediate wait(1.5)\n",
    "> @ask\n  Well?\n",
    "  ? requires=(calm()) tone=bold @go\n    -Go, {who}.\n    -> market\n",
    "  ? @stay\n    Stay.\n    -> END\n\n",
    ":: market\n> @busy\n  Busy.\n-> quay\n",
);

const SCRIPT_SCHEMA: &str = r#"{
  "schema_version": 1,
  "types": { "tide": { "kind": "enum", "values": ["low", "high"] } },
  "speakers": { "hale": { "display_name": "Captain Hale" } },
  "inputs": { "who": { "type": "string" }, "left": { "type": "int" } },
  "conditions": {
    "carries": { "params": [{ "name": "item", "type": "string" }] },
    "late": { "params": [{ "name": "hours", "type": "int" }] },
    "calm": {}, "tide": { "returns": "enum:tide" }
  },
  "effects": {
    "give": { "modes": ["immediate"], "params": [
      { "name": "item", "type": "string" }, { "name": "count", "type": "int" }
    ] },
    "wait": { "modes": ["immediate"], "params": [{ "name": "seconds", "type": "float" }] }
  },
  "metadata": {
    "tone": { "targets": ["line", "choice"], "type": "symbol", "repeatable": true },
    "weather": { "targets": ["block"], "type": "symbol" }
  },
  "markup": { "slow": { "requires_closing": true, "translatable": true },
    "pause": { "requires_closing": false, "translatable": false } }
}"#;

#[test]
fn dialogue_comes_back_from_scripts() {
    assert_comes_back_from_scripts(SCRIPT, Some(&schema(SCRIPT_SCHEMA)), 1);
}

#[test]
fn dialogue_without_a_schema_comes_back_from_scripts() {
    let source = concat!(
        ":: quay default\n",
        "> bind=(crates:int=$crates) bind=(fee:float=$fee) bind=(open:bool=$open) @price\n",
        "  {crates} at {fee}: {open}.\n",
        "  ? @pay\n    Pay.\n    -> done\n\n",
        ":: done\n-> END\n",
    );
    assert_comes_back_from_scripts(source, None, 0);
}

fn assert_comes_back_from_scripts(
    source: &str,
    schema: Option<&ProjectSchema>,
    ink_visibility_losses: usize,
) {
    for (export, import, extension, visibility_losses) in [
        (ExportFamily::Yarn, SourceFamily::Yarn, ".yarn", 0),
        (
            ExportFamily::Ink,
            SourceFamily::Ink,
            ".ink",
            ink_visibility_losses,
        ),
    ] {
        assert_comes_back_from_script(source, schema, export, import, extension, visibility_losses);
    }
}

fn assert_comes_back_from_script(
    source: &str,
    schema: Option<&ProjectSchema>,
    exported_as: ExportFamily,
    imported_as: SourceFamily,
    extension: &str,
    visibility_losses: usize,
) {
    let sources = [ExportSource::new("src/quay.recite", source)];
    let mut request = ExportRequest::new(exported_as, "quay", &sources);
    request.schema = schema;
    let exported = export(&request).expect("export");
    let scripts = exported
        .files
        .iter()
        .filter(|file| file.path.ends_with(extension))
        .collect::<Vec<_>>();
    let paths = scripts
        .iter()
        .map(|file| file.path.replace(extension, ".recite"))
        .collect::<Vec<_>>();
    let files = scripts
        .iter()
        .zip(&paths)
        .map(|(file, path)| ImportFile::new(&file.path, path, &file.contents))
        .collect::<Vec<_>>();
    let mut request = ImportRequest::new(imported_as, &files);
    request.schema = schema;
    let report = import(&request).expect("import");
    let expected = if visibility_losses == 0 {
        ImportStatus::Complete
    } else {
        ImportStatus::Partial
    };
    assert_eq!(report.status, expected, "{scripts:#?}\n{report:#?}");
    assert_eq!(report.items.len(), visibility_losses, "{report:#?}");
    for item in &report.items {
        let message = item.diagnostic.compatibility_message().unwrap_or_default();
        assert!(message.contains("locked option"), "{item:#?}");
    }
    let inferred = report.schema.as_deref().map(|schema| {
        let report = load_schema_manifest_str("schema.json", schema);
        report.into_result().expect("schema").0
    });
    let schema = schema.or(inferred.as_ref());
    let back = &report.files[0].source;
    assert_eq!(report.files.len(), 1, "{report:#?}");
    assert_eq!(
        compiled(&[("src/quay.recite", back)], schema),
        compiled(&[("src/quay.recite", source)], schema),
        "{back}"
    );
}

/// A story has no place for IDs or metadata, so what comes back is what it does have.
#[test]
fn a_story_comes_back_from_twine() {
    for (sources, schema) in [
        (
            vec![("src/quay.recite", SCRIPT)],
            self::schema(SCRIPT_SCHEMA),
        ),
        (SOURCES.to_vec(), self::schema(SCHEMA)),
    ] {
        let story = |sources: &[(&str, &str)]| {
            let sources = sources
                .iter()
                .map(|(path, source)| ExportSource::new(path, source))
                .collect::<Vec<_>>();
            let mut request = ExportRequest::new(ExportFamily::Twee, "quay", &sources);
            request.schema = Some(&schema);
            export(&request).expect("export").files.remove(0).contents
        };
        let exported = story(&sources);
        let files = [ImportFile::new("quay.twee", "src/quay.recite", &exported)];
        let mut request = ImportRequest::new(SourceFamily::Twee, &files);
        request.schema = Some(&schema);
        let report = import(&request).expect("import");
        let back = &report.files[0].source;
        // Twine shows two spaces as one, and nothing leads to this choice.
        let expected = exported
            .replace("We sail  at", "We sail at")
            .replace("[[Never.->END]]\n", "");
        assert_eq!(
            story(&[("src/quay.recite", back)]),
            expected,
            "{back}\n{:#?}",
            report.items
        );
    }
}

/// Values and bindings that are spelled in more ways than one.
#[test]
fn numbers_and_bindings_come_back() {
    let bound = concat!(
        ":: quay default\n",
        "> bind=(name:string=$who) bind=(n:int=$left) @both\n  {name} has {n}.\n",
        "> bind=(left:int=$left) bind=(who:string=$who) @own\n  {who} has {left}.\n",
        "> bind=(count:int=$left) @count\n  One.\n  | {count} left.\n",
        "? bind=(name:string=$who) bind=(n:int=$left) @go\n  {name}, {n}.\n  -> END\n",
    );
    let values = concat!(
        ":: quay default\n",
        "> tone=1.5 tone=2.0 tone=1e-5 @tone\n  Hello.\n",
        ":if over(large=20000000000000000.0, small=0.00001)\n  -> END\n",
    );
    let schema = schema(VALUES_SCHEMA);
    assert_comes_back(bound, None);
    assert_comes_back(bound, Some(&schema));
    assert_comes_back(values, Some(&schema));
}

#[test]
fn every_fixture_comes_back() {
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")];
    let mut checked = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).expect("folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "recite")
            {
                let source = recite_core::read_text(&path).expect("source");
                let sources = [ExportSource::new("scene.recite", &source)];
                // Some are invalid on purpose, or need a schema or other files.
                let Ok(exported) =
                    export(&ExportRequest::new(ExportFamily::Json, "scene", &sources))
                else {
                    continue;
                };
                if exported.files[0].contents.contains("\"default\": true") {
                    // The compiled dialogue says which speakers a line names itself, which the
                    // export doesn't.
                    there_and_back(&source, None);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10, "{checked}");
}

/// Both the export and what it compiles to.
fn assert_comes_back(source: &str, schema: Option<&ProjectSchema>) {
    let back = there_and_back(source, schema);
    assert_eq!(
        compiled(&[("scene.recite", &back)], schema),
        compiled(&[("scene.recite", source)], schema),
        "{back}"
    );
}

fn there_and_back(source: &str, schema: Option<&ProjectSchema>) -> String {
    let export_of = |source: &str| {
        let sources = [ExportSource::new("scene.recite", source)];
        let mut request = ExportRequest::new(ExportFamily::Json, "scene", &sources);
        request.schema = schema;
        export(&request).expect("export").files.remove(0).contents
    };
    let exported = export_of(source);
    let mut report = read(&exported);
    assert_eq!(
        report.status,
        ImportStatus::Complete,
        "{source}\n{report:#?}"
    );
    let back = report.files.remove(0).source;
    assert_eq!(json(&export_of(&back)), json(&exported), "{back}");
    back
}

fn read(source: &str) -> ImportReport {
    let files = [ImportFile::new(
        "harbour.json",
        "src/harbour.recite",
        source,
    )];
    import(&ImportRequest::new(SourceFamily::Json, &files)).expect("import")
}

fn json(source: &str) -> Value {
    serde_json::from_str(source).expect("JSON")
}

fn schema(manifest: &str) -> ProjectSchema {
    load_schema_manifest_str("schema.json", manifest)
        .into_result()
        .expect("schema")
        .0
}

/// The compiled dialogue, without where it was in the source or how its conditions were spelled.
fn compiled(sources: &[(&str, &str)], schema: Option<&ProjectSchema>) -> CompiledDialoguePayload {
    let fingerprint = schema.map_or(
        SchemaFingerprint::NoSchema,
        ProjectSchema::canonical_fingerprint,
    );
    let options = CompileOptions::for_asset("harbour", fingerprint).expect("asset options");
    let inputs = sources
        .iter()
        .map(|&(path, source)| CompileInput::new(path, source));
    let report = CompileRequest::new(inputs, options, schema)
        .asset()
        .expect("compile");
    let mut payload = report
        .asset
        .unwrap_or_else(|| panic!("{:#?}", report.diagnostics))
        .dialogue
        .into_payload();
    payload.sources.clear();
    payload.source_maps.clear();
    for choice in &mut payload.choices {
        choice.availability_requirement_source_text = None;
    }
    payload
}

/// Translates some of [`SCRIPT`].
const POLISH: &str = r#"msgid ""
msgstr ""
"Language: pl\n"
"Plural-Forms: nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);\n"

msgctxt "intro"
msgid "[slow]Morning[/slow], {who}. [pause] Mind the ropes: \\[wet\\] #1 // 50%."
msgstr "{who}, [slow]dzień dobry[/slow]. [pause] Uwaga na liny: \\[mokre\\] #1 // 50%."

msgctxt "left"
msgid "One \"heavy\" crate."
msgid_plural "{left} crates."
msgstr[0] "Jedna „ciężka” skrzynia."
msgstr[1] "{left} skrzynie."
msgstr[2] "{left} skrzyń."

msgctxt "light"
msgid "Mind: bright."
msgstr "Uwaga: jasno."

msgctxt "stay"
msgid "Stay."
msgstr "-> Zostań."

msgctxt "dialogue_speaker:hale"
msgid "Captain Hale"
msgstr "Kapitan Hale"
"#;

#[test]
fn translations_come_back_from_yarn_spinner() {
    let schema = schema(SCRIPT_SCHEMA);
    let exported = yarn_project(SCRIPT, &schema, POLISH);
    let contents = |extension| {
        let file = exported.iter().find(|file| file.path.ends_with(extension));
        file.expect("file").contents.as_str()
    };
    let files = [ImportFile::new(
        "quay.yarn",
        "src/quay.recite",
        contents(".yarn"),
    )];
    let tables = [TranslationTable::new("pl", "pl.csv", contents(".csv"))];
    let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
    request.schema = Some(&schema);
    request.translations = &tables;
    let report = import(&request).expect("import");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let project = report.project.as_ref().expect("project");
    let back = &project.catalogs[0].contents;
    assert_eq!(translation_texts(back), translation_texts(POLISH), "{back}");
    let again = yarn_project(&report.files[0].source, &schema, back);
    let table = again.iter().find(|file| file.path.ends_with(".csv"));
    assert_eq!(table.expect("table").contents, contents(".csv"));
}

fn translation_texts(catalog: &str) -> BTreeMap<String, Vec<String>> {
    let catalog = PoDocument::parse(catalog).expect("catalogue");
    PlayableTranslations::of(&catalog)
        .iter()
        .map(|(context, translation)| {
            let forms = translation.forms().iter().map(|form| (*form).to_owned());
            (context.to_owned(), forms.collect())
        })
        .collect()
}

fn yarn_project(source: &str, schema: &ProjectSchema, catalog: &str) -> Vec<ExportedFile> {
    let sources = [ExportSource::new("src/quay.recite", source)];
    let document = PoDocument::parse(catalog).expect("catalogue");
    let catalogs = [ExportCatalog::new("locales/pl.po", &document)];
    let mut request = ExportRequest::new(ExportFamily::Yarn, "quay", &sources);
    request.schema = Some(schema);
    request.catalogs = &catalogs;
    export(&request).expect("export").files
}

#[path = "round_trip/conformance.rs"]
mod conformance;
