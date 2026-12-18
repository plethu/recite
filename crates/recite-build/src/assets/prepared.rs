//! A project's dialogue inputs read and fingerprinted, before the compile.

use std::path::Path;

use recite_compiler::authoring::{BuildControl, BuildFailure};
use recite_config::ProjectDiscoveryReport;

use super::checkout::RevisionCheckout;
use super::{AssetError, DialogueBuild, build_failure, checkpoint, prepare, rejected};
use crate::ProjectBuildRequest;
use crate::preparation::SourceCheck;

/// A project's dialogue inputs, read and fingerprinted but not compiled, so two projects can be
/// compared before either is built.
pub struct PreparedDialogue<'a> {
    project: Project<'a>,
    /// None when the project declares no scenes.
    request: Option<ProjectBuildRequest>,
}

enum Project<'a> {
    Discovered(&'a ProjectDiscoveryReport),
    /// A checkout is removed when dropped, so it lives as long as its discovery.
    Revision {
        discovery: Box<ProjectDiscoveryReport>,
        checkout: RevisionCheckout,
    },
}

impl Project<'_> {
    fn discovery(&self) -> &ProjectDiscoveryReport {
        match self {
            Self::Discovered(discovery) => discovery,
            Self::Revision { discovery, .. } => discovery,
        }
    }
}

impl<'a> PreparedDialogue<'a> {
    /// The inputs of an already discovered project. Its sources are checked when it is built.
    pub fn new(
        discovery: &'a ProjectDiscoveryReport,
        control: &BuildControl,
    ) -> Result<Self, AssetError> {
        let request = prepare(discovery, control, SourceCheck::ByBuild)?;
        Ok(Self {
            project: Project::Discovered(discovery),
            request,
        })
    }

    /// Whether both projects compile the same inputs, and so build the same dialogue.
    #[must_use]
    pub fn same_inputs(&self, other: &PreparedDialogue<'_>) -> bool {
        match (&self.request, &other.request) {
            (Some(this), Some(other)) => {
                this.build_request().fingerprints() == other.build_request().fingerprints()
            }
            (None, None) => true,
            _ => false,
        }
    }

    /// The dialogue, built once in memory without writing output. `control` is checked between
    /// build stages. None when the project declares no scenes.
    pub fn build(self, control: &BuildControl) -> Result<Option<DialogueBuild>, AssetError> {
        let Self { project, request } = self;
        let built = build(project.discovery(), request, control);
        match project {
            Project::Discovered(_) => built,
            Project::Revision { checkout, .. } => built.map_err(|error| checkout.attach(error)),
        }
    }
}

impl PreparedDialogue<'static> {
    /// The inputs of the project at `project` as it was at `reference`, checked out into a
    /// temporary directory that is removed when this is dropped.
    pub fn at_revision(
        project: &Path,
        reference: &str,
        control: &BuildControl,
    ) -> Result<Self, AssetError> {
        let checkout = RevisionCheckout::new(project, reference)?;
        let prepared = checkout.discover().and_then(|discovery| {
            let request = prepare(&discovery, control, SourceCheck::ByBuild)?;
            Ok((discovery, request))
        });
        let (discovery, request) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => return Err(checkout.attach(error)),
        };
        Ok(Self {
            project: Project::Revision {
                discovery: Box::new(discovery),
                checkout,
            },
            request,
        })
    }
}

fn build(
    discovery: &ProjectDiscoveryReport,
    request: Option<ProjectBuildRequest>,
    control: &BuildControl,
) -> Result<Option<DialogueBuild>, AssetError> {
    let Some(mut request) = request else {
        return Ok(None);
    };
    let assets = request
        .targets()
        .iter()
        .map(|target| target.asset_id().to_owned())
        .collect::<Vec<_>>();
    let Some(first) = assets.first() else {
        return Ok(None);
    };
    // Every source is still an input, so references across scenes are still checked.
    let selected = request.select_asset(first);
    debug_assert!(selected, "the first target is one of the request's targets");
    let dialogue = match crate::engine::dialogue(&request, control) {
        Ok(dialogue) => dialogue,
        // The sources weren't checked before the compile; preparing again checks them, so a
        // malformed project reports what a checked preparation reports.
        Err(BuildFailure::Diagnostics { diagnostics }) => {
            prepare(discovery, control, SourceCheck::BeforeBuild)?;
            return Err(rejected(discovery, diagnostics));
        }
        Err(failure) => return Err(build_failure(discovery, failure)),
    };
    checkpoint(control)?;
    Ok(dialogue.map(|dialogue| DialogueBuild { dialogue, assets }))
}
