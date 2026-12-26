macro_rules! lsp_message_ids {
    () => {
        MsgId::LspRenameIdReserved
        | MsgId::LspRenameIdMalformed
        | MsgId::LspRenameIdInUse
        | MsgId::LspRenameIdInCatalog
        | MsgId::LspRenameIdCatalogMalformed
        | MsgId::LspRenameIdCatalogUnreadable
        | MsgId::LspRenameIdFixtureUnreadable
        | MsgId::LspRenameIdIncomplete
        | MsgId::LspRenameBlockShared
        | MsgId::LspRenameBlockTaken
        | MsgId::LspRenameBlockUnreadable
        | MsgId::LspFormatUnsafe
        | MsgId::LspFormatManifestUnreadable
        | MsgId::LspInlayIncomingLinks
        | MsgId::LspHoverRequires
        | MsgId::LspHoverIf
        | MsgId::LspHoverSpeaker
        | MsgId::LspHoverSpeakerWithDisplayName
        | MsgId::LspHoverMetadata
        | MsgId::LspHoverMetadataWithDomain
        | MsgId::LspHoverCondition
        | MsgId::LspHoverEffect
        | MsgId::LspHoverInput
        | MsgId::LspHoverProjectionQuery
        | MsgId::LspHoverPresentationProjector
        | MsgId::LspHoverPresentationOutput
        | MsgId::LspHoverPresentationLabel
        | MsgId::LspHoverBlock
        | MsgId::LspHoverFixtureChoice
        | MsgId::LspHoverFixtureReply
        | MsgId::LspHoverRegistry
        | MsgId::LspHoverMetadataDomain
        | MsgId::LspHoverAvailabilityReason
        | MsgId::LspHoverRegistryValue
        | MsgId::LspHoverEnumValue
        | MsgId::LspHoverDomainValue
        | MsgId::LspHoverProducedBy
        | MsgId::LspHoverSchemaProducer
        | MsgId::LspHoverSchemaFreshness
        | MsgId::LspHoverSchemaFreshnessState
        | MsgId::LspHoverSchemaFreshnessStatus
        | MsgId::LspHoverSchemaFreshnessUnavailable
        | MsgId::LspHoverSchemaScopedFingerprints
        | MsgId::LspCompletionAvailabilityReason
        | MsgId::LspCompletionBlock
        | MsgId::LspCompletionSpeaker
        | MsgId::LspCompletionMetadataKey
        | MsgId::LspCompletionMetadataKeyWithDomain
        | MsgId::LspCompletionMetadataDomain
        | MsgId::LspCompletionCondition
        | MsgId::LspCompletionConditionDocumentation
        | MsgId::LspCompletionEffect
        | MsgId::LspCompletionEffectDocumentation
        | MsgId::LspCompletionProjectionQuery
        | MsgId::LspCompletionProjectionQueryDocumentation
        | MsgId::LspCompletionProjectionQueryFunction
        | MsgId::LspCompletionProjectionQueryCall
        | MsgId::LspCompletionProjectionInput
        | MsgId::LspCompletionProjector
        | MsgId::LspCompletionOutput
        | MsgId::LspCompletionLabel
        | MsgId::LspCompletionInput
        | MsgId::LspCompletionInputDocumentation
        | MsgId::LspCompletionMarkup
        | MsgId::LspCodeActionInsertMissingId
        | MsgId::LspCodeActionInsertAllMissingIds
        | MsgId::LspCodeActionCreateBlockStub
        | MsgId::LspCodeActionMoveHeaderProse
        | MsgId::LspCodeActionApplySuggestion
        | MsgId::LspCodeActionAddCondition
        | MsgId::LspCodeActionAddEffect
        | MsgId::LspCodeActionSchemaAction
        | MsgId::LspCodeActionSchemaDisabled
        | MsgId::LspCodeActionProseReplace
        | MsgId::LspCodeActionProseAddWord
        | MsgId::LspWarningUiConfig
    };
}

macro_rules! lsp_client_message_ids {
    () => {
        MsgId::LspClientStartFailed
        | MsgId::LspClientError
        | MsgId::LspClientExited
        | MsgId::LspClientRestartScheduled
        | MsgId::LspClientTransportFailed
        | MsgId::LspClientProtocolFailed
        | MsgId::LspClientLifecycleFailed
        | MsgId::LspClientDescription
        | MsgId::LspClientUntrustedWorkspacesDescription
        | MsgId::LspClientConfigurationTitle
        | MsgId::LspClientConfigurationPathDescription
        | MsgId::LspClientConfigurationArgsDescription
        | MsgId::LspClientConfigurationProjectRootDescription
        | MsgId::LspClientActionStale
        | MsgId::LspClientActionClosed
        | MsgId::LspClientActionReopened
        | MsgId::LspClientActionExpired
        | MsgId::LspClientActionEvicted
        | MsgId::LspClientActionUnknown
        | MsgId::LspClientActionApplyFailed
        | MsgId::LspClientConfigPathInvalid
        | MsgId::LspClientConfigArgsInvalid
        | MsgId::LspClientConfigProjectRootInvalid
        | MsgId::LspClientConfigProjectRootNeedsWorkspace
        | MsgId::LspClientNotRunning
    };
}
