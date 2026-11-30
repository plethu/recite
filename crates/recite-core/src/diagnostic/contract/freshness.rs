use super::arguments::{Asset, AssetSourcesCount, AssetVersionExpected};

diagnostic_contracts! {
    primary {
        STALE_SOURCE: AssetSourcesCount = ("RECITE_FRESH001", "diagnostic-fresh-001");
        STALE_SCHEMA: Asset = ("RECITE_FRESH002", "diagnostic-fresh-002");
        STALE_COMPILER: AssetVersionExpected = ("RECITE_FRESH003", "diagnostic-fresh-003");
        ADDED_SOURCE: AssetSourcesCount = ("RECITE_FRESH004", "diagnostic-fresh-004");
    }
}
