macro_rules! cli_play {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliHelpArgHelp => "cli-help-arg-help",
                CliHelpArgVersion => "cli-help-arg-version",
                PlayTuiStarting => "play-tui-starting",
                PlayStart => "play-start",
                PlayChoicePrompt => "play-choice-prompt",
                PlayConditionPrompt => "play-condition-prompt",
                PlayEnumConditionPrompt => "play-enum-condition-prompt",
                PlayEnumConditionVariantsPrompt => "play-enum-condition-variants-prompt",
                PlayEnumConditionOpenPrompt => "play-enum-condition-open-prompt",
                PlayAckPrompt => "play-ack-prompt",
                PlayChoiceUnavailable => "play-choice-unavailable",
                PlayChoiceUnavailableReason => "play-choice-unavailable-reason",
                PlayInvalidInput => "play-invalid-input",
                PlayErrorEnterYOrN => "play-error-enter-y-or-n",
                PlayErrorEnterEnumVariant => "play-error-enter-enum-variant",
                PlayErrorUnhandledEnumVariant => "play-error-unhandled-enum-variant",
                PlayErrorPressEnterOrAck => "play-error-press-enter-or-ack",
                PlayRestartPrompt => "play-restart-prompt",
                PlayErrorRestartAnswer => "play-error-restart-answer",
                PlayErrorEmptyChoice => "play-error-empty-choice",
                PlayErrorChoiceIndexOutOfRange => "play-error-choice-index-out-of-range",
                PlayErrorChoiceIdInvalid => "play-error-choice-id-invalid",
                PlayErrorChoiceIdUnavailable => "play-error-choice-id-unavailable",
                PlayErrorChoiceUnavailable => "play-error-choice-unavailable",
                PlayErrorChoiceUnavailableReason => "play-error-choice-unavailable-reason",
                PlayRecorded => "play-recorded",
                PlayRecordUnfinished => "play-record-unfinished",
                RunEffect => "run-effect",
                RunLabelEffect => "run-label-effect",
                RunLabelCondition => "run-label-condition",
                RunLabelChoose => "run-label-choose",
                RunLabelEnd => "run-label-end",
                RunLabelDeferred => "run-label-deferred",
                RunEndText => "run-end-text",
                RunChoiceUnavailable => "run-choice-unavailable",
                RunEffectAcknowledged => "run-effect-acknowledged",
                RunEffectMode => "run-effect-mode",
            }
        }
    };
}

pub(super) use cli_play;
