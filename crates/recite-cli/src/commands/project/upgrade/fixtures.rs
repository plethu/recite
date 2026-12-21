//! Fixtures gain the scene they run and list their replies in play order, as a run gives them.

use std::io::Write;
use std::path::Path;

use recite_compiler::authoring::{ProjectUpgrade, RunFailure, RunOutcome};
use recite_config::ProjectDiscoveryReport;
use recite_core::compiled::CompiledDialogue;
use recite_core::project::ProjectScene;
use recite_fixture::FixtureDocument;
use recite_ui::UiArg;

use super::files::Change;
use super::recordings::compiled;
use crate::args::COVERAGE_MAX_STEPS;
use crate::commands::coverage::LoadedFixture;
use crate::commands::project_files::ProjectFiles;
use crate::error::CliError;
use crate::fs::{display_path, fixture_scene};
use crate::i18n::{Messages, MsgId};

/// What `recite new` once wrote about the `[choices]` table in its fixture.
const KEYED_STARTER_COMMENT: &str =
    " Each key\n# under [choices] is a prompt's block name, and each value is a choice ID.";

pub(super) enum Note {
    /// More than one scene runs it without a missing choice.
    Ambiguous {
        fixture: String,
        scenes: Vec<String>,
    },
    /// Every scene stops it at a missing choice.
    Nowhere {
        fixture: String,
    },
    /// The upgraded dialogue doesn't compile, so no scene could run it.
    Unchecked {
        fixture: String,
    },
    /// The fixture, or a catalogue it reads, could not be loaded.
    Unreadable {
        fixture: String,
        reason: String,
    },
    /// Its scene doesn't play to the end, so the order of its choices isn't known.
    Unplayed {
        fixture: String,
        reason: String,
    },
    NoScene {
        fixture: String,
    },
    Dropped {
        fixture: String,
        replies: Vec<String>,
    },
}

pub(super) fn changes(
    project: &ProjectFiles,
    discovery: &ProjectDiscoveryReport,
    upgrade: &ProjectUpgrade,
    messages: &Messages,
) -> Result<(Vec<Change>, Vec<Note>), CliError> {
    let manifest = discovery.manifest();
    let (fixtures, _) = manifest.discover_fixtures();
    let mut upgrader = FixtureUpgrader {
        project,
        upgrade,
        scenes: &manifest.source().manifest().scenes,
        messages,
        dialogue: None,
        notes: Vec::new(),
    };
    let mut changes = Vec::new();
    for fixture in &fixtures {
        changes.extend(upgrader.fixture(fixture.path())?);
    }
    Ok((changes, upgrader.notes))
}

struct FixtureUpgrader<'a> {
    project: &'a ProjectFiles,
    upgrade: &'a ProjectUpgrade,
    scenes: &'a [ProjectScene],
    messages: &'a Messages,
    dialogue: Option<Option<CompiledDialogue>>,
    notes: Vec<Note>,
}

