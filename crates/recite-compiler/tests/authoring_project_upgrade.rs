#![cfg(test)]

use recite_compiler::authoring::{
    ProjectMigration, ProjectTexts, ProjectUpgradeError, UpgradeSchema, upgrade_project,
};
use recite_core::DocumentKey;
use recite_core::schema::SchemaSource;

const SCHEMA: &str = "schema_version = 1\n\n[producer]\nid = \"inn\"\n";

const SCENE: &str = concat!(
    ":: start default\n",
    "> bind=(name:string=$player_name) @greet\n",
    "  Welcome back, {name}.\n",
    "-> END\n",
);

const FRENCH: &str =
    "msgctxt \"greet\"\nmsgid \"Welcome back, {name}.\"\nmsgstr \"Bon retour, {name}.\"\n";

fn key(value: &str) -> DocumentKey {
    DocumentKey::new(value).expect("test document key is valid")
}

fn texts(scene: &str, french: &str) -> ProjectTexts {
    ProjectTexts {
        sources: [(key("inn.recite"), scene.to_owned())].into(),
        catalogs: [(key("locales/fr.po"), french.to_owned())].into(),
    }
}

fn schema() -> UpgradeSchema {
    UpgradeSchema::Editable(Box::new(
        SchemaSource::load_str("inn.toml", SCHEMA)
            .source
            .expect("valid schema"),
    ))
}

#[test]
fn every_migration_runs_and_running_again_changes_nothing() {
    let upgrade = upgrade_project(texts(SCENE, FRENCH), schema()).expect("upgrade runs");
    assert_eq!(upgrade.outcomes.len(), ProjectMigration::ALL.len());
    assert!(upgrade.changes_anything());
    assert_eq!(
        upgrade.texts,
        texts(
            &SCENE
                .replace("bind=(name:string=$player_name) ", "")
                .replace("{name}", "{player_name}"),
            &FRENCH.replace("{name}", "{player_name}"),
        )
    );
    let source = upgrade
        .schema_source
        .expect("an editable schema comes back");
    assert_eq!(
        source.source_text(),
        format!("{SCHEMA}\n[inputs.player_name]\ntype = \"string\"\n")
    );

    let again = upgrade_project(
        upgrade.texts.clone(),
        UpgradeSchema::Editable(Box::new(source)),
    )
    .expect("upgrade runs again");
    assert!(!again.changes_anything());
    assert_eq!(again.texts, upgrade.texts);
}

#[test]
fn errors_no_migration_removes_stop_the_upgrade_with_their_diagnostics() {
    let broken = SCENE.replace("{name}.", "{nme}.");
    let Err(ProjectUpgradeError::Blocked {
        migration,
        diagnostics,
    }) = upgrade_project(texts(&broken, FRENCH), UpgradeSchema::None)
    else {
        panic!("a project with errors is refused");
    };
    assert_eq!(migration, ProjectMigration::Inputs);
    assert_ne!(diagnostics, []);
}

#[test]
fn calls_that_rely_on_the_order_of_one_type_gain_names() {
    let schema = || {
        UpgradeSchema::ReadOnly(Box::new(
            SchemaSource::load_str(
                "inn.toml",
                concat!(
                    "schema_version = 1\n[producer]\nid = \"inn\"\n",
                    "[conditions.near]\nreturns = \"bool\"\n",
                    "params = [{ name = \"from\", type = \"int\" }, { name = \"to\", type = \"int\" }]\n",
                    "[effects.move]\nmodes = [\"immediate\"]\n",
                    "params = [{ name = \"who\", type = \"string\" }, { name = \"x\", type = \"int\" }, ",
                    "{ name = \"y\", type = \"int\" }]\n",
                ),
            )
            .source
            .expect("valid schema")
            .schema()
            .clone(),
        ))
    };
    let scene = |near: &str, call: &str| {
        format!(
            ":: start default\n? requires=({near} or not {near}) @look\n  Look.\n  -> END\n! immediate {call}\n-> END\n"
        )
    };
    let upgrade = upgrade_project(
        texts(&scene("near(1, 2)", "move(\"é, x\", 3,4)"), ""),
        schema(),
    )
    .expect("upgrade runs");
    let named = scene("near(from=1, to=2)", "move(\"é, x\", x=3,y=4)");
    assert_eq!(upgrade.texts, texts(&named, ""));

    let again = upgrade_project(upgrade.texts, schema()).expect("upgrade runs again");
    assert!(!again.changes_anything());
}
