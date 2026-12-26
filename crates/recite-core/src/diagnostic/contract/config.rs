use super::arguments::Detail;

diagnostic_contracts! {
    primary {
        MISSING_MANIFEST: Detail = ("RECITE_CONFIG101", "diagnostic-config-101");
        MANIFEST_READ: Detail = ("RECITE_CONFIG102", "diagnostic-config-102");
        MANIFEST_MALFORMED: Detail = ("RECITE_CONFIG103", "diagnostic-config-103");
        MANIFEST_VERSION: Detail = ("RECITE_CONFIG104", "diagnostic-config-104");
        INVALID_ROOT: Detail = ("RECITE_CONFIG105", "diagnostic-config-105");
        INVALID_EXCLUDE: Detail = ("RECITE_CONFIG106", "diagnostic-config-106");
        ROOT_MISSING: Detail = ("RECITE_CONFIG107", "diagnostic-config-107");
        ROOT_READ: Detail = ("RECITE_CONFIG108", "diagnostic-config-108");
        ROOT_OUTSIDE_PROJECT: Detail = ("RECITE_CONFIG109", "diagnostic-config-109");
        DUPLICATE_ROOT: Detail = ("RECITE_CONFIG110", "diagnostic-config-110");
        OVERLAPPING_ROOT: Detail = ("RECITE_CONFIG111", "diagnostic-config-111");
        DISCOVERY_READ: Detail = ("RECITE_CONFIG112", "diagnostic-config-112");
        NON_UTF8_PATH: Detail = ("RECITE_CONFIG113", "diagnostic-config-113");
        FILE_OUTSIDE_PROJECT: Detail = ("RECITE_CONFIG114", "diagnostic-config-114");
        NON_UTF8_SOURCE: Detail = ("RECITE_CONFIG115", "diagnostic-config-115");
        ROOT_NOT_DIRECTORY: Detail = ("RECITE_CONFIG116", "diagnostic-config-116");
        INVALID_DOCUMENT_KEY: Detail = ("RECITE_CONFIG117", "diagnostic-config-117");
        INVALID_CATALOG: Detail = ("RECITE_CONFIG118", "diagnostic-config-118");
        INVALID_FIXTURE: Detail = ("RECITE_CONFIG119", "diagnostic-config-119");
        SCHEMA_OUTSIDE_PROJECT: Detail = ("RECITE_CONFIG120", "diagnostic-config-120");
    }
}
