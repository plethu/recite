use recite_compiler::authoring::{BlockFile, BlockFileKind, SavedDocument};
use recite_core::DocumentKey;
use recite_writer_model::{Document, ProjectContext};
#[test]
fn compiler_rename_includes_qualified_references_without_touching_frozen_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let source = ":: start default\n> @ffee6p8\n  À neuf.\n-> END\n";
    let document = Document::in_project(
        DocumentKey::new("a.recite")?,
        source,
        ProjectContext {
            documents: vec![SavedDocument::new(
                DocumentKey::new("b.recite")?,
                ":: elsewhere\n-> a.recite::start\n",
            )],
            schema: None,
            ..Default::default()
        },
    )?;
    let plan = document.plan_project_rename("start", "renamed", [])?;
    assert_eq!(plan.changes.len(), 2);
    assert!(plan.changes[0].after.contains("@ffee6p8"));
    assert!(plan.changes[0].after.contains("À neuf."));
    assert!(plan.changes[1].after.contains("a.recite::renamed"));
    Ok(())
}
#[test]
fn a_rename_reaches_the_project_files_or_says_which_one_stops_it()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = |text: &str| -> Result<_, Box<dyn std::error::Error>> {
        Ok(BlockFile {
            file: DocumentKey::new("tests/keyed.toml")?,
            kind: BlockFileKind::Fixture,
            text: text.into(),
        })
    };
    let document = Document::open(DocumentKey::new("a.recite")?, ":: start default\n-> END\n")?;
    let plan = document.plan_project_rename(
        "start",
        "renamed",
        [fixture("[choices]\nstart = \"go\"\n")?],
    )?;
    assert_eq!(plan.files.len(), 1);
    assert_eq!(plan.files[0].after, "[choices]\nrenamed = \"go\"\n");
    let taken = document.plan_project_rename(
        "start",
        "renamed",
        [fixture("[choices]\nstart = \"go\"\nrenamed = \"stay\"\n")?],
    );
    assert!(
        taken
            .expect_err("two choices under one key")
            .to_string()
            .contains("tests/keyed.toml")
    );
    Ok(())
}
