use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use recite_core::{
    Diagnostic, SourceSpan,
    ast::{Block, SourceFile},
    schema::ProjectSchema,
};

use super::incremental::ValidationPhase;
use super::lookalike::Lookalikes;
use super::participation::{
    ValidationCompleteness, ValidationInput, ValidationParticipation, aggregate_participation,
};
use super::project::{
    collect_blocks, first_source_span, first_validation_source_span,
    sort_validation_source_files_in_project_order,
};
use super::suggest::Names;
use crate::diagnostics;

/// What a check knows of the project's schema.
#[derive(Clone, Copy)]
pub(crate) enum SchemaEvidence<'a> {
    /// The project has none.
    Absent,
    /// The project may have one, but it couldn't be loaded.
    Unavailable,
    Loaded(&'a ProjectSchema),
}

impl<'a> SchemaEvidence<'a> {
    pub(crate) fn loaded(self) -> Option<&'a ProjectSchema> {
        match self {
            Self::Loaded(schema) => Some(schema),
            Self::Absent | Self::Unavailable => None,
        }
    }
}

impl<'a> From<Option<&'a ProjectSchema>> for SchemaEvidence<'a> {
    fn from(schema: Option<&'a ProjectSchema>) -> Self {
        schema.map_or(Self::Absent, Self::Loaded)
    }
}

pub(crate) struct Validator<'a> {
    pub(super) phase: ValidationPhase,
    pub(super) stable_ids_complete: bool,
    pub(crate) source_files: Vec<ValidationInput<'a>>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(super) schema: SchemaEvidence<'a>,
    pub(super) project_complete: bool,
    pub(super) participation: super::participation::ValidationParticipation,
    pub(super) blocks: BTreeMap<&'a str, BTreeSet<&'a str>>,
    pub(super) block_suggestions: BTreeMap<&'a str, Names<'a>>,
    pub(super) effective_participation: BTreeMap<&'a str, ValidationParticipation>,
    pub(super) source_paths: BTreeMap<&'a str, SourceSpan>,
    pub(super) block_ids: BTreeMap<(&'a str, &'a str), &'a SourceSpan>,
    pub(super) compiled_block_ids: BTreeMap<&'a str, (&'a str, &'a SourceSpan)>,
    pub(super) line_ids: Option<BTreeSet<&'a str>>,
    pub(super) localisable_ids: BTreeMap<&'a str, &'a SourceSpan>,
    pub(super) first_default: Option<&'a Block>,
    pub(super) default_count: usize,
    pub(super) markup_lookalikes: OnceCell<Lookalikes<'a>>,
}

