use super::super::arguments::{Name, NameCharacter};

diagnostic_contracts! {
    primary(explained) {
        REFUSED_LATER: NameCharacter = ("RECITE_VALIDATE061", "diagnostic-validate-061");
        REFUSED_LATER_NOT_NORMALIZED: Name =
            ("RECITE_VALIDATE061", "diagnostic-validate-061-not-normalized");
    }
    auxiliary {
        REFUSED_LATER_HELP: () = "diagnostic-validate-061-help";
        REFUSED_LATER_NOT_NORMALIZED_HELP: () = "diagnostic-validate-061-not-normalized-help";
    }
}
