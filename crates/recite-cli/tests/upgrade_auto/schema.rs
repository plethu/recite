use super::*;

#[test]
fn two_matching_schema_candidates_hold_changes_until_a_source_is_named() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    write_file(root, "schema/inn.toml", SCHEMA_INPUT);
    let script = root.join("dialogue/inn.recite");
    let before = fs::read(&script).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read(&script).unwrap(), before);
    run(recite()
        .current_dir(root)
        .arg("upgrade")
        .arg("--schema-source")
        .arg(schema))
    .assert_success()
    .assert_stderr_contains("declared input `player_name`");
    assert!(!fs::read_to_string(script).unwrap().contains("bind="));
}

#[test]
fn a_game_generated_schema_is_not_edited_via_a_matching_toml() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    let json = root.join("schema/inn.schema.json");
    let exported = fs::read_to_string(&json)
        .unwrap()
        .replace("\"standalone\"", "\"godot\"");
    fs::write(&json, &exported).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read_to_string(json).unwrap(), exported);
    assert_eq!(fs::read_to_string(root.join(schema)).unwrap(), SCHEMA_INPUT);
}

#[test]
fn a_conventional_schema_name_does_not_override_a_fingerprint_mismatch() {
    let (temp, schema) = project("", false);
    let root = temp.path();
    let mismatched = format!("{SCHEMA_INPUT}\n[inputs.unrelated]\ntype = \"bool\"\n");
    fs::write(root.join(&schema), &mismatched).unwrap();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("keeps `bind=`");
    assert_eq!(fs::read_to_string(root.join(schema)).unwrap(), mismatched);
}

#[test]
fn a_schema_only_change_advises_rebuild_without_replacing_the_asset() {
    let (temp, schema) = project(&scene("main", "built.recitec"), false);
    let root = temp.path();
    let script = write_recite(
        root,
        "dialogue/inn.recite",
        ":: start default\n> @greet\n  Hi.\n-> END\n",
    );
    let json = root.join("schema/inn.schema.json");
    let asset = crate::support::compile_project_asset(root, &script, "built.recitec", Some(&json));
    let original = fs::read(&asset).unwrap();
    fs::write(
        root.join(&schema),
        format!("{SCHEMA_INPUT}\n[inputs.unused]\ntype = \"bool\"\n"),
    )
    .unwrap();
    run(recite()
        .current_dir(root)
        .args(["schema", "export", "--schema"])
        .arg(schema)
        .arg("--output")
        .arg(json))
    .assert_success();
    run(recite().current_dir(root).arg("upgrade"))
        .assert_success()
        .assert_stderr_contains("Run recite compile separately");
    assert_eq!(fs::read(asset).unwrap(), original);
}

#[test]
fn same_stem_schema_needs_matching_producer_and_codegen_names() {
    for name in ["schema", "inn"] {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let json = format!("{name}.json");
        let toml = format!("{name}.toml");
        let authored =
            format!("{SCHEMA_INPUT}\n[speakers.existing]\ncode_name = \"existing_name\"\n");
        write_project_manifest(root, &format!("[project]\nschema = {json:?}\n"));
        write_recite(root, "dialogue/inn.recite", SOURCE);
        write_file(root, "original.toml", &authored);
        run(recite().current_dir(root).args([
            "schema",
            "export",
            "--schema",
            "original.toml",
            "--output",
            &json,
        ]))
        .assert_success();
        for wrong in [
            authored.replace("\"inn\"", "\"other\""),
            authored.replace("existing_name", "other_name"),
        ] {
            write_file(root, &toml, &wrong);
            run(recite().current_dir(root).arg("upgrade"))
                .assert_success()
                .assert_stderr_contains("keeps `bind=`");
            assert_eq!(fs::read_to_string(root.join(&toml)).unwrap(), wrong);
        }
        write_file(root, &toml, &authored);
        run(recite().current_dir(root).arg("upgrade"))
            .assert_success()
            .assert_stderr_contains("declared input `player_name`");
    }
}
