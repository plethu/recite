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
mod tests {
    use super::{SourceRecovery, SourceRecoveryClass};

    const CLASSES: [SourceRecoveryClass; 8] = [
        SourceRecoveryClass::AstStructure,
        SourceRecoveryClass::BlockDefinitions,
        SourceRecoveryClass::BlockReferences,
        SourceRecoveryClass::StableIds,
        SourceRecoveryClass::Metadata,
        SourceRecoveryClass::ConditionFunctions,
        SourceRecoveryClass::EffectFunctions,
        SourceRecoveryClass::InlineMarkup,
    ];

    #[test]
    fn every_class_has_its_own_bit() {
        let bits = CLASSES.map(SourceRecoveryClass::bit);
        let combined = bits.iter().fold(0, |all, bit| {
            assert_eq!(all & bit, 0, "bit {bit:#x} is shared");
            all | bit
        });
        assert_eq!(combined.count_ones() as usize, CLASSES.len());
    }

    #[test]
    fn marking_one_class_leaves_the_others_complete() {
        let mut recovery = SourceRecovery::complete();
        recovery.mark(SourceRecoveryClass::Metadata);
        for class in CLASSES {
            assert_eq!(
                recovery.is_complete(class),
                class != SourceRecoveryClass::Metadata,
                "{class:?}"
            );
        }
    }

    #[test]
    fn incomplete_and_merge_cover_every_class() {
        let incomplete = SourceRecovery::incomplete();
        assert!(CLASSES.iter().all(|class| !incomplete.is_complete(*class)));
        assert_eq!(SourceRecovery::complete().merge(incomplete), incomplete);
    }
}
