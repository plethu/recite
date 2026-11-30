use recite_core::LocaleId;
use recite_runtime::DialogueSessionOptions;

use crate::adapter::AdapterResult;

pub(super) fn session_options(locale: Option<&str>) -> AdapterResult<DialogueSessionOptions> {
    let Some(locale) = locale.filter(|locale| !locale.is_empty()) else {
        return Ok(DialogueSessionOptions::new());
    };
    Ok(DialogueSessionOptions::new().with_locale(LocaleId::new(locale)?))
}
