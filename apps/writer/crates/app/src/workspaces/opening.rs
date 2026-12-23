use super::*;
use recite_writer_session::{
    builds,
    declarations::{entries, session::Session},
    project::settings as settings_session,
};
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub enum Open {
    Declarations,
    Coverage,
    Build,
    Settings,
    Rename,
}
pub struct Work {
    root: PathBuf,
    action: Open,
    /// For coverage: the revision to run against and the scene to start from.
    coverage: Option<(recite_writer_model::CoverageRequest, Option<String>)>,
}
pub enum Prepared {
    Rename {
        root: PathBuf,
    },
    Declarations {
        root: PathBuf,
        session: Option<Box<Session>>,
        rows: Vec<declarations::Row>,
        producer: Vec<String>,
    },
    Build {
        root: PathBuf,
        targets: Vec<(String, Vec<String>)>,
    },
    Coverage {
        root: PathBuf,
        scenes: Vec<coverage::Scene>,
        scene: Option<String>,
        outcome: coverage::Outcome,
    },
    Settings {
        root: PathBuf,
        session: Option<settings_session::Session>,
        preview: Vec<String>,
    },
}
impl Work {
    pub fn capture(writer: &Writer, action: Open) -> Result<Self, String> {
        let project = writer.session.project().ok_or("Open a project first.")?;
        if project.files().builds.busy()
            || project
                .files()
                .settings
                .as_ref()
                .is_some_and(|session| session.busy())
            || project
                .files()
                .declarations
                .as_ref()
                .is_some_and(|session| session.busy())
        {
            return Err("Wait for the current project job before refreshing its workspace.".into());
        }
        let coverage = match action {
            Open::Coverage => Some((
                writer
                    .session
                    .model()
                    .coverage_request()
                    .map_err(|error| crate::feedback::workbench(&error))?,
                writer.workspaces.coverage.scene.clone(),
            )),
            _ => None,
        };
        Ok(Self {
            root: project.root().to_owned(),
            action,
            coverage,
        })
    }
    pub fn execute(self) -> Result<Prepared, String> {
        match self.action {
            Open::Rename => Ok(Prepared::Rename { root: self.root }),
            Open::Declarations => {
                let session = Session::open(&self.root).map_err(|error| error.to_string())?;
                let rows = entries::entries(session.last_valid_schema())
                    .into_iter()
                    .map(declarations::Row::new)
                    .collect();
                Ok(Prepared::Declarations {
                    producer: declarations::producer_description(&session.registration),
                    root: self.root,
                    session: Some(Box::new(session)),
                    rows,
                })
            }
            Open::Coverage => {
                let (request, scene) = self.coverage.ok_or("Coverage was not captured.")?;
                Ok(coverage_run(self.root, &request, scene))
            }
            Open::Build => Ok(Prepared::Build {
                targets: builds::targets(&self.root)?,
                root: self.root,
            }),
            Open::Settings => {
                let session = settings_session::Session::open(&self.root)
                    .map_err(|error| error.to_string())?;
                let preview = text::pages(session.baseline());
                Ok(Prepared::Settings {
                    root: self.root,
                    session: Some(session),
                    preview,
                })
            }
        }
    }
}
impl Writer {
    pub fn accept_project_workspace(&mut self, prepared: &mut Prepared) -> Result<(), String> {
        let root = match prepared {
            Prepared::Declarations { root, .. }
            | Prepared::Coverage { root, .. }
            | Prepared::Build { root, .. }
            | Prepared::Settings { root, .. } => root,
            Prepared::Rename { root } => root,
        };
        let project = self
            .session
            .project_mut()
            .filter(|project| project.root() == root)
            .ok_or("The project changed while its workspace was opening.")?;
        let (files, _) = project.parts_mut();
        let screen = match prepared {
            Prepared::Rename { .. } => {
                self.workspaces
                    .rename
                    .choose_block(project.current().model().selected_block().ok().flatten());
                Screen::Rename
            }
            Prepared::Declarations {
                session,
                rows,
                producer,
                ..
            } => {
                if files.declarations.is_none() {
                    files.declarations = session.take().map(|session| *session);
                    self.workspaces.declarations.replace(std::mem::take(rows));
                    self.workspaces
                        .declarations
                        .describe_producer(std::mem::take(producer));
                }
                Screen::Declarations
            }
            Prepared::Coverage {
                scenes,
                scene,
                outcome,
                ..
            } => {
                let outcome = std::mem::replace(outcome, coverage::Outcome::Failed(String::new()));
                self.workspaces
                    .coverage
                    .accept(std::mem::take(scenes), scene.take(), outcome);
                Screen::Coverage
            }
            Prepared::Build { targets, .. } => {
                std::mem::swap(&mut files.builds.targets, targets);
                if files.builds.selected.as_ref().is_some_and(|selected| {
                    !files
                        .builds
                        .targets
                        .iter()
                        .any(|(asset, _)| asset == selected)
                }) {
                    files.builds.selected = None;
                }
                Screen::Build
            }
            Prepared::Settings {
                session, preview, ..
            } => {
                if files.settings.is_none() {
                    files.settings = session.take();
                    self.workspaces
                        .settings
                        .replace_preview(std::mem::take(preview));
                }
                Screen::Settings
            }
        };
        self.cancel_map_gesture();
        self.attention.leave_focus();
        self.workspaces.screen = screen;
        self.status = if screen == Screen::Coverage {
            self.workspaces.coverage.result()
        } else {
            "Ready".into()
        };
        Ok(())
    }
}

/// Runs the project's fixtures from the chosen scene, or the first one, off the interface thread.
fn coverage_run(
    root: PathBuf,
    request: &recite_writer_model::CoverageRequest,
    scene: Option<String>,
) -> Prepared {
    let found = recite_config::discover_project(&root)
        .map_err(recite_writer_session::FileError::from)
        .and_then(|report| {
            let manifest = report.manifest();
            let scenes = manifest.source().manifest().scenes.clone();
            let fixtures = manifest
                .find_fixtures()?
                .into_iter()
                .map(|fixture| recite_writer_model::ProjectFixture {
                    key: fixture.key().as_str().to_owned(),
                    path: fixture.path().to_owned(),
                })
                .collect::<Vec<_>>();
            Ok((scenes, fixtures))
        });
    let (scenes, fixtures) = match found {
        Ok(found) => found,
        Err(error) => {
            return Prepared::Coverage {
                root,
                scenes: Vec::new(),
                scene,
                outcome: coverage::Outcome::Unreadable(error.to_string()),
            };
        }
    };
    let choices = scenes
        .iter()
        .map(|scene| coverage::Scene {
            id: scene.id.clone(),
            name: scene.name().to_owned(),
            block: scene.block.clone(),
        })
        .collect();
    let chosen = scene
        .as_deref()
        .and_then(|id| scenes.iter().find(|candidate| candidate.id == id))
        .or_else(|| scenes.first())
        .cloned();
    let outcome = match &chosen {
        None => coverage::Outcome::NoScenes,
        Some(_) if fixtures.is_empty() => coverage::Outcome::NoFixtures,
        Some(chosen) => match request.run(&chosen.block, &scenes, &fixtures) {
            Ok(coverage) => coverage::Outcome::Ran(Box::new(coverage)),
            Err(error) => coverage::Outcome::Failed(error.to_string()),
        },
    };
    Prepared::Coverage {
        root,
        scene: chosen.map(|chosen| chosen.id),
        scenes: choices,
        outcome,
    }
}
