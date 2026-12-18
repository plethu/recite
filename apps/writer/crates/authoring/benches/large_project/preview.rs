//! Prepared catalogue startup; fixture construction stays outside operation counters.
use recite_compiler::authoring::{CatalogInput, CatalogResolutionPolicy};
use recite_core::ast::InterpolationType;
use recite_core::schema::{InputDefinition, ProjectSchema};
use recite_core::{LocaleId, po::PoDocument};
use recite_writer_model::{Document, Preview, PreviewSetup, ProjectContext};
use serde_json::Value;
use std::fmt::Write as _;

pub(super) fn catalogue(rows: &mut Vec<Value>) -> Result<(), Box<dyn std::error::Error>> {
    let document = Document::new(concat!(
        ":: start default\n> @entry_998\n  Wording 998.\n",
        "? @entry_999\n  Wording 999.\n  -> END\n",
    ))?;
    assert_eq!(document.diagnostics(), []);
    let mut po = String::from("msgid \"\"\nmsgstr \"Language: fr\\n\"\n\n");
    for n in 0..1_000 {
        let _ = write!(
            po,
            "msgctxt \"entry_{n}\"\nmsgid \"Wording {n}.\"\nmsgstr \"Traduit {n}.\"\n\n"
        );
    }
    let locale = LocaleId::new("fr")?;
    let setup = PreviewSetup {
        policy: CatalogResolutionPolicy::new(Some(locale.clone())),
        catalogues: vec![CatalogInput::from_document(
            locale,
            PoDocument::parse(&po)?,
        )?],
        ..PreviewSetup::default()
    };
    let mut preview = super::measure("preview_catalogue_start", rows, || {
        Preview::configured(&document, None, setup.clone())
            .map_err(Box::<dyn std::error::Error>::from)
    })?;
    let page = preview.advance(None)?;
    assert_eq!(page.text, "Traduit 998.");
    assert_eq!(page.choices, []);
    assert_eq!(page.effects, []);
    let page = preview.advance(None)?;
    assert_eq!(page.choices.len(), 1);
    assert_eq!(page.choices[0].text, "Traduit 999.");
    assert_eq!(page.effects, []);
    Ok(())
}

/// Repeated bindings are compact accepted facts, not a reason to parse again.
pub(super) fn bindings(rows: &mut Vec<Value>) -> Result<(), Box<dyn std::error::Error>> {
    let mut source = String::from(":: start default\n");
    for n in 0..1_000 {
        let _ = write!(
            source,
            "> bind=(name:string=$person) @line_{n}\n  Hello {{name}}.\n"
        );
    }
    let document = Document::new(source)?;
    let bindings = super::measure("first_preview_bindings", rows, || {
        document.preview_bindings()
    });
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0].value, "person");
    assert_eq!(bindings[0].name, "name");
    assert_eq!(
        document
            .summary_snapshot()
            .ok_or("summary")?
            .interpolation_bindings()
            .len(),
        1
    );
    inputs(rows)
}

/// Analysing input placeholders against the schema, and then reading their accepted bindings.
fn inputs(rows: &mut Vec<Value>) -> Result<(), Box<dyn std::error::Error>> {
    let mut source = String::from(":: start default\n");
    for n in 0..1_000 {
        let _ = write!(
            source,
            "> plural=letters @line_{n}\n  One letter for {{name}}.\n  | {{letters}} letters for {{name}}.\n"
        );
    }
    let mut schema = ProjectSchema::empty_v1();
    for (name, value_type) in [
        ("name", InterpolationType::String),
        ("letters", InterpolationType::Integer),
    ] {
        schema
            .inputs
            .insert(name.to_owned(), InputDefinition::new(value_type));
    }
    let mut document = Document::new(source)?;
    let context = ProjectContext {
        documents: Vec::new(),
        schema: Some(schema),
        ..Default::default()
    };
    super::measure("input_project_refresh", rows, || {
        document.refresh_project(context)
    })?;
    assert_eq!(document.diagnostics(), []);
    let bindings = super::measure("first_input_preview_bindings", rows, || {
        document.preview_bindings()
    });
    let bindings: Vec<_> = bindings
        .iter()
        .map(|binding| {
            (
                binding.name.as_str(),
                binding.value.as_str(),
                binding.value_type,
            )
        })
        .collect();
    assert_eq!(
        bindings,
        [
            ("letters", "letters", InterpolationType::Integer),
            ("name", "name", InterpolationType::String),
        ]
    );
    Ok(())
}