impl<'a> Validator<'a> {
    pub(crate) fn new(
        source_files: impl IntoIterator<Item = ValidationInput<'a>>,
        schema: Option<&'a ProjectSchema>,
        project_complete: bool,
    ) -> Self {
        Self::for_phase(
            source_files,
            schema.into(),
            project_complete,
            ValidationPhase::Complete,
        )
    }
    pub(super) fn for_phase(
        source_files: impl IntoIterator<Item = ValidationInput<'a>>,
        schema: SchemaEvidence<'a>,
        project_complete: bool,
        phase: ValidationPhase,
    ) -> Self {
        let mut source_files = source_files.into_iter().collect::<Vec<_>>();
        sort_validation_source_files_in_project_order(&mut source_files);
        let effective_participation = aggregate_participation(&source_files);
        let blocks = if phase == ValidationPhase::Local {
            BTreeMap::new()
        } else {
            collect_blocks(&source_files, &effective_participation)
        };

        Self {
            stable_ids_complete: effective_participation
                .values()
                .all(|p| p.stable_ids().is_complete()),
            phase,
            source_files,
            diagnostics: Vec::new(),
            schema,
            project_complete,
            participation: ValidationParticipation::all_complete(),
            blocks,
            block_suggestions: BTreeMap::new(),
            effective_participation,
            source_paths: BTreeMap::new(),
            block_ids: BTreeMap::new(),
            compiled_block_ids: BTreeMap::new(),
            line_ids: None,
            localisable_ids: BTreeMap::new(),
            first_default: None,
            default_count: 0,
            markup_lookalikes: OnceCell::new(),
        }
    }
    #[cfg(feature = "bench-support")]
    pub(crate) fn for_block_reference_probe(source_files: &'a [SourceFile]) -> Self {
        let mut source_files = source_files
            .iter()
            .map(ValidationInput::all_complete)
            .collect::<Vec<_>>();
        sort_validation_source_files_in_project_order(&mut source_files);
        let effective_participation = aggregate_participation(&source_files);
        let blocks = collect_blocks(&source_files, &effective_participation);
        Self {
            source_files,
            blocks,
            effective_participation,
            ..Self::empty_probe_state(None)
        }
    }
    #[cfg(feature = "bench-support")]
    pub(crate) fn for_localisable_id_probe(source_files: &'a [SourceFile]) -> Self {
        let mut source_files = source_files
            .iter()
            .map(ValidationInput::all_complete)
            .collect::<Vec<_>>();
        sort_validation_source_files_in_project_order(&mut source_files);
        Self {
            source_files,
            ..Self::empty_probe_state(None)
        }
    }
    #[cfg(feature = "bench-support")]
    pub(crate) fn for_markup_probe(
        source_files: &'a [SourceFile],
        schema: &'a ProjectSchema,
    ) -> Self {
        let mut source_files = source_files
            .iter()
            .map(ValidationInput::all_complete)
            .collect::<Vec<_>>();
        sort_validation_source_files_in_project_order(&mut source_files);
        Self {
            source_files,
            ..Self::empty_probe_state(Some(schema))
        }
    }
    #[cfg(feature = "bench-support")]
    fn empty_probe_state(schema: Option<&'a ProjectSchema>) -> Self {
        Self {
            phase: ValidationPhase::Complete,
            stable_ids_complete: true,
            source_files: Vec::new(),
            diagnostics: Vec::new(),
            schema: schema.into(),
            project_complete: true,
            participation: ValidationParticipation::all_complete(),
            blocks: BTreeMap::new(),
            block_suggestions: BTreeMap::new(),
            effective_participation: BTreeMap::new(),
            source_paths: BTreeMap::new(),
            block_ids: BTreeMap::new(),
            compiled_block_ids: BTreeMap::new(),
            line_ids: None,
            localisable_ids: BTreeMap::new(),
            first_default: None,
            default_count: 0,
            markup_lookalikes: OnceCell::new(),
        }
    }
    pub(super) fn validate(&mut self) {
        for source_file in self.source_files.clone() {
            self.validate_source_file(source_file);
        }

        let all_block_definitions_complete = self.source_files.iter().all(|source_file| {
            self.effective_participation
                .get(source_file.source_file().path.as_str())
                .is_some_and(|participation| {
                    participation.block_definitions() == ValidationCompleteness::Complete
                })
        });
        if self.phase != ValidationPhase::Local
            && self.project_complete
            && self.default_count == 0
            && !self.source_files.is_empty()
            && all_block_definitions_complete
        {
            self.diagnostics.push(diagnostics::missing_default_block(
                first_validation_source_span(&self.source_files),
            ));
        }
    }
    pub(super) fn validate_source_file(&mut self, input: ValidationInput<'a>) {
        let source_file = input.source_file();
        self.participation = self
            .effective_participation
            .get(source_file.path.as_str())
            .copied()
            .unwrap_or_else(|| input.participation());
        if self.phase != ValidationPhase::Local {
            self.validate_source_path(source_file);
        }
        if self.phase == ValidationPhase::Project {
            self.validate_project_statements(input);
            return;
        }

        for block in &source_file.blocks {
            self.validate_block(source_file, block);
            for statement in &block.statements {
                self.validate_statement_with_block(
                    source_file,
                    statement,
                    block
                        .default_speaker
                        .as_ref()
                        .map(|speaker| speaker.as_str()),
                );
            }
        }
    }
    pub(super) fn validate_source_path(&mut self, source_file: &'a SourceFile) {
        if !self.project_complete {
            return;
        }
        let span = first_source_span(std::iter::once(source_file));
        if let Some(first_span) = self.source_paths.get(source_file.path.as_str()) {
            self.diagnostics.push(diagnostics::duplicate_source_path(
                source_file,
                first_span.clone(),
            ));
        } else {
            self.source_paths.insert(source_file.path.as_str(), span);
        }
    }
}
