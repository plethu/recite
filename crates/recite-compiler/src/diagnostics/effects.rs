use recite_core::{Diagnostic, DiagnosticCode, SourceSpan, ast::EffectMode};

use super::calls::{CallContract, CallDiagnostics};
use super::{compiler_diagnostic, diagnostic_contract, string_argument};

const UNSUPPORTED_EFFECT_MODE: DiagnosticCode = DiagnosticCode::new_static("RECITE_VALIDATE020");

pub(crate) const EFFECT_CALLS: CallDiagnostics = CallDiagnostics {
    noun: "effect",
    unknown_function: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE017"),
        presentation_id: "diagnostic-validate-017",
        help_id: Some("diagnostic-validate-017-help"),
    },
    wrong_arity: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE018"),
        presentation_id: "diagnostic-validate-018",
        help_id: Some("diagnostic-validate-018-help"),
    },
    wrong_argument_type: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE019"),
        presentation_id: "diagnostic-validate-019",
        help_id: None,
    },
    invalid_argument_value: CallContract {
        code: DiagnosticCode::new_static("RECITE_VALIDATE021"),
        presentation_id: "diagnostic-validate-021",
        help_id: Some("diagnostic-validate-021-help"),
    },
};

pub(crate) fn unsupported_effect_mode(
    function: &str,
    mode: EffectMode,
    span: SourceSpan,
) -> Diagnostic {
    let mode = display_effect_mode(mode);
    compiler_diagnostic(
        diagnostic_contract(&UNSUPPORTED_EFFECT_MODE, "diagnostic-validate-020"),
        format!("effect `{function}` does not support {mode} mode"),
        span,
        vec![
            ("function".to_owned(), string_argument(function)),
            ("mode".to_owned(), string_argument(mode)),
        ],
    )
    .with_help_presentation(super::auxiliary_presentation(
        "diagnostic-validate-020-help",
        [],
    ))
}

fn display_effect_mode(mode: EffectMode) -> &'static str {
    match mode {
        EffectMode::Deferred => "deferred",
        EffectMode::Immediate => "immediate",
        EffectMode::Blocking => "blocking",
    }
}
