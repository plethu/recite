use super::*;

#[path = "../performance/tests.rs"]
mod performance;
const SOURCE: &str = "msgctxt \"ffee6p8\"\nmsgid \"Hello {name}\"\nmsgstr \"Bonjour {name}\"\n\nmsgctxt \"rthh7ab\"\nmsgid \"Bye {name}\"\nmsgstr \"Adieu {name}\"\n";

#[test]
fn snapshots_share_baseline_and_drafts_but_keep_old_values_after_editing()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("fr.po");
    std::fs::write(&path, SOURCE)?;
    let mut catalogue = Catalogue::open(&path)?;
    let id = PoEntryId::new(0);
    catalogue.update(
        id,
        Draft {
            forms: vec!["Salut {name}".into()],
            reviewed: false,
        },
    );
    let first = catalogue.recovery_snapshot().ok_or("snapshot")?;
    let second = catalogue.recovery_snapshot().ok_or("snapshot")?;
    assert!(std::sync::Arc::ptr_eq(&first.source, &second.source));
    assert!(std::sync::Arc::ptr_eq(
        &first.drafts[0].1,
        &second.drafts[0].1
    ));
    let cloned = first.clone();
    assert!(std::sync::Arc::ptr_eq(&first.drafts, &cloned.drafts));
    let old_json = serde_json::json!({"version":1,"source":SOURCE,"drafts":[[0,{"forms":["Salut {name}"],"reviewed":false}]]});
    let decoded: SnapshotData = serde_json::from_value(old_json.clone())?;
    assert_eq!(serde_json::to_value(&first)?, old_json);
    assert!(first == decoded);
    catalogue.update(
        id,
        Draft {
            forms: vec!["Bonsoir {name}".into()],
            reviewed: true,
        },
    );
    assert_eq!(first.drafts[0].1.forms, ["Salut {name}"]);
    assert_eq!(
        catalogue.draft(id).ok_or("draft")?.forms,
        ["Bonsoir {name}"]
    );
    Ok(())
}

#[test]
fn partial_save_installs_new_recovery_baseline_for_remaining_drafts()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("fr.po");
    std::fs::write(&path, SOURCE)?;
    let mut catalogue = Catalogue::open_recoverable(&path)?;
    for i in 0..2 {
        catalogue.update(
            PoEntryId::new(i),
            Draft {
                forms: vec![format!("Updated {i} {{name}}")],
                reviewed: true,
            },
        );
    }
    catalogue.save(PoEntryId::new(0))?;
    let saved = std::fs::read_to_string(&path)?;
    let snapshot = catalogue.recovery_snapshot().ok_or("remaining snapshot")?;
    assert_eq!(snapshot.source.as_str(), saved);
    assert_eq!(snapshot.drafts.len(), 1);
    assert_eq!(snapshot.drafts[0].0, 1);
    drop(catalogue);
    let mut restored = Catalogue::open_recoverable(&path)?;
    assert!(!restored.changed(PoEntryId::new(0)));
    assert_eq!(
        restored
            .draft(PoEntryId::new(1))
            .ok_or("remaining draft")?
            .forms,
        ["Updated 1 {name}"]
    );
    restored.save_all()?;
    assert!(!restored.dirty());
    assert!(std::fs::read_to_string(path)?.contains("Updated 1 {name}"));
    Ok(())
}

#[test]
fn a_reviewed_translation_keeps_a_tag_in_any_script_that_the_schema_declares()
-> Result<(), Box<dyn std::error::Error>> {
    let mut schema = recite_core::schema::ProjectSchema::empty_v1();
    schema.markup.insert(
        "強調".to_owned(),
        recite_core::schema::MarkupDefinition::new(true, true),
    );
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("en.po");
    std::fs::write(
        &path,
        "msgctxt \"a1\"\nmsgid \"[強調]待って[/強調]\"\nmsgstr \"[強調]Wait[/強調]\"\n",
    )?;
    let id = PoEntryId::new(0);
    let without_the_tag = Draft {
        forms: vec!["Wait".into()],
        reviewed: true,
    };
    let tags = DeclaredTags::from(&schema);
    let mut catalogue = Catalogue::open_recoverable_with_tags(&path, &tags)?;
    catalogue.reload()?;
    catalogue.update(id, without_the_tag.clone());
    catalogue.flush_recovery()?;
    assert!(catalogue.save(id).is_err());
    drop(catalogue);
    let mut recovered = Catalogue::open_recoverable_with_tags(&path, &tags)?;
    assert_eq!(recovered.draft(id), Some(without_the_tag));
    assert!(recovered.save(id).is_err());
    Ok(())
}
