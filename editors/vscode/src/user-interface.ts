import type { HostApi } from "./types.ts";
import { clientMessage } from "./messages.ts";

// This module is the only owner of VS Code-visible text and the output channel.
// Callers receive semantic operations, never the channel or a generic writer.
export function createUserInterface(api: HostApi) {
  const output = api.window.createOutputChannel(clientMessage(api, "lsp-client-display-name"));
  return Object.freeze({
    serverTransportFailure(detail: string) {
      output.appendLine(clientMessage(api, "lsp-client-transport-failed", detail));
      api.window.showErrorMessage(clientMessage(api, "lsp-client-transport-failed", detail));
    },
    serverProtocolFailure() {
      output.appendLine(clientMessage(api, "lsp-client-protocol-failed"));
      api.window.showErrorMessage(clientMessage(api, "lsp-client-protocol-failed"));
    },
    serverLifecycleFailure(detail: string) {
      output.appendLine(clientMessage(api, "lsp-client-lifecycle-failed", detail));
      api.window.showErrorMessage(clientMessage(api, "lsp-client-lifecycle-failed", detail));
    },
    serverExited() {
      output.appendLine(clientMessage(api, "lsp-client-exited"));
      api.window.showErrorMessage(clientMessage(api, "lsp-client-exited"));
    },
    restartScheduled(milliseconds: number) {
      output.appendLine(clientMessage(api, "lsp-client-restart-scheduled", milliseconds));
    },
    restartExhausted() {
      output.appendLine(clientMessage(api, "lsp-client-restart-exhausted"));
      api.window.showErrorMessage(clientMessage(api, "lsp-client-restart-exhausted"));
    },
    actionStale() {
      output.appendLine(clientMessage(api, "lsp-client-action-stale"));
    },
    actionClosed() {
      output.appendLine(clientMessage(api, "lsp-client-action-closed"));
    },
    actionReopened() {
      output.appendLine(clientMessage(api, "lsp-client-action-reopened"));
    },
    actionExpired() {
      output.appendLine(clientMessage(api, "lsp-client-action-expired"));
    },
    actionEvicted() {
      output.appendLine(clientMessage(api, "lsp-client-action-evicted"));
    },
    actionApplyFailed() {
      output.appendLine(clientMessage(api, "lsp-client-action-apply-failed"));
    },
    actionUnknown() {
      output.appendLine(clientMessage(api, "lsp-client-action-unknown"));
    },
    configurationPathInvalid() {
      return new Error(clientMessage(api, "lsp-client-config-path-invalid"));
    },
    configurationArgsInvalid() {
      return new Error(clientMessage(api, "lsp-client-config-args-invalid"));
    },
    configurationProjectRootInvalid() {
      return new Error(clientMessage(api, "lsp-client-config-project-root-invalid"));
    },
    configurationProjectRootNeedsWorkspace() {
      return new Error(clientMessage(api, "lsp-client-config-project-root-needs-workspace"));
    },
    serverNotRunning() {
      return new Error(clientMessage(api, "lsp-client-not-running"));
    },
    renameBusy() {
      output.appendLine(clientMessage(api, "vscode-command-rename-busy"));
    },
    renameDocumentRequired() {
      output.appendLine(clientMessage(api, "vscode-command-rename-document-required"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-rename-document-required"));
    },
    renameUnavailable() {
      output.appendLine(clientMessage(api, "vscode-command-rename-unavailable"));
      api.window.showWarningMessage(clientMessage(api, "vscode-command-rename-unavailable"));
    },
    renameInvalid() {
      output.appendLine(clientMessage(api, "vscode-command-rename-invalid"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-rename-invalid"));
    },
    renameStale() {
      output.appendLine(clientMessage(api, "vscode-command-rename-stale"));
      api.window.showWarningMessage(clientMessage(api, "vscode-command-rename-stale"));
    },
    renameApplyFailed() {
      output.appendLine(clientMessage(api, "vscode-command-rename-apply-failed"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-rename-apply-failed"));
    },
    renameRequestFailed(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-rename-request-failed", detail));
      api.window.showErrorMessage(
        clientMessage(api, "vscode-command-rename-request-failed", detail),
      );
    },
    serverStderr(message: string) {
      output.append(message);
    },
    serverLogMessage(message: string) {
      output.appendLine(message);
    },
    serverErrorMessage(message: string) {
      output.appendLine(message);
      api.window.showErrorMessage(message);
    },
    serverWarningMessage(message: string) {
      output.appendLine(message);
      api.window.showWarningMessage(message);
    },
    serverInfoMessage(message: string) {
      output.appendLine(message);
      api.window.showInformationMessage(message);
    },
    commandNotTrusted() {
      output.appendLine(clientMessage(api, "vscode-command-untrusted"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-untrusted"));
    },
    commandDocumentRequired() {
      return new Error(clientMessage(api, "vscode-command-document-required"));
    },
    commandDocumentUnsaved() {
      return new Error(clientMessage(api, "vscode-command-document-unsaved"));
    },
    commandUntitledDocument() {
      return new Error(clientMessage(api, "vscode-command-document-untitled"));
    },
    commandDocumentChanged() {
      return new Error(clientMessage(api, "vscode-command-document-changed"));
    },
    commandDocumentOutsideRoot() {
      return new Error(clientMessage(api, "vscode-command-document-outside-root"));
    },
    commandWorkspaceRequired() {
      return new Error(clientMessage(api, "vscode-command-workspace-required"));
    },
    cliPathInvalid() {
      return new Error(clientMessage(api, "vscode-command-cli-path-invalid"));
    },
    commandInputInvalid() {
      return new Error(clientMessage(api, "vscode-command-input-invalid"));
    },
    activeDocument() {
      return api.window?.activeTextEditor?.document;
    },
    activeEditor() {
      return api.window?.activeTextEditor;
    },
    documentIsOpen(document: import("vscode").TextDocument) {
      return api.workspace.textDocuments?.includes(document) ?? true;
    },
    chooseCompileOutputPath(defaultUri: import("vscode").Uri | undefined) {
      return api.window.showSaveDialog({
        defaultUri: defaultUri!,
        title: clientMessage(api, "vscode-command-compile-output-title"),
      });
    },
    chooseExtractOutputPath(defaultUri: import("vscode").Uri | undefined) {
      return api.window.showSaveDialog({
        defaultUri: defaultUri!,
        title: clientMessage(api, "vscode-command-extract-output-title"),
      });
    },
    chooseAssetPath() {
      return api.window.showOpenDialog({
        title: clientMessage(api, "vscode-command-asset-title"),
        filters: { [clientMessage(api, "vscode-command-asset-filter")]: ["recitec"] },
        canSelectFiles: true,
        canSelectFolders: false,
        canSelectMany: false,
      });
    },
    chooseBlock() {
      return api.window.showInputBox({
        title: clientMessage(api, "vscode-command-block-title"),
        prompt: clientMessage(api, "vscode-command-block-prompt"),
        placeHolder: clientMessage(api, "vscode-command-block-placeholder"),
      });
    },
    chooseRenameName(placeholder?: string) {
      return api.window.showInputBox({
        title: clientMessage(api, "vscode-command-rename-title"),
        prompt: clientMessage(api, "vscode-command-rename-prompt"),
        placeHolder: placeholder || clientMessage(api, "vscode-command-rename-placeholder"),
      });
    },
    chooseFixturePath() {
      return api.window.showOpenDialog({
        title: clientMessage(api, "vscode-command-fixture-title"),
        filters: { [clientMessage(api, "vscode-command-fixture-filter")]: ["toml"] },
        canSelectFiles: true,
        canSelectFolders: false,
        canSelectMany: false,
      });
    },
    chooseImportFormat() {
      return api.window.showQuickPick(["Ink", "JSON", "CSV", "Twee", "Yarn", "articy:draft X"], {
        title: clientMessage(api, "vscode-import-format"),
      });
    },
    chooseExportFormat() {
      return api.window.showQuickPick(["Ink", "JSON", "Twee", "Yarn"], {
        title: clientMessage(api, "vscode-export-format"),
      });
    },
    chooseImportInputs() {
      return api.window.showOpenDialog({
        title: clientMessage(api, "vscode-import-inputs"),
        canSelectMany: true,
      });
    },
    chooseConversionDestination(value: string) {
      return api.window.showInputBox({
        title: clientMessage(api, "vscode-conversion-destination"),
        value,
      });
    },
    conversionPreview(detail: string) {
      output.appendLine(clientMessage(api, "vscode-conversion-preview", detail));
      output.show(true);
    },
    conversionNoPreview() {
      output.appendLine(clientMessage(api, "vscode-conversion-no-preview"));
      api.window.showErrorMessage(clientMessage(api, "vscode-conversion-no-preview"));
    },
    confirmConversion(detail: string) {
      return api.window.showWarningMessage(
        clientMessage(api, "vscode-conversion-confirm"),
        { modal: true, detail },
        { title: clientMessage(api, "vscode-conversion-write") },
      );
    },
    reviewConversionChanges() {
      return api.window.showWarningMessage(clientMessage(api, "vscode-conversion-review"), {
        title: clientMessage(api, "vscode-conversion-continue"),
      });
    },
    confirmPartialConversion(detail: string) {
      return api.window.showWarningMessage(
        clientMessage(api, "vscode-conversion-confirm-partial"),
        { modal: true, detail },
        { title: clientMessage(api, "vscode-conversion-write-partial") },
      );
    },
    conversionPlayable() {
      return clientMessage(api, "vscode-conversion-playable");
    },
    conversionNeedsRepair() {
      return clientMessage(api, "vscode-conversion-needs-repair");
    },
    conversionWritten(detail: string) {
      output.appendLine(clientMessage(api, "vscode-conversion-written", detail));
      api.window.showInformationMessage(clientMessage(api, "vscode-conversion-written", detail));
    },
    commandWatchRunning() {
      output.appendLine(clientMessage(api, "vscode-command-watch-running"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-watch-running"));
    },
    commandWatchNotRunning() {
      output.appendLine(clientMessage(api, "vscode-command-watch-not-running"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-watch-not-running"));
    },
    commandWatchStopTimeout() {
      output.appendLine(clientMessage(api, "vscode-command-watch-stop-timeout"));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-watch-stop-timeout"));
    },
    commandResult(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-result", detail));
    },
    commandContentDiagnostics(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-content-diagnostics", detail));
    },
    commandFailure(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-failure", detail));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-failure", detail));
    },
    commandProtocolFailure(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-protocol-failure", detail));
      api.window.showErrorMessage(clientMessage(api, "vscode-command-protocol-failure", detail));
    },
    commandWatchStatus(detail: string) {
      output.appendLine(clientMessage(api, "vscode-command-watch-status", detail));
    },
    dispose() {
      output.dispose();
    },
  });
}
