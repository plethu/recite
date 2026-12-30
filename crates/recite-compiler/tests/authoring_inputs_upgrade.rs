#![cfg(test)]

use recite_compiler::authoring::{
    AuthoringEditError, AuthoringKernel, AuthoringRequest, HoldReason, InputDeclaration,
    InputsUpgrade, MigrationOutcome, ProjectMigration, SavedDocument, SnapshotGeneration,
    UpgradeSchemaAccess,
};
use recite_compiler::validation::{ProjectCompleteness, ValidationInput, validate_inputs};
use recite_core::DocumentKey;
use recite_core::ast::InterpolationType;
use recite_core::schema::{InputDefinition, ProjectSchema};

const SCENE: &str = concat!(
    ":: start default\n",
    "> speaker=rhea bind=(name:string=$player_name) @greet\n",
    "  Welcome back, {name}. \\{name\\} stays.\n",
    "> bind=(count:int=$letters) bind=(name:string=$player_name) @letters\n",
    "  {name} has one letter.\n",
    "  | {name} has {count} letters.\n",
    "> bind=(gold:int=$gold) @purse\n",
    "  {gold} gold.\n",
    "  ? bind=(gold:float=$gold) @spend\n",
    "    Spend {gold}.\n",
    "    -> END\n",
);

const FRENCH: &str = concat!(
    "msgid \"\"\nmsgstr \"Language: fr\\nPlural-Forms: nplurals=2; plural=(n > 1);\\n\"\n\n",
    "msgctxt \"greet\"\nmsgid \"Welcome back, {name}. \\\\{name\\\\} stays.\"\nmsgstr \"Bon retour, {name}.\"\n\n",
    "msgctxt \"letters\"\nmsgid \"{name} has one letter.\"\nmsgid_plural \"{name} has {count} letters.\"\nmsgstr[0] \"{name} a une lettre.\"\nmsgstr[1] \"{name} a {count} lettres.\"\n",
);

fn key(value: &str) -> DocumentKey {
    DocumentKey::new(value).expect("test document key is valid")
}

fn kernel(schema: Option<ProjectSchema>, scene: &str) -> AuthoringKernel {
    let mut kernel = schema.map_or_else(AuthoringKernel::new, |schema| {
        AuthoringKernel::with_schema(schema).expect("valid schema")
    });
    kernel
        .apply(
            AuthoringRequest::new(
                SnapshotGeneration::initial(),
                [SavedDocument::new(key("scene.recite"), scene)],
                [],
            )
            .with_catalogs([SavedDocument::new(key("locales/fr.po"), FRENCH)], []),
        )
        .expect("inputs accepted");
    kernel
}

fn upgrade(kernel: &AuthoringKernel, access: UpgradeSchemaAccess) -> InputsUpgrade {
    let outcome = kernel
        .snapshot()
        .plan_migration(ProjectMigration::Inputs, access)
        .expect("upgrade plans");
    let MigrationOutcome::Inputs(upgrade) = outcome else {
        panic!("the inputs migration plans inputs");
    };
    upgrade
}

fn applied(kernel: &AuthoringKernel, upgrade: &InputsUpgrade) -> Vec<(String, String)> {
    upgrade
        .plan
        .as_ref()
        .expect("something moves")
        .apply(kernel.snapshot())
        .expect("fresh plan applies")
        .into_iter()
        .map(|(key, text)| (key.as_str().to_owned(), text))
        .collect()
}

fn schema(inputs: &[(&str, InterpolationType)]) -> ProjectSchema {
    let mut schema = ProjectSchema::empty_v1();
    for (name, value_type) in inputs {
        schema
            .inputs
            .insert((*name).to_owned(), InputDefinition::new(*value_type));
    }
    schema
}

