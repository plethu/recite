pub(super) const fn key(id: super::MsgId) -> Option<&'static str> {
    match id {
        super::MsgId::LspRenameIdReserved => Some("lsp-rename-id-reserved"),
        super::MsgId::LspRenameIdMalformed => Some("lsp-rename-id-malformed"),
        super::MsgId::LspRenameIdInUse => Some("lsp-rename-id-in-use"),
        super::MsgId::LspRenameIdInCatalog => Some("lsp-rename-id-in-catalog"),
        super::MsgId::LspRenameIdCatalogMalformed => Some("lsp-rename-id-catalog-malformed"),
        super::MsgId::LspRenameIdCatalogUnreadable => Some("lsp-rename-id-catalog-unreadable"),
        super::MsgId::LspRenameIdFixtureUnreadable => Some("lsp-rename-id-fixture-unreadable"),
        super::MsgId::LspRenameIdIncomplete => Some("lsp-rename-id-incomplete"),
        super::MsgId::LspRenameBlockShared => Some("lsp-rename-block-shared"),
        super::MsgId::LspRenameBlockTaken => Some("lsp-rename-block-taken"),
        super::MsgId::LspRenameBlockUnreadable => Some("lsp-rename-block-unreadable"),
        super::MsgId::LspFormatUnsafe => Some("lsp-format-unsafe"),
        super::MsgId::LspFormatManifestUnreadable => Some("lsp-format-manifest-unreadable"),
        super::MsgId::LspInlayIncomingLinks => Some("lsp-inlay-incoming-links"),
        super::MsgId::LspHoverRequires => Some("lsp-hover-requires"),
        super::MsgId::LspHoverIf => Some("lsp-hover-if"),
        super::MsgId::LspHoverSpeaker => Some("lsp-hover-speaker"),
        super::MsgId::LspHoverSpeakerWithDisplayName => Some("lsp-hover-speaker-with-display-name"),
        super::MsgId::LspHoverMetadata => Some("lsp-hover-metadata"),
        super::MsgId::LspHoverMetadataWithDomain => Some("lsp-hover-metadata-with-domain"),
        super::MsgId::LspHoverCondition => Some("lsp-hover-condition"),
        super::MsgId::LspHoverEffect => Some("lsp-hover-effect"),
        super::MsgId::LspHoverInput => Some("lsp-hover-input"),
        super::MsgId::LspHoverProjectionQuery => Some("lsp-hover-projection-query"),
        super::MsgId::LspHoverPresentationProjector => Some("lsp-hover-presentation-projector"),
        super::MsgId::LspHoverPresentationOutput => Some("lsp-hover-presentation-output"),
        super::MsgId::LspHoverPresentationLabel => Some("lsp-hover-presentation-label"),
        super::MsgId::LspHoverBlock => Some("lsp-hover-block"),
        super::MsgId::LspHoverFixtureChoice => Some("lsp-hover-fixture-choice"),
        super::MsgId::LspHoverFixtureReply => Some("lsp-hover-fixture-reply"),
        super::MsgId::LspHoverRegistry => Some("lsp-hover-registry"),
        super::MsgId::LspHoverMetadataDomain => Some("lsp-hover-metadata-domain"),
        super::MsgId::LspHoverAvailabilityReason => Some("lsp-hover-availability-reason"),
        super::MsgId::LspHoverRegistryValue => Some("lsp-hover-registry-value"),
        super::MsgId::LspHoverEnumValue => Some("lsp-hover-enum-value"),
        super::MsgId::LspHoverDomainValue => Some("lsp-hover-domain-value"),
        super::MsgId::LspHoverProducedBy => Some("lsp-hover-produced-by"),
        super::MsgId::LspHoverSchemaProducer => Some("lsp-hover-schema-producer"),
        super::MsgId::LspHoverSchemaFreshness => Some("lsp-hover-schema-freshness"),
        super::MsgId::LspHoverSchemaFreshnessState => Some("lsp-hover-schema-freshness-state"),
        super::MsgId::LspHoverSchemaFreshnessStatus => Some("lsp-hover-schema-freshness-status"),
        super::MsgId::LspHoverSchemaFreshnessUnavailable => {
            Some("lsp-hover-schema-freshness-unavailable")
        }
        super::MsgId::LspHoverSchemaScopedFingerprints => {
            Some("lsp-hover-schema-scoped-fingerprints")
        }
        super::MsgId::LspCompletionAvailabilityReason => Some("lsp-completion-availability-reason"),
        super::MsgId::LspCompletionBlock => Some("lsp-completion-block"),
        super::MsgId::LspCompletionSpeaker => Some("lsp-completion-speaker"),
        super::MsgId::LspCompletionMetadataKey => Some("lsp-completion-metadata-key"),
        super::MsgId::LspCompletionMetadataKeyWithDomain => {
            Some("lsp-completion-metadata-key-with-domain")
        }
        super::MsgId::LspCompletionMetadataDomain => Some("lsp-completion-metadata-domain"),
        super::MsgId::LspCompletionCondition => Some("lsp-completion-condition"),
        super::MsgId::LspCompletionConditionDocumentation => {
            Some("lsp-completion-condition-documentation")
        }
        super::MsgId::LspCompletionEffect => Some("lsp-completion-effect"),
        super::MsgId::LspCompletionEffectDocumentation => {
            Some("lsp-completion-effect-documentation")
        }
        super::MsgId::LspCompletionProjectionQuery => Some("lsp-completion-projection-query"),
        super::MsgId::LspCompletionProjectionQueryDocumentation => {
            Some("lsp-completion-projection-query-documentation")
        }
        super::MsgId::LspCompletionProjectionQueryFunction => {
            Some("lsp-completion-projection-query-function")
        }
        super::MsgId::LspCompletionProjectionQueryCall => {
            Some("lsp-completion-projection-query-call")
        }
        super::MsgId::LspCompletionProjectionInput => Some("lsp-completion-projection-input"),
        super::MsgId::LspCompletionProjector => Some("lsp-completion-projector"),
        super::MsgId::LspCompletionOutput => Some("lsp-completion-output"),
        super::MsgId::LspCompletionLabel => Some("lsp-completion-label"),
        super::MsgId::LspCompletionInput => Some("lsp-completion-input"),
        super::MsgId::LspCompletionInputDocumentation => Some("lsp-completion-input-documentation"),
        super::MsgId::LspCompletionMarkup => Some("lsp-completion-markup"),
        super::MsgId::LspCodeActionInsertMissingId => Some("lsp-code-action-insert-missing-id"),
        super::MsgId::LspCodeActionInsertAllMissingIds => {
            Some("lsp-code-action-insert-all-missing-ids")
        }
        super::MsgId::LspCodeActionCreateBlockStub => Some("lsp-code-action-create-block-stub"),
        super::MsgId::LspCodeActionMoveHeaderProse => Some("lsp-code-action-move-header-prose"),
        super::MsgId::LspCodeActionApplySuggestion => Some("lsp-code-action-apply-suggestion"),
        super::MsgId::LspCodeActionAddCondition => Some("lsp-code-action-add-condition"),
        super::MsgId::LspCodeActionAddEffect => Some("lsp-code-action-add-effect"),
        super::MsgId::LspCodeActionSchemaAction => Some("lsp-code-action-schema-action"),
        super::MsgId::LspCodeActionSchemaDisabled => Some("lsp-code-action-schema-disabled"),
        super::MsgId::LspCodeActionProseReplace => Some("lsp-code-action-prose-replace"),
        super::MsgId::LspCodeActionProseAddWord => Some("lsp-code-action-prose-add-word"),
        super::MsgId::LspWarningUiConfig => Some("lsp-warning-ui-config"),
        super::MsgId::LspClientStartFailed => Some("lsp-client-start-failed"),
        super::MsgId::LspClientError => Some("lsp-client-error"),
        super::MsgId::LspClientExited => Some("lsp-client-exited"),
        super::MsgId::LspClientRestartScheduled => Some("lsp-client-restart-scheduled"),
        super::MsgId::LspClientRestartExhausted => Some("lsp-client-restart-exhausted"),
        super::MsgId::LspClientTransportFailed => Some("lsp-client-transport-failed"),
        super::MsgId::LspClientProtocolFailed => Some("lsp-client-protocol-failed"),
        super::MsgId::LspClientLifecycleFailed => Some("lsp-client-lifecycle-failed"),
        super::MsgId::LspClientDisplayName => Some("lsp-client-display-name"),
        super::MsgId::LspClientDescription => Some("lsp-client-description"),
        super::MsgId::LspClientUntrustedWorkspacesDescription => {
            Some("lsp-client-untrusted-workspaces-description")
        }
        super::MsgId::LspClientConfigurationTitle => Some("lsp-client-configuration-title"),
        super::MsgId::LspClientConfigurationPathDescription => {
            Some("lsp-client-configuration-path-description")
        }
        super::MsgId::LspClientConfigurationArgsDescription => {
            Some("lsp-client-configuration-args-description")
        }
        super::MsgId::LspClientConfigurationProjectRootDescription => {
            Some("lsp-client-configuration-project-root-description")
        }
        super::MsgId::LspClientActionStale => Some("lsp-client-action-stale"),
        super::MsgId::LspClientActionClosed => Some("lsp-client-action-closed"),
        super::MsgId::LspClientActionReopened => Some("lsp-client-action-reopened"),
        super::MsgId::LspClientActionExpired => Some("lsp-client-action-expired"),
        super::MsgId::LspClientActionEvicted => Some("lsp-client-action-evicted"),
        super::MsgId::LspClientActionUnknown => Some("lsp-client-action-unknown"),
        super::MsgId::LspClientActionApplyFailed => Some("lsp-client-action-apply-failed"),
        super::MsgId::LspClientConfigPathInvalid => Some("lsp-client-config-path-invalid"),
        super::MsgId::LspClientConfigArgsInvalid => Some("lsp-client-config-args-invalid"),
        super::MsgId::LspClientConfigProjectRootInvalid => {
            Some("lsp-client-config-project-root-invalid")
        }
        super::MsgId::LspClientConfigProjectRootNeedsWorkspace => {
            Some("lsp-client-config-project-root-needs-workspace")
        }
        super::MsgId::LspClientNotRunning => Some("lsp-client-not-running"),
        _ => None,
    }
}
