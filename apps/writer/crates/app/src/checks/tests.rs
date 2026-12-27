use super::*;
use crate::localisation::EntryKey;
use crate::test_support::{open, save};
use crate::workspaces::tests::ToolDriver;
use recite_core::po::PluralArm;
use recite_writer_model::View;
use std::error::Error;
use std::fs;
use std::process::Command;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

const RELEASED: &str = ":: start default\n> @arrive\n  The ferry docks.\n-> town\n\n:: town\n> @square\n  The square is quiet.\n! blocking open_map(town)\n> @fold\n  You fold the map.\n-> END\n";
const SAVES: &str = "[saves]\nbaseline = \"v1\"\n";
const CATALOGS: &str = "[discovery]\ncatalogs = [\"*.po\"]\n";

fn project(settings: &str, catalogue: &str) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::write(
        root.join("recite.project.toml"),
        format!(
            "format_version = 1\n{settings}[[scenes]]\nid = \"harbour\"\nasset = \"build/dialogue.recitec\"\nblock = \"start\"\nparticipants = [\"narrator\"]\n"
        ),
    )?;
    fs::write(root.join("scene.recite"), RELEASED)?;
    fs::write(root.join("fr.po"), catalogue)?;
    Ok(directory)
}

fn release(directory: &tempfile::TempDir) -> Result<(), Box<dyn Error>> {
    for args in [
        &["init", "-q"][..],
        &["add", "recite.project.toml", "scene.recite"],
        &["commit", "-q", "-m", "release"],
        &["tag", "v1"],
    ] {
        let status = Command::new("git")
            .arg("-C")
            .arg(directory.path())
            .args(["-c", "user.name=Recite"])
            .args(["-c", "user.email=recite@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .status()?;
        assert!(status.success(), "git {args:?}");
    }
    Ok(())
}

struct Bound {
    writer: Writer,
    translations: UnboundedReceiver<TranslationRequest>,
    saves: UnboundedReceiver<SaveImpactRequest>,
    checker: TranslationChecker,
    analyzer: ImpactAnalyzer,
}

impl Bound {
    fn open(directory: &tempfile::TempDir) -> Result<Self, Box<dyn Error>> {
        let mut writer = open(directory)?;
        let (sender, translations) = unbounded_channel();
        writer.translations.sender = Some(sender);
        let (sender, saves) = unbounded_channel();
        writer.save_impact.sender = Some(sender);
        Ok(Self {
            writer,
            translations,
            saves,
            checker: TranslationChecker::default(),
            analyzer: ImpactAnalyzer::default(),
        })
    }

    fn settle(&mut self) -> usize {
        self.writer.check_project_if_needed();
        while let Ok(request) = self.translations.try_recv() {
            self.writer
                .accept_translations(request.compare(&mut self.checker));
        }
        let mut ran = 0;
        while let Ok(request) = self.saves.try_recv() {
            self.writer
                .accept_save_impact(request.execute(&mut self.analyzer));
            ran += 1;
        }
        ran
    }

    fn edit(&mut self, from: &str, to: &str) -> Result<(), Box<dyn Error>> {
        let document = self.writer.session.model().document();
        let source = document.source().replace(from, to);
        self.writer.session.edit(|model| {
            model.select(View::Source)?;
            model.set_draft(source);
            model.apply()
        })?;
        Ok(())
    }

    fn beats(&self, kind: FindingKind) -> Vec<String> {
        self.writer
            .findings()
            .iter()
            .filter(|finding| finding.kind == kind)
            .map(|finding| finding.beat.clone())
            .collect()
    }
}

#[test]
fn a_saved_edit_marks_the_beat_whose_saves_fall_back() -> Result<(), Box<dyn Error>> {
    let directory = project(SAVES, "")?;
    release(&directory)?;
    let mut bound = Bound::open(&directory)?;
    bound.settle();
    assert_eq!(bound.writer.findings(), []);

    bound.edit("open_map(town)", "open_map(harbour)")?;
    assert_eq!(bound.settle(), 0, "only saved files are compared");
    save(&mut bound.writer)?;
    assert_eq!(bound.settle(), 1);
    let findings = bound.writer.findings();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].beat, "town");
    assert_eq!(findings[0].kind, FindingKind::Saves);
    assert_eq!(
        findings[0].text,
        "town: some players who saved here in v1 will lose their place because something before where they saved was added, removed or edited."
    );
    assert_eq!(bound.writer.beat_problems(), []);

    let analyzer = std::mem::take(&mut bound.analyzer);
    drop(bound);
    let mut bound = Bound::open(&directory)?;
    bound.analyzer = analyzer;
    bound.settle();
    assert_eq!(bound.beats(FindingKind::Saves), ["town"]);

    bound.edit(
        "  The ferry docks.\n",
        "  The ferry docks.\n> @wait\n  You wait.\n",
    )?;
    bound.settle();
    assert_eq!(bound.beats(FindingKind::Saves), ["town"]);
    Ok(())
}

