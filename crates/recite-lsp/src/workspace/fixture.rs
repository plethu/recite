//! Runtime fixtures: the choice IDs they list, read against the project's dialogue.

mod rename;

use std::collections::BTreeSet;

use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Documentation,
    GotoDefinitionResponse, Hover, HoverContents, InlayHint, InlayHintLabel, Location,
    MarkupContent, MarkupKind, Position, Range, TextEdit, Uri,
};
use recite_compiler::authoring::{
    AuthoringQuery, CancellationToken, FixtureSource, OfferedChoice, SourceRange, WrittenId,
};
use recite_config::ProjectManifest;
use recite_core::project::ProjectScene;
use recite_core::{Diagnostic, SourcePosition};
use recite_ui::MsgId;

use super::LspWorkspace;
use crate::documents::OpenDocument;
use crate::paths::stable_path_identity;
use crate::position::{
    PositionEncoding, document_span_to_range, indexed_lsp_position_to_source, source_range_to_lsp,
};

pub(super) struct OpenFixture<'a> {
    pub(super) partition: String,
    manifest: &'a ProjectManifest,
    key: String,
    source: FixtureSource,
}

impl OpenFixture<'_> {
    pub(super) fn choice_at(
        &self,
        position: Position,
        encoding: PositionEncoding,
    ) -> Option<&WrittenId> {
        let position =
            indexed_lsp_position_to_source(self.source.source_index(), position, encoding)?;
        self.source
            .choices()
            .iter()
            .find(|choice| choice.range.start() <= position && position <= choice.range.end())
    }

    fn scene(&self) -> Option<&ProjectScene> {
        self.source
            .scene_in(&self.manifest.source().manifest().scenes)
    }

    fn range(&self, range: SourceRange, encoding: PositionEncoding) -> Option<Range> {
        source_range_to_lsp(self.source.source_index(), range, encoding)
    }
}

