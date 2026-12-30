use std::fs;
use std::io::Cursor;

use tempfile::TempDir;

use super::*;
use crate::i18n::{Messages, UiLocale};

fn story() -> TempDir {
    let root = TempDir::new().expect("tempdir");
    let write = |path: &str, text: &str| {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(path, text).expect("write");
    };
    write(
        "story/docks.yarn",
        "title: Docks\n---\nNadia: Mind the ropes.\n===\n",
    );
    write(
        "story/intro.yarn",
        "title: Start\n---\nNadia: Fresh rye.\n<<jump Docks>>\n===\n",
    );
    root
}

/// Runs the guide over `folder`, answering with `input`, and returns its result and output.
fn guided(folder: &Path, input: &str) -> (Result<(), CliError>, String) {
    let messages = Messages::load(&UiLocale::default()).expect("default catalog");
    let mut input = Cursor::new(input.as_bytes().to_vec());
    let mut output = Vec::new();
    let result = run(&mut Prompt::new(&mut input, &mut output, &messages), folder);
    (result, String::from_utf8(output).expect("utf-8 output"))
}

#[test]
fn a_story_in_several_files_is_written_after_a_few_questions() {
    let root = story();
    let project = root.path().join("harbour");
    let answers = format!("\n\n{}\n", project.display());
    let (result, output) = guided(&root.path().join("story"), &answers);
    result.expect("imported");
    assert!(
        output.contains("which file does the story start in? [2: "),
        "the file defining Start is offered first: {output}"
    );
    let manifest = fs::read_to_string(project.join("recite.project.toml")).expect("manifest");
    assert!(manifest.contains("block = \"Start\""), "{manifest}");
    assert!(project.join("src/intro.recite").is_file());
    assert!(project.join("build/main.recitec").is_file());
    assert!(output.contains("created a project in"), "{output}");
}

#[test]
fn a_yarn_spinner_project_is_offered_instead_of_its_scripts() {
    let root = story();
    let folder = root.path().join("story");
    let contents = r#"{ "localisation": { "fr": { "strings": "fr.csv" } } }"#;
    fs::write(folder.join("Bakery.yarnproject"), contents).expect("write");
    let table = "language,id,text,file,node,lineNumber,lock,comment\n\
                 fr,line:zz,Salut.,intro.yarn,Start,3,,\n";
    fs::write(folder.join("fr.csv"), table).expect("write");
    let project = root.path().join("harbour");
    let (result, output) = guided(&folder, &format!("\n{}\n", project.display()));
    result.expect("imported");
    assert!(!output.contains("CSV"), "{output}");
    let manifest = fs::read_to_string(project.join("recite.project.toml")).expect("manifest");
    assert!(manifest.contains("block = \"Start\""), "{manifest}");
    assert!(project.join("src/docks.recite").is_file());
    assert!(project.join("locales/fr.po").is_file());
}

#[test]
fn stopping_at_any_question_writes_nothing() {
    let root = story();
    let (result, output) = guided(&root.path().join("story"), "\n");
    result.expect("stopped");
    assert!(output.ends_with("nothing written\n"), "{output}");
    let entries = fs::read_dir(root.path()).expect("listed").count();
    assert_eq!(entries, 1, "only the story folder remains");
}

#[test]
fn a_partial_import_is_written_only_when_the_writer_agrees() {
    let root = TempDir::new().expect("tempdir");
    fs::write(
        root.path().join("bakery.yarn"),
        "title: Start\n---\nFresh rye.\n===\ntitle: Once\n---\n<<once>>\nHi.\n<<endonce>>\n===\n",
    )
    .expect("write");
    let (result, output) = guided(root.path(), "no\n");
    result.expect("declined");
    assert!(
        output.contains("1 warning above. write the project anyway? [yes] > "),
        "{output}"
    );
    assert!(
        output.ends_with("--accept-partial --output bakery\n"),
        "declining shows how to write it later: {output}"
    );
    assert!(!root.path().join("bakery").exists());
}

#[test]
fn guided_import_explains_repair_before_consent_and_after_writing() {
    let root = TempDir::new().expect("tempdir");
    let folder = root.path();
    fs::write(
        folder.join("dock.csv"),
        "node,text,speaker\nstart,Hello.,operatr\n",
    )
    .unwrap();
    fs::write(
        folder.join("fields.json"),
        r#"{"block":"node","text":"text","speaker":"speaker"}"#,
    )
    .unwrap();
    fs::write(
        folder.join("schema.json"),
        r#"{"schema_version":1,"speakers":{"operator":{"display_name":"Operator"}}}"#,
    )
    .unwrap();
    let (result, declined) = guided(folder, "\n\n\n");
    result.expect("declined");
    assert!(declined.contains("sources need repair"), "{declined}");
    assert!(
        declined.contains("Save these partial sources for repair? [no]"),
        "{declined}"
    );
    let destination = folder.join("recovered");
    assert!(!destination.exists());

    let (result, accepted) = guided(folder, &format!("\n\nyes\n{}\n", destination.display()));
    result.expect("accepted");
    assert!(destination.join("src/dock.recite").is_file(), "{accepted}");
    assert!(accepted.contains("recite project validate"), "{accepted}");
    assert!(!accepted.contains("recite play"), "{accepted}");
}

