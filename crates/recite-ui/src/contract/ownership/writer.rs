// Prose findings and their fixes in the native Writer.
macro_rules! writer_prose_message_ids {
    () => {
        MsgId::WriterProseReplace
        | MsgId::WriterProseAddWord
        | MsgId::WriterProseApplied
        | MsgId::WriterProseStale
        | MsgId::WriterProseDraftPending
        | MsgId::WriterProseBusy
        | MsgId::WriterProseWordAdded
        | MsgId::WriterProseWordListed
        | MsgId::WriterProseDictionaryFailed
        | MsgId::WriterProseSpelling
        | MsgId::WriterProseNote
        | MsgId::WriterProseCount
        | MsgId::WriterFindingMark
        | MsgId::WriterFindingRow
        | MsgId::WriterFindingCount
        | MsgId::WriterFindingSaves
        | MsgId::WriterFindingTranslation
        | MsgId::WriterFindingProject
        | MsgId::WriterFindingProjectHelp
        | MsgId::WriterFindingProjectCount
        | MsgId::WriterFindingMore
        | MsgId::WriterReleaseHeading
        | MsgId::WriterReleaseOffer
        | MsgId::WriterReleaseField
        | MsgId::WriterReleaseReview
        | MsgId::WriterReleaseSet
        | MsgId::WriterReleaseHelp
        | MsgId::WriterReleaseChange
        | MsgId::WriterReleaseApply
        | MsgId::WriterImportPlayable
        | MsgId::WriterImportNeedsRepair
        | MsgId::WriterImportRepairHelp
        | MsgId::WriterImportSaveForRepair
        | MsgId::WriterImportSavedForRepair
    };
}

// A plural form's label and spoken name in the native Writer's translation entry.
macro_rules! writer_plural_message_ids {
    () => {
        MsgId::WriterPluralForm
            | MsgId::WriterPluralCategory
            | MsgId::WriterPluralAndMore
            | MsgId::WriterPluralRange
    };
}

// The native Writer's declarations sheet and the schema source behind it.
macro_rules! writer_declaration_message_ids {
    () => {
        MsgId::WriterDeclarations
            | MsgId::WriterUnknownProducer
            | MsgId::WriterDeclarationCondition
            | MsgId::WriterDeclarationEffect
            | MsgId::WriterDeclarationSpeaker
            | MsgId::WriterDeclarationRegistry
            | MsgId::WriterDeclarationInput
            | MsgId::WriterDeclarationSourceDetails
            | MsgId::WriterBindSource
            | MsgId::WriterEditDeclarationSource
            | MsgId::WriterGenerateSchema
            | MsgId::WriterSchemaCurrent
            | MsgId::WriterSchemaStale
            | MsgId::WriterSchemaReadOnly
            | MsgId::WriterBrowseSchema
    };
}