fn validation_errors(scene: &str, schema: Option<&ProjectSchema>) -> Vec<String> {
    let lowered = recite_parser::parse("scene.recite", scene).lower_source_file();
    let report = validate_inputs(
        [ValidationInput::all_complete(&lowered.source_file)],
        schema,
        ProjectCompleteness::Complete,
    );
    lowered
        .diagnostics
        .iter()
        .chain(&report.diagnostics)
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}

#[test]
fn without_a_schema_every_bind_line_is_respelled_with_its_catalogues() {
    let kernel = kernel(None, SCENE);
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!(upgrade.upgraded, 4);
    assert_eq!(upgrade.declarations, []);
    assert_eq!(upgrade.held, []);
    let applied = applied(&kernel, &upgrade);
    let scene = concat!(
        ":: start default\n",
        "> speaker=rhea @greet\n",
        "  Welcome back, {player_name}. \\{name\\} stays.\n",
        "> plural=letters @letters\n",
        "  {player_name} has one letter.\n",
        "  | {player_name} has {letters} letters.\n",
        "> @purse\n",
        "  {gold} gold.\n",
        "  ? @spend\n",
        "    Spend {gold}.\n",
        "    -> END\n",
    );
    assert_eq!(
        applied,
        [
            (
                "locales/fr.po".to_owned(),
                FRENCH
                    .replace("{name}", "{player_name}")
                    .replace("{count}", "{letters}"),
            ),
            ("scene.recite".to_owned(), scene.to_owned()),
        ]
    );
    assert_eq!(validation_errors(scene, None), Vec::<String>::new());
}

#[test]
fn upgrade_keeps_plural_metadata_and_only_moves_bindings_that_can_coexist_with_it() {
    let scene = concat!(
        ":: start default\n",
        "> plural=[n, 2, true] bind=(count:int=$n) @letters\n",
        "  One letter.\n",
        "  | {count} letters.\n",
        "> bind=(count:int=$n) plural=true @purse\n",
        "  {count} gold.\n",
        "  ? plural=2 bind=(gold:int=$n) @spend\n",
        "    Spend {gold}.\n",
        "    -> END\n",
    );
    assert_eq!(validation_errors(scene, None), Vec::<String>::new());
    let before = kernel(None, scene);
    let migration = upgrade(&before, UpgradeSchemaAccess::Editable);
    assert_eq!(migration.upgraded, 2);
    let expected = scene
        .replace("bind=(count:int=$n) plural=true", "plural=true")
        .replace("plural=2 bind=(gold:int=$n)", "plural=2")
        .replace("{count} gold.", "{n} gold.")
        .replace("Spend {gold}.", "Spend {n}.");
    let edits = applied(&before, &migration);
    assert_eq!(edits, [("scene.recite".to_owned(), expected.clone())]);
    assert_eq!(validation_errors(&expected, None), Vec::<String>::new());

    let after = kernel(None, &expected);
    let second = upgrade(&after, UpgradeSchemaAccess::Editable);
    assert_eq!(second.upgraded, 0);
    assert!(second.plan.is_none());
}

#[test]
fn an_editable_schema_is_told_which_inputs_to_declare() {
    let kernel = kernel(
        Some(schema(&[("player_name", InterpolationType::String)])),
        SCENE,
    );
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!(upgrade.upgraded, 4);
    assert_eq!(upgrade.held, []);
    assert_eq!(
        upgrade
            .declarations
            .iter()
            .map(|declaration| (
                declaration.name.as_str(),
                declaration.value_type,
                declaration.disagreement.clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "gold",
                InterpolationType::Integer,
                vec![
                    (InterpolationType::Integer, 1),
                    (InterpolationType::Float, 1)
                ]
            ),
            ("letters", InterpolationType::Integer, Vec::new()),
        ]
    );
    let declared = schema(&[
        ("player_name", InterpolationType::String),
        ("gold", InterpolationType::Integer),
        ("letters", InterpolationType::Integer),
    ]);
    let scene = &applied(&kernel, &upgrade)[1].1;
    assert_eq!(
        validation_errors(scene, Some(&declared)),
        Vec::<String>::new()
    );
}

