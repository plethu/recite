use super::arguments::{BlockCountLanguages, Languages};

diagnostic_contracts! {
    primary {
        BLOCK: BlockCountLanguages = ("RECITE_TRANSLATION001", "diagnostic-translation-001");
    }
    auxiliary {
        ENTRY_RELATED: Languages = "diagnostic-translation-001-related";
    }
}
