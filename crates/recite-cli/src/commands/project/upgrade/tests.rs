use super::*;
use crate::i18n::UiLocale;

#[test]
fn a_refused_rollback_link_explains_the_filesystem_requirement() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("inn.recite");
    std::fs::write(&source, "original").unwrap();
    let error = publication::link_original(&source, temp.path()).unwrap_err();
    let messages = Messages::load(&UiLocale::default()).unwrap();
    let message = error.to_user_message(&messages);
    assert!(message.contains("inn.recite") && message.contains("hard link"));
    assert_eq!(std::fs::read_to_string(source).unwrap(), "original");
}

#[test]
fn schema_edit_baselines_are_the_same_reads_used_to_plan() {
    for changed in ["schema.toml", "schema.json"] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::write(
            root.join("recite.project.toml"),
            "format_version = 1\n[project]\nschema = \"schema.json\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("inn.recite"),
            ":: start default\n> bind=(name:string=$player_name) @greet\n  Hi, {name}.\n-> END\n",
        )
        .unwrap();
        let toml = root.join("schema.toml");
        let raw = "schema_version = 1\n[producer]\nid = \"inn\"\n";
        let (source, _) = SchemaSource::load_str("schema.toml", raw)
            .into_result()
            .unwrap();
        std::fs::write(&toml, raw).unwrap();
        std::fs::write(root.join("schema.json"), source.export_json()).unwrap();
        let discovery = recite_config::discover_project(root).unwrap();
        let messages = Messages::load(&UiLocale::default()).unwrap();
        let mut stderr = Vec::new();
        let project = ProjectFiles::from_report(&discovery, &[], &mut stderr, &messages).unwrap();
        let changed = root.join(changed);
        let mut new = std::fs::read(&changed).unwrap();
        new.push(b'\n');
        std::fs::write(&changed, &new).unwrap();
        let plan = plan_files(
            &project,
            &discovery,
            Some((toml, source)),
            &mut stderr,
            &messages,
        )
        .unwrap();
        assert!(matches!(
            plan.preflight(),
            Err(CliError::AssetUpgrade { .. })
        ));
        assert_eq!(std::fs::read(changed).unwrap(), new);
    }
}
