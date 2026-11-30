use std::collections::BTreeMap;

use recite_core::{SourceRecovery, SourceRecoveryClass, ast::SourceFile};

/// Whether a source-file summary is complete enough for one validation class.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationCompleteness {
    /// The summary contains all information needed for this validation class.
    Complete,
    /// The summary may be useful for recovery, but must not contribute to this
    /// validation class or its project-wide index.
    Incomplete,
}

impl ValidationCompleteness {
    #[must_use]
    pub const fn is_complete(self) -> bool {
        matches!(self, Self::Complete)
    }
}

/// A source file's participation in compiler validation and project indexes.
///
/// Each class is independent because an editor may recover one part of a
/// malformed document while another part remains incomplete. Incomplete
/// classes are suppressed at the validation boundary rather than being
/// validated and filtered from the resulting diagnostics.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidationParticipation {
    recovery: SourceRecovery,
}

impl ValidationParticipation {
    /// Participation for a fully parsed and lowered source file.
    #[must_use]
    pub const fn all_complete() -> Self {
        Self::from_recovery(SourceRecovery::complete())
    }

    /// Participation for a summary with no complete validation classes.
    #[must_use]
    pub const fn all_incomplete() -> Self {
        Self::from_recovery(SourceRecovery::incomplete())
    }

    /// Participation that admits exactly the classes parsing and lowering
    /// recovered completely.
    #[must_use]
    pub const fn from_recovery(recovery: SourceRecovery) -> Self {
        Self { recovery }
    }

    #[must_use]
    pub const fn completeness(self, class: SourceRecoveryClass) -> ValidationCompleteness {
        if self.recovery.is_complete(class) {
            ValidationCompleteness::Complete
        } else {
            ValidationCompleteness::Incomplete
        }
    }

    #[must_use]
    pub const fn ast_structure(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::AstStructure)
    }

    #[must_use]
    pub const fn block_definitions(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::BlockDefinitions)
    }

    #[must_use]
    pub const fn block_references(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::BlockReferences)
    }

    #[must_use]
    pub const fn stable_ids(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::StableIds)
    }

    #[must_use]
    pub const fn metadata(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::Metadata)
    }

    #[must_use]
    pub const fn condition_functions(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::ConditionFunctions)
    }

    #[must_use]
    pub const fn effect_functions(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::EffectFunctions)
    }

    #[must_use]
    pub const fn inline_markup(self) -> ValidationCompleteness {
        self.completeness(SourceRecoveryClass::InlineMarkup)
    }

    /// Excludes one class from validation and project indexes.
    #[must_use]
    pub const fn with_incomplete(mut self, class: SourceRecoveryClass) -> Self {
        self.recovery.mark(class);
        self
    }

    pub(crate) const fn merge(self, other: Self) -> Self {
        Self::from_recovery(self.recovery.merge(other.recovery))
    }
}

impl Default for ValidationParticipation {
    fn default() -> Self {
        Self::all_complete()
    }
}

/// A borrowed source file paired with the completeness of its recoverable
/// compiler summary.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValidationInput<'a> {
    source_file: &'a SourceFile,
    participation: ValidationParticipation,
}

impl<'a> ValidationInput<'a> {
    #[must_use]
    pub const fn new(source_file: &'a SourceFile, participation: ValidationParticipation) -> Self {
        Self {
            source_file,
            participation,
        }
    }

    #[must_use]
    pub const fn all_complete(source_file: &'a SourceFile) -> Self {
        Self::new(source_file, ValidationParticipation::all_complete())
    }

    #[must_use]
    pub const fn source_file(&self) -> &'a SourceFile {
        self.source_file
    }

    #[must_use]
    pub const fn participation(&self) -> ValidationParticipation {
        self.participation
    }
}

pub(crate) fn aggregate_participation<'a>(
    source_files: &[ValidationInput<'a>],
) -> BTreeMap<&'a str, ValidationParticipation> {
    let mut effective = BTreeMap::new();
    for source_file in source_files {
        let path = source_file.source_file().path.as_str();
        effective
            .entry(path)
            .and_modify(|participation: &mut ValidationParticipation| {
                *participation = participation.merge(source_file.participation())
            })
            .or_insert(source_file.participation());
    }
    effective
}