#[test]
fn a_removed_beat_is_reported_though_nothing_is_left_to_mark() -> Result<(), Box<dyn Error>> {
    let directory = project(SAVES, "")?;
    release(&directory)?;
    let kept = RELEASED.split(":: town").next().unwrap_or_default();
    let kept = kept.replace("-> town", "-> END");
    fs::write(directory.path().join("scene.recite"), kept)?;
    let mut bound = Bound::open(&directory)?;
    bound.settle();
    let [notice] = bound.writer.save_impact_notices() else {
        panic!("one notice: {:?}", bound.writer.save_impact_notices());
    };
    assert_eq!(
        notice,
        "town: some players who saved here in v1 will lose their place because the beat was removed or renamed."
    );
    Ok(())
}

#[test]
fn a_release_that_is_missing_is_explained() -> Result<(), Box<dyn Error>> {
    let directory = project(SAVES, "")?;
    let mut bound = Bound::open(&directory)?;
    bound.settle();
    assert_eq!(bound.writer.findings(), []);
    let [warning] = bound.writer.save_impact_notices() else {
        panic!("one warning");
    };
    assert!(warning.contains("`v1`"), "{warning}");
    Ok(())
}

#[test]
fn untranslated_text_marks_its_beat_as_it_is_written() -> Result<(), Box<dyn Error>> {
    let entry =
        |id: &str, text: &str| format!("msgctxt \"{id}\"\nmsgid \"{text}\"\nmsgstr \"x\"\n\n");
    let translated = [
        entry("arrive", "The ferry docks."),
        entry("square", "The square is quiet."),
        entry("fold", "You fold the map."),
    ]
    .concat();
    let directory = project(CATALOGS, &translated)?;
    let mut bound = Bound::open(&directory)?;
    bound.settle();
    assert_eq!(bound.writer.findings(), []);

    bound.edit("The square is quiet.", "The square is loud.")?;
    bound.settle();
    assert_eq!(bound.beats(FindingKind::Translation), ["town"]);
    bound.edit("  The ferry docks.\n", "  The ferry docks.\n\n")?;
    bound.writer.check_project_if_needed();
    assert_eq!(
        bound.beats(FindingKind::Translation),
        ["town"],
        "the mark stays while the edited text is checked"
    );
    bound.settle();

    fs::write(
        directory.path().join("fr.po"),
        translated.replace("The square is quiet.", "The square is loud.") + "# checked\n",
    )?;
    bound.writer.recheck_translations();
    bound.settle();
    assert_eq!(bound.writer.findings(), []);
    Ok(())
}

#[test]
fn a_project_with_neither_setting_asks_for_no_checks() -> Result<(), Box<dyn Error>> {
    let directory = project("", "")?;
    let mut bound = Bound::open(&directory)?;
    bound.writer.check_project_if_needed();
    assert!(bound.translations.try_recv().is_err());
    assert!(bound.saves.try_recv().is_err());
    Ok(())
}

#[test]
fn translating_a_line_in_writer_clears_its_beat() -> Result<(), Box<dyn Error>> {
    let directory = project(
        CATALOGS,
        "msgctxt \"arrive\"\nmsgid \"The ferry docks.\"\nmsgstr \"\"\n",
    )?;
    fs::write(
        directory.path().join("scene.recite"),
        ":: start default\n> @arrive\n  The ferry docks.\n-> END\n",
    )?;
    let mut bound = Bound::open(&directory)?;
    bound.settle();
    assert_eq!(bound.beats(FindingKind::Translation), ["start"]);

    let mut driver = ToolDriver::new(&mut bound.writer);
    let writer = &mut bound.writer;
    writer.open_localisation();
    writer.localisation.path = directory.path().join("fr.po").display().to_string();
    writer.open_catalogue_path();
    driver.finish(writer);
    let key = EntryKey {
        catalogue: writer.localisation.slot.identity().ok_or("open")?.clone(),
        id: writer.localisation.queue.rows[0].id,
    };
    writer.inspect_translation(&key);
    driver.finish(writer);
    writer.update_translation(&key, PluralArm::FIRST, "Le ferry accoste.".into());
    writer.save_translation_drafts();
    driver.finish(writer);
    bound.settle();
    assert_eq!(bound.writer.findings(), []);
    Ok(())
}

#[test]
fn a_schema_warning_goes_once_the_fixed_schema_is_read() -> Result<(), Box<dyn Error>> {
    let schema = |value: &str| {
        format!(
            r#"{{"schema_version":1,"types":{{"mood":{{"kind":"enum","values":["{value}"]}}}},"speakers":{{"narrator":{{}}}}}}"#
        )
    };
    let directory = project("[project]\nschema = \"schema.json\"\n", "")?;
    let path = directory.path().join("schema.json");
    fs::write(&path, schema("1st"))?;
    let mut writer = open(&directory)?;
    assert_eq!(
        writer.project_warnings().collect::<Vec<_>>(),
        [concat!(
            "schema.json: Recite 0.4.0 won't accept the name `1st`, because of the '1' · ",
            "start with a letter or `_`, then use letters, digits, `_`, `.` or `-`, in any script"
        )]
    );

    fs::write(&path, schema("first"))?;
    let project = writer.session.project_mut().ok_or("project")?;
    let (files, model) = project.parts_mut();
    files.refresh(model)?;
    assert_eq!(writer.project_warnings().len(), 0);

    fs::write(&path, schema("2nd"))?;
    let project = writer.session.project_mut().ok_or("project")?;
    let (files, model) = project.parts_mut();
    files.reload(model)?;
    assert_eq!(writer.project_warnings().len(), 1);
    Ok(())
}
