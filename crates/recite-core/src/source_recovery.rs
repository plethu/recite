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
    /// Every class, in declaration order.
    pub const ALL: [Self; 8] = [
        Self::AstStructure,
        Self::BlockDefinitions,
        Self::BlockReferences,
        Self::StableIds,
        Self::Metadata,
        Self::ConditionFunctions,
        Self::EffectFunctions,
        Self::InlineMarkup,
    ];

    const fn bit(self) -> u8 {
        1 << self as u8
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
    incomplete: u8,
}

impl SourceRecovery {
    /// Recovery evidence for a source file with no known gaps.
    #[must_use]
    pub const fn complete() -> Self {
        Self { incomplete: 0 }
    }

    /// Recovery evidence that supports no complete conclusions.
    #[must_use]
    pub const fn incomplete() -> Self {
        let mut recovery = Self::complete();
        let mut index = 0;
        while index < SourceRecoveryClass::ALL.len() {
            recovery.mark(SourceRecoveryClass::ALL[index]);
            index += 1;
        }
        recovery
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

    #[test]
    fn marking_one_class_leaves_the_others_complete() {
        let mut recovery = SourceRecovery::complete();
        recovery.mark(SourceRecoveryClass::Metadata);
        for class in SourceRecoveryClass::ALL {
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
        assert!(
            SourceRecoveryClass::ALL
                .iter()
                .all(|class| !incomplete.is_complete(*class))
        );
        assert_eq!(SourceRecovery::complete().merge(incomplete), incomplete);
    }
}