impl<'a> FixtureUpgrader<'a> {
    fn fixture(&mut self, path: &Path) -> Result<Option<Change>, CliError> {
        let shown = display_path(path.trim_prefix(&self.project.root));
        let parsed = match recite_fixture::load_fixture(path) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.unreadable(shown, &error);
                return Ok(None);
            }
        };
        let keyed = parsed.keys_replies_by_prompt();
        if parsed.scene().is_some() && !keyed {
            return Ok(None);
        }
        if self.scenes.is_empty() {
            if keyed {
                self.notes.push(Note::NoScene { fixture: shown });
            }
            return Ok(None);
        }
        let loaded = match LoadedFixture::load(path) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.unreadable(shown, &error);
                return Ok(None);
            }
        };
        let scene = match fixture_scene(self.scenes, path, loaded.fixture()) {
            Ok(Some(scene)) => scene,
            Ok(None) => match self.place(&shown, &loaded)? {
                Some(scene) => scene,
                None => return Ok(None),
            },
            Err(error) => {
                self.unplayed(shown, &error);
                return Ok(None);
            }
        };
        let before = std::fs::read_to_string(path).map_err(|source| CliError::Read {
            path: path.to_owned(),
            source,
        })?;
        let mut document = FixtureDocument::parse(path, &before)?;
        document.name_scene(&scene.id);
        let listed = keyed && self.list_replies(&shown, &loaded, scene, &mut document)?;
        let mut after = document.to_string();
        if listed {
            for comment in [
                KEYED_STARTER_COMMENT,
                &KEYED_STARTER_COMMENT.replace('\n', "\r\n"),
            ] {
                after = after.replace(comment, "");
            }
        }
        Ok((after != before).then(|| Change::new(path.to_owned(), shown, before, after)))
    }

    /// The project's only scene, or the one scene the fixture runs in.
    fn place(
        &mut self,
        shown: &str,
        fixture: &LoadedFixture,
    ) -> Result<Option<&'a ProjectScene>, CliError> {
        let scenes = self.scenes;
        if let [scene] = scenes {
            return Ok(Some(scene));
        }
        let Some(dialogue) = self.dialogue()? else {
            self.notes.push(Note::Unchecked {
                fixture: shown.to_owned(),
            });
            return Ok(None);
        };
        let candidates = runnable(fixture, dialogue, scenes)?;
        match candidates.as_slice() {
            [scene] => return Ok(Some(scene)),
            [] => self.notes.push(Note::Nowhere {
                fixture: shown.to_owned(),
            }),
            _ => self.notes.push(Note::Ambiguous {
                fixture: shown.to_owned(),
                scenes: candidates.iter().map(|scene| scene.id.clone()).collect(),
            }),
        }
        Ok(None)
    }

    fn list_replies(
        &mut self,
        shown: &str,
        fixture: &LoadedFixture,
        scene: &ProjectScene,
        document: &mut FixtureDocument,
    ) -> Result<bool, CliError> {
        let Some(dialogue) = self.dialogue()? else {
            self.notes.push(Note::Unchecked {
                fixture: shown.to_owned(),
            });
            return Ok(false);
        };
        let replies = match fixture.played_replies(dialogue, &scene.block, COVERAGE_MAX_STEPS) {
            Ok(Some(replies)) => replies,
            Ok(None) => {
                let reason = self.messages.format(
                    MsgId::CliUpgradeFixtureLoops,
                    [("steps", UiArg::from(COVERAGE_MAX_STEPS))],
                );
                self.notes.push(Note::Unplayed {
                    fixture: shown.to_owned(),
                    reason,
                });
                return Ok(false);
            }
            Err(error) => {
                self.unplayed(shown.to_owned(), &error);
                return Ok(false);
            }
        };
        document.list_replies(&replies.played);
        if !replies.unused.is_empty() {
            self.notes.push(Note::Dropped {
                fixture: shown.to_owned(),
                replies: replies.unused,
            });
        }
        Ok(true)
    }

    fn dialogue(&mut self) -> Result<Option<&CompiledDialogue>, CliError> {
        if self.dialogue.is_none() {
            let schema = self
                .upgrade
                .schema_source
                .as_ref()
                .map(|source| source.schema())
                .or(self.project.schema.as_ref());
            self.dialogue = Some(compiled(&self.upgrade.texts.sources, schema)?);
        }
        Ok(self.dialogue.as_ref().and_then(Option::as_ref))
    }

    fn unreadable(&mut self, fixture: String, error: &dyn std::fmt::Display) {
        self.notes.push(Note::Unreadable {
            fixture,
            reason: error.to_string(),
        });
    }

    fn unplayed(&mut self, fixture: String, error: &CliError) {
        self.notes.push(Note::Unplayed {
            fixture,
            reason: error.to_user_message(self.messages),
        });
    }
}

/// The scenes where `fixture` runs without stopping at a prompt it has no choice for.
fn runnable<'a>(
    fixture: &LoadedFixture,
    dialogue: &CompiledDialogue,
    scenes: &'a [ProjectScene],
) -> Result<Vec<&'a ProjectScene>, CliError> {
    let mut runnable = Vec::new();
    for scene in scenes {
        let run = fixture.observe(dialogue, &scene.block, COVERAGE_MAX_STEPS)?;
        let unanswered = matches!(
            run.outcome,
            RunOutcome::Failed(RunFailure::MissingChoice { .. } | RunFailure::Reply(_))
        );
        if !unanswered {
            runnable.push(scene);
        }
    }
    Ok(runnable)
}

pub(super) fn report(
    notes: &[Note],
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    for note in notes {
        let line = match note {
            Note::Ambiguous { fixture, scenes } => messages.format(
                MsgId::CliUpgradeFixtureSceneAmbiguous,
                [("fixture", fixture.clone()), ("scenes", scenes.join(", "))],
            ),
            Note::Nowhere { fixture } => messages.format(
                MsgId::CliUpgradeFixtureSceneNone,
                [("fixture", fixture.clone())],
            ),
            Note::Unchecked { fixture } => messages.format(
                MsgId::CliUpgradeFixtureSceneUnchecked,
                [("fixture", fixture.clone())],
            ),
            Note::Unreadable { fixture, reason } => messages.format(
                MsgId::CliUpgradeFixtureUnreadable,
                [("fixture", fixture.clone()), ("reason", reason.clone())],
            ),
            Note::Unplayed { fixture, reason } => messages.format(
                MsgId::CliUpgradeFixtureChoicesKeyed,
                [("fixture", fixture.clone()), ("reason", reason.clone())],
            ),
            Note::NoScene { fixture } => messages.format(
                MsgId::CliUpgradeFixtureChoicesNoScene,
                [("fixture", fixture.clone())],
            ),
            Note::Dropped { fixture, replies } => messages.format(
                MsgId::CliFixtureRepliesDropped,
                [
                    ("fixture", fixture.clone()),
                    ("replies", replies.join(", ")),
                ],
            ),
        };
        writeln!(stderr, "{line}")?;
    }
    Ok(!notes.is_empty())
}
