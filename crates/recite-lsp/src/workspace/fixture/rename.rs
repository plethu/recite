//! Finding and renaming the choices a project's fixtures list, beside their dialogue.

use std::collections::BTreeSet;
use std::path::Path;

use lsp_types::{
    Location, OneOf, OptionalVersionedTextDocumentIdentifier, Position, PrepareRenameResponse,
    Range, TextDocumentEdit, TextEdit, Uri,
};
use recite_compiler::authoring::{CancellationToken, FixtureSource, StableIdTarget};
use recite_config::Incomplete;
use recite_core::StableId;
use recite_ui::MsgId;

use super::OpenFixture;
use crate::paths::file_path_to_uri;
use crate::position::{PositionEncoding, source_range_to_lsp};
use crate::workspace::{LspWorkspace, RenameRefusal};

pub(in crate::workspace) struct ProjectFixture {
    pub(in crate::workspace) uri: Uri,
    pub(in crate::workspace) open_version: Option<i32>,
    pub(in crate::workspace) source: FixtureSource,
}

impl ProjectFixture {
    fn ranges_of(&self, id: &str, encoding: PositionEncoding) -> Vec<Range> {
        self.source
            .choices()
            .iter()
            .filter(|choice| choice.id == id)
            .filter_map(|choice| {
                source_range_to_lsp(self.source.source_index(), choice.range, encoding)
            })
            .collect()
    }
}

impl LspWorkspace {
    pub(in crate::workspace) fn prepare_fixture_rename(
        &self,
        fixture: &OpenFixture<'_>,
        position: Position,
        control: &CancellationToken,
    ) -> Option<PrepareRenameResponse> {
        let written = fixture.choice_at(position, self.encoding)?;
        let id = StableId::new(written.id.clone()).ok()?;
        self.dialogue(&fixture.partition, control)?
            .stable_id_occurrence(&StableIdTarget::Id(id))
            .ok()?;
        Some(PrepareRenameResponse::RangeWithPlaceholder {
            range: fixture.range(written.range, self.encoding)?,
            placeholder: written.id.clone(),
        })
    }

    /// Where the line or choice `target` selects is declared, and every fixture entry that lists
    /// it.
    pub(in crate::workspace) fn stable_id_references(
        &self,
        partition: &str,
        target: &StableIdTarget,
        include_declaration: bool,
        control: &CancellationToken,
    ) -> Option<Vec<Location>> {
        let dialogue = self.dialogue(partition, control)?;
        let occurrence = dialogue.stable_id_occurrence(target).ok()?;
        let mut locations = Vec::new();
        if include_declaration {
            let source = dialogue.document(occurrence.document())?.source_index();
            locations.push(Location {
                uri: self
                    .uri_for_document_key(partition, occurrence.document())?
                    .clone(),
                range: source_range_to_lsp(source, occurrence.field_range(), self.encoding)?,
            });
        }
        let (fixtures, _) = self.project_fixtures(partition);
        for fixture in fixtures {
            let ranges = fixture.ranges_of(occurrence.id().as_str(), self.encoding);
            locations.extend(ranges.into_iter().map(|range| Location {
                uri: fixture.uri.clone(),
                range,
            }));
        }
        Some(locations)
    }

    pub(in crate::workspace) fn fixture_renames(
        &self,
        partition: &str,
        from: &StableId,
        to: &StableId,
    ) -> Result<Vec<TextDocumentEdit>, RenameRefusal> {
        let (fixtures, unreadable) = self.project_fixtures(partition);
        if unreadable {
            return Err(self.refusal(MsgId::LspRenameIdFixtureUnreadable, []));
        }
        Ok(fixtures
            .into_iter()
            .filter_map(|fixture| {
                let ranges = fixture.ranges_of(from.as_str(), self.encoding);
                (!ranges.is_empty()).then(|| TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier {
                        uri: fixture.uri,
                        version: fixture.open_version,
                    },
                    edits: ranges
                        .into_iter()
                        .map(|range| {
                            OneOf::Left(TextEdit {
                                range,
                                new_text: to.to_string(),
                            })
                        })
                        .collect(),
                })
            })
            .collect())
    }

    /// The project's fixtures as they are now, an open buffer in place of its file, and whether
    /// any could not be read.
    pub(in crate::workspace) fn project_fixtures(
        &self,
        partition: &str,
    ) -> (Vec<ProjectFixture>, bool) {
        let Some(manifest) = self.saved.manifest_for_partition(partition) else {
            return (Vec::new(), false);
        };
        let mut open = BTreeSet::<&Path>::new();
        let mut fixtures = Vec::new();
        for document in self.documents.documents() {
            let Some(path) = document.identity().saved_path.as_deref() else {
                continue;
            };
            let owner = self.saved.fixture_owner(path);
            if owner.is_some_and(|(owner, _)| owner.project_root() == manifest.project_root())
                && open.insert(path)
            {
                fixtures.push(ProjectFixture {
                    uri: document.identity().uri.clone(),
                    open_version: Some(document.version()),
                    source: FixtureSource::read(document.shared_text()),
                });
            }
        }
        let saved = manifest.find_fixtures();
        let mut unreadable = saved.is_err();
        for file in saved.unwrap_or_else(Incomplete::into_readable) {
            if open.contains(file.path()) {
                continue;
            }
            match (
                file_path_to_uri(file.path()),
                recite_core::read_text(file.path()),
            ) {
                (Some(uri), Ok(text)) => fixtures.push(ProjectFixture {
                    uri,
                    open_version: None,
                    source: FixtureSource::read(text),
                }),
                _ => unreadable = true,
            }
        }
        fixtures.sort_by(|left, right| left.uri.as_str().cmp(right.uri.as_str()));
        (fixtures, unreadable)
    }
}
