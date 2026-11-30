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
