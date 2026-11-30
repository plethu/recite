use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::effects as effects_contracts;
use recite_core::{Diagnostic, SourceSpan, ast::EffectMode};

use super::calls::{CallContract, CallDiagnostics};

pub(crate) static EFFECT_CALLS: CallDiagnostics = CallDiagnostics {
    noun: "effect",
    unknown_function: CallContract {
        contract: &effects_contracts::UNKNOWN_FUNCTION,
        help: Some(&effects_contracts::UNKNOWN_FUNCTION_HELP),
    },
    wrong_arity: CallContract {
        contract: &effects_contracts::WRONG_ARITY,
        help: Some(&effects_contracts::WRONG_ARITY_HELP),
    },
    wrong_argument_type: CallContract {
        contract: &effects_contracts::WRONG_ARGUMENT_TYPE,
        help: None,
    },
    invalid_argument_value: CallContract {
        contract: &effects_contracts::INVALID_ARGUMENT_VALUE,
        help: Some(&effects_contracts::INVALID_ARGUMENT_VALUE_HELP),
    },
};

pub(crate) fn unsupported_effect_mode(
    function: &str,
    mode: EffectMode,
    span: SourceSpan,
) -> Diagnostic {
    let mode = display_effect_mode(mode);
    effects_contracts::UNSUPPORTED_MODE
        .error(
            format!("effect `{function}` does not support {mode} mode"),
            span,
            arguments::FunctionMode {
                function: function.into(),
                mode: mode.into(),
            },
        )
        .with_help_presentation(effects_contracts::UNSUPPORTED_MODE_HELP.presentation(()))
}

fn display_effect_mode(mode: EffectMode) -> &'static str {
    match mode {
        EffectMode::Deferred => "deferred",
        EffectMode::Immediate => "immediate",
        EffectMode::Blocking => "blocking",
    }
}
