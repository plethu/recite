use super::arguments::Detail;

diagnostic_contracts! {
    primary {
        CHANGED: Detail = ("RECITE_EXPORT001", "diagnostic-export-001");
        LEFT_OUT: Detail = ("RECITE_EXPORT002", "diagnostic-export-002");
    }
}