#[test]
fn a_story_with_variables_can_have_game_code() {
    let story = || {
        let root = TempDir::new().expect("tempdir");
        let text = "title: Start\n---\n<<declare $coins = 5>>\nYou have {$coins} coins.\n===\n";
        fs::write(root.path().join("bakery.yarn"), text).expect("write");
        root
    };
    let root = story();
    let project = root.path().join("bakery");
    let (result, output) = guided(root.path(), &format!("2\n{}\n", project.display()));
    result.expect("imported");
    assert!(output.contains("which one do you use?"), "{output}");
    let state = fs::read_to_string(project.join("game/dialogue_state.gd")).expect("state");
    assert!(state.contains("var coins := 5\n"), "{state}");

    let root = story();
    let without = root.path().join("bakery");
    let (result, output) = guided(root.path(), &format!("0\n\n{}\n", without.display()));
    result.expect("imported");
    assert!(output.contains("write the project anyway?"), "{output}");
    assert!(!without.join("game").exists());
}

#[test]
fn records_are_read_with_the_columns_their_names_suggest() {
    let root = TempDir::new().expect("tempdir");
    fs::write(
        root.path().join("lines.csv"),
        "node,text,id,speaker,next\nStart,Hello.,hello,operator,END\n",
    )
    .expect("write");
    let project = root.path().join("lines-project");
    let (result, output) = guided(root.path(), &format!("\n{}\n", project.display()));
    result.expect("imported");
    assert!(output.contains("from column speaker"), "{output}");
    assert!(output.contains("use these columns? [yes] > "), "{output}");
    let source = fs::read_to_string(project.join("src/lines.recite")).expect("source");
    assert!(source.contains("operator"), "{source}");
}

#[test]
fn an_empty_folder_asks_where_the_story_is() {
    let root = story();
    let empty = root.path().join("empty");
    fs::create_dir(&empty).expect("folder");
    let story = root.path().join("story/docks.yarn");
    let missing = root.path().join("missing");
    let answers = format!("{}\n{}\n", missing.display(), story.display());
    let (result, output) = guided(&empty, &answers);
    result.expect("stopped at the folder question");
    assert!(output.contains("in this folder"), "{output}");
    assert!(output.contains("nothing is at"), "{output}");
    assert!(output.contains("docks.yarn (Yarn Spinner)"), "{output}");
}

#[test]
fn declining_after_choosing_columns_can_keep_them_for_the_command() {
    let root = TempDir::new().expect("tempdir");
    let records = root.path().join("lines.csv");
    fs::write(&records, "node,text,notes\nStart,Hello.,draft\n").expect("write");
    let (result, output) = guided(root.path(), "\nno\n\n");
    result.expect("declined");
    assert!(
        output.contains("The notes column isn't used, so its values are left out."),
        "{output}"
    );
    let saved = root.path().join("lines.mapping.json");
    let mapping: FieldMapping =
        serde_json::from_str(&fs::read_to_string(&saved).expect("saved")).expect("a mapping");
    assert_eq!(mapping, FieldMapping::new("node", "text"));
    assert!(
        output.contains(&format!(
            "--mapping {}",
            crate::shell::word(&display_path(&saved))
        )),
        "{output}"
    );
    assert!(!root.path().join("lines").exists());
}

#[test]
fn a_project_exported_as_json_needs_no_columns_or_schema() {
    let root = TempDir::new().expect("tempdir");
    fs::write(
        root.path().join("harbour.json"),
        r#"{
          "format": "recite-dialogue",
          "format_version": 1,
          "name": "harbour",
          "language": "en",
          "files": [{ "path": "src/quay.recite", "blocks": [
            { "id": "quay", "default": true, "statements": [
              { "type": "line", "id": "hello", "text": "Hello." }
            ] }
          ] }]
        }"#,
    )
    .expect("write");
    fs::write(root.path().join("schema.json"), "{}").expect("write");
    let project = root.path().join("harbour");
    let (result, output) = guided(root.path(), &format!("{}\n", project.display()));
    result.expect("imported");
    assert!(output.contains("harbour.json (Recite)"), "{output}");
    let source = fs::read_to_string(project.join("src/quay.recite")).expect("source");
    assert_eq!(source, ":: quay default\n> @hello\n  Hello.\n");
}
