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