impl LspWorkspace {
    pub(super) fn open_fixture(&self, uri: &Uri) -> Option<OpenFixture<'_>> {
        self.fixture(self.documents.document(uri)?)
    }

    fn fixture(&self, document: &OpenDocument) -> Option<OpenFixture<'_>> {
        let path = document.identity().saved_path.as_deref()?;
        let (manifest, key) = self.saved.fixture_owner(path)?;
        Some(OpenFixture {
            partition: stable_path_identity(manifest.project_root()),
            manifest,
            key,
            source: FixtureSource::read(document.shared_text()),
        })
    }

    pub(super) fn fixture_diagnostics(&self, document: &OpenDocument) -> Vec<Diagnostic> {
        let Some(fixture) = self.fixture(document) else {
            return Vec::new();
        };
        let Some(partition) = self.partition(&fixture.partition) else {
            return Vec::new();
        };
        partition
            .kernel
            .snapshot()
            .query(&self.control)
            .fixture_checker()
            .map(|mut checker| {
                let scenes = &fixture.manifest.source().manifest().scenes;
                checker.check(&fixture.key, &fixture.source, scenes)
            })
            .unwrap_or_default()
    }

    pub(super) fn fixture_completion(
        &self,
        fixture: &OpenFixture<'_>,
        position: Position,
        control: &CancellationToken,
    ) -> Option<CompletionResponse> {
        let written = fixture.choice_at(position, self.encoding)?;
        let range = fixture.range(written.range, self.encoding)?;
        let dialogue = self.dialogue(&fixture.partition, control)?;
        let start = fixture.scene().map(|scene| scene.block.as_str());
        let items = dialogue
            .choices_from(start)
            .into_iter()
            .enumerate()
            .map(|(order, choice)| CompletionItem {
                kind: Some(CompletionItemKind::REFERENCE),
                // Clients sort by label unless told otherwise, and a generated ID's is random.
                sort_text: Some(format!("{order:06}")),
                filter_text: Some(format!("{} {}", choice.id, choice.text)),
                detail: Some(choice.text),
                documentation: choice.line.map(Documentation::String),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range,
                    new_text: choice.id.clone(),
                })),
                label: choice.id,
                ..CompletionItem::default()
            })
            .collect();
        Some(CompletionResponse::Array(items))
    }

    pub(super) fn fixture_hover(
        &self,
        fixture: &OpenFixture<'_>,
        position: Position,
        control: &CancellationToken,
    ) -> Option<Hover> {
        let written = fixture.choice_at(position, self.encoding)?;
        let OfferedChoice {
            text,
            line,
            block,
            document,
            ..
        } = self.offered_choice(&fixture.partition, &written.id, control)?;
        let block = block.as_str().to_owned();
        let file = document.as_str().to_owned();
        let value = match line {
            Some(line) => self.ui_catalog.format_pairs(
                MsgId::LspHoverFixtureReply,
                [
                    ("text", text),
                    ("line", line),
                    ("block", block),
                    ("file", file),
                ],
            ),
            None => self.ui_catalog.format_pairs(
                MsgId::LspHoverFixtureChoice,
                [("text", text), ("block", block), ("file", file)],
            ),
        };
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::PlainText,
                value,
            }),
            range: fixture.range(written.range, self.encoding),
        })
    }

    pub(super) fn fixture_inlay_hints(
        &self,
        fixture: &OpenFixture<'_>,
        range: Range,
        control: &CancellationToken,
    ) -> Option<Vec<InlayHint>> {
        let shown = fixture
            .source
            .choices()
            .iter()
            .filter_map(|choice| {
                let written = fixture.range(choice.range, self.encoding)?;
                (range.start.line <= written.end.line && written.start.line <= range.end.line)
                    .then_some((choice, written))
            })
            .collect::<Vec<_>>();
        let ids = shown.iter().map(|(choice, _)| choice.id.as_str()).collect();
        let offered = self
            .dialogue(&fixture.partition, control)?
            .choices_named(&ids);
        let hints = shown
            .into_iter()
            .filter_map(|(choice, written)| {
                let text = &offered.get(&choice.id)?.text;
                Some(InlayHint {
                    position: self.after_closing_quote(fixture, choice.range.end(), written.end),
                    label: InlayHintLabel::String(
                        text.split_whitespace().collect::<Vec<_>>().join(" "),
                    ),
                    kind: None,
                    text_edits: None,
                    tooltip: None,
                    padding_left: Some(true),
                    padding_right: None,
                    data: None,
                })
            })
            .collect();
        Some(hints)
    }

    fn after_closing_quote(
        &self,
        fixture: &OpenFixture<'_>,
        end: SourcePosition,
        inside: Position,
    ) -> Position {
        SourcePosition::new(end.line(), end.column().saturating_add(1))
            .ok()
            .and_then(|after| fixture.range(SourceRange::new(after, after), self.encoding))
            .map_or(inside, |after| after.start)
    }

    pub(super) fn fixture_definition(
        &self,
        fixture: &OpenFixture<'_>,
        position: Position,
        control: &CancellationToken,
    ) -> Option<GotoDefinitionResponse> {
        let written = fixture.choice_at(position, self.encoding)?;
        let choice = self.offered_choice(&fixture.partition, &written.id, control)?;
        let source = self
            .partition(&fixture.partition)?
            .kernel
            .snapshot()
            .document(&choice.document)?;
        Some(GotoDefinitionResponse::Scalar(Location {
            uri: self
                .uri_for_document_key(&fixture.partition, &choice.document)?
                .clone(),
            range: document_span_to_range(source, &choice.span, self.encoding),
        }))
    }

    fn offered_choice(
        &self,
        partition: &str,
        id: &str,
        control: &CancellationToken,
    ) -> Option<OfferedChoice> {
        self.dialogue(partition, control)?
            .choices_named(&BTreeSet::from([id]))
            .remove(id)
    }

    fn dialogue<'a>(
        &'a self,
        partition: &str,
        control: &'a CancellationToken,
    ) -> Option<AuthoringQuery<'a>> {
        Some(self.partition(partition)?.kernel.snapshot().query(control))
    }
}