#[test]
fn a_read_only_schema_holds_the_lines_it_cannot_serve() {
    let declared = schema(&[
        ("player_name", InterpolationType::String),
        ("letters", InterpolationType::String),
    ]);
    let kernel = kernel(Some(declared), SCENE);
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::ReadOnly);
    assert_eq!(upgrade.upgraded, 1);
    assert_eq!(upgrade.declarations, Vec::<InputDeclaration>::new());
    assert_eq!(
        upgrade
            .held
            .iter()
            .map(|held| (held.line, held.reason.clone()))
            .collect::<Vec<_>>(),
        [
            (
                4,
                HoldReason::PluralInputNotInt {
                    input: "letters".to_owned(),
                    declared: InterpolationType::String,
                }
            ),
            (
                7,
                HoldReason::Undeclared(vec![("gold".to_owned(), InterpolationType::Integer)])
            ),
            (
                9,
                HoldReason::Undeclared(vec![("gold".to_owned(), InterpolationType::Integer)])
            ),
        ]
    );
    let scene = &applied(&kernel, &upgrade)[1].1;
    assert!(scene.starts_with(":: start default\n> speaker=rhea @greet\n"));
    assert!(scene.contains("> bind=(gold:int=$gold) @purse\n"));
}

#[test]
fn each_field_goes_with_the_spaces_after_it() {
    let scene = concat!(
        ":: start default\n",
        "> speaker=rhea  bind=(name:string=$name)\tbind=(title:string=$title)   @greet\n",
        "  {title} {name}.\n",
        "-> END\n",
    );
    let kernel = kernel(None, scene);
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!(
        applied(&kernel, &upgrade)[0].1,
        ":: start default\n> speaker=rhea  @greet\n  {title} {name}.\n-> END\n"
    );
}

#[test]
fn placeholders_on_every_line_of_wrapped_prose_are_renamed() {
    let scene = concat!(
        ":: start default\n",
        "> bind=(name:string=$player_name) @greet\n",
        "  Welcome back, {name}.\n",
        "  The fire is lit, {name}, and\n",
        "\n",
        "  the kettle is on for {name}.\n",
        "-> END\n",
    );
    let kernel = kernel(None, scene);
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!(
        applied(&kernel, &upgrade)[1].1,
        scene
            .replace("bind=(name:string=$player_name) ", "")
            .replace("{name}", "{player_name}")
    );
}

#[test]
fn a_plural_line_showing_the_games_count_beside_another_count_keeps_bind() {
    let scene = concat!(
        ":: start default\n",
        "> bind=(count:int=$letters) bind=(total:int=$count) @letters\n",
        "  {count} of {total} letter.\n",
        "  | {count} of {total} letters.\n",
        "-> END\n",
    );
    let kernel = kernel(None, scene);
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!((upgrade.plan, upgrade.upgraded), (None, 0));
    assert_eq!(
        upgrade
            .held
            .iter()
            .map(|held| (held.line, held.reason.clone()))
            .collect::<Vec<_>>(),
        [(
            2,
            HoldReason::CountShownBesideOtherCount {
                placeholder: "total".to_owned()
            }
        )]
    );
}

#[test]
fn a_project_with_errors_is_fixed_first() {
    let kernel = kernel(
        None,
        ":: start default\n> bind=(name:string=$name) @greet\n  {nme}.\n-> END\n",
    );
    assert_eq!(
        kernel
            .snapshot()
            .plan_migration(ProjectMigration::Inputs, UpgradeSchemaAccess::Editable),
        Err(AuthoringEditError::ProjectHasErrors)
    );
}

#[test]
fn a_project_without_bind_has_nothing_to_move() {
    let kernel = kernel(None, ":: start default\n> @greet\n  {name}.\n-> END\n");
    let upgrade = upgrade(&kernel, UpgradeSchemaAccess::Editable);
    assert_eq!((upgrade.plan, upgrade.upgraded), (None, 0));
}
