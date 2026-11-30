/// A compiler-relevant class whose source recovery may be incomplete.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SourceRecoveryClass {
    AstStructure,
    BlockDefinitions,
    BlockReferences,
    StableIds,
    Metadata,
    ConditionFunctions,
    EffectFunctions,
    InlineMarkup,
}

impl SourceRecoveryClass {
    /// The class's bit in [`SourceRecovery`]. The exhaustive match makes a
    /// new class choose its bit explicitly.
    const fn bit(self) -> u16 {
        match self {
            Self::AstStructure => 1 << 0,
            Self::BlockDefinitions => 1 << 1,
            Self::BlockReferences => 1 << 2,
            Self::StableIds => 1 << 3,
            Self::Metadata => 1 << 4,
            Self::ConditionFunctions => 1 << 5,
            Self::EffectFunctions => 1 << 6,
            Self::InlineMarkup => 1 << 7,
        }
    }
}

/// Typed structural evidence produced by parsing and lowering recovery: the
/// set of [`SourceRecoveryClass`]es that are incomplete.
///
/// A class is incomplete only when the parser or lowerer could not prove that
/// it saw every source construct relevant to that class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct SourceRecovery {
    incomplete: u16,
}

impl SourceRecovery {
    /// Recovery evidence for a source file with no known gaps.
    #[must_use]
    pub const fn complete() -> Self {
        Self { incomplete: 0 }
    }

    /// Recovery evidence that supports no complete conclusions. Every bit is
    /// set, so a class added later is incomplete here without further edits.
    #[must_use]
    pub const fn incomplete() -> Self {
        Self {
            incomplete: u16::MAX,
        }
    }

    /// Whether recovery saw every source construct relevant to `class`.
    #[must_use]
    pub const fn is_complete(self, class: SourceRecoveryClass) -> bool {
        self.incomplete & class.bit() == 0
    }

    /// Marks one class as unable to support sound complete conclusions.
    pub const fn mark(&mut self, class: SourceRecoveryClass) {
        self.incomplete |= class.bit();
    }

    /// Combines evidence: a class is complete only when complete in both.
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        Self {
            incomplete: self.incomplete | other.incomplete,
        }
    }
}

impl Default for SourceRecovery {
    fn default() -> Self {
        Self::complete()
    }
}

#[cfg(test)]
mod tests;
