// The editor's side of the in-browser language server: a worker transport and a workspace of the
// playground's fixed files.
import {
  LSPClient,
  LSPPlugin,
  Workspace,
  languageServerExtensions,
  type Transport,
  type WorkspaceFile,
} from "@codemirror/lsp-client";
import type { EditorView } from "@codemirror/view";

/** What the language worker posts back. */
export type LanguageReply =
  | { kind: "ready" }
  | { kind: "message"; message: string }
  | { kind: "failed" };

export const projectRoot = "file:///playground/";
const schemaFile = "schema.toml";

// The module arrives compiled, so starting only instantiates it.
const startDeadline = 15_000;

type WorkspaceFileUpdate = ReturnType<Workspace["syncFiles"]>[number];

interface ProjectFile extends WorkspaceFile {
  view: EditorView;
}

/**
 * Each file has one editor, kept open while its tab is hidden, so the server always sees the whole
 * project. `show` brings a file's tab forward for go to definition.
 */
class ProjectWorkspace extends Workspace {
  files: ProjectFile[] = [];
  #versions = new Map<string, number>();
  readonly #show: (uri: string) => EditorView | null;

  constructor(client: LSPClient, show: (uri: string) => EditorView | null) {
    super(client);
    this.#show = show;
  }

  #nextVersion(uri: string) {
    const version = (this.#versions.get(uri) ?? -1) + 1;
    this.#versions.set(uri, version);
    return version;
  }

  syncFiles() {
    const updates: WorkspaceFileUpdate[] = [];
    for (const file of this.files) {
      const plugin = LSPPlugin.get(file.view);
      if (!plugin || plugin.unsyncedChanges.empty) continue;
      updates.push({ changes: plugin.unsyncedChanges, file, prevDoc: file.doc });
      file.doc = file.view.state.doc;
      file.version = this.#nextVersion(file.uri);
      plugin.clear();
    }
    return updates;
  }

  openFile(uri: string, languageId: string, view: EditorView) {
    const file: ProjectFile = {
      uri,
      languageId,
      version: this.#nextVersion(uri),
      doc: view.state.doc,
      view,
      getView: () => view,
    };
    this.files.push(file);
    this.client.didOpen(file);
  }

  closeFile(uri: string) {
    if (!this.getFile(uri)) return;
    this.files = this.files.filter((file) => file.uri !== uri);
    this.client.didClose(uri);
  }

  displayFile(uri: string) {
    return Promise.resolve(this.#show(uri));
  }
}

function workerTransport(worker: Worker): Transport {
  const handlers = new Set<(message: string) => void>();
  worker.addEventListener("message", ({ data }: MessageEvent<LanguageReply>) => {
    if (data.kind !== "message") return;
    for (const handler of handlers) handler(data.message);
  });
  return {
    send: (message) => worker.postMessage(message),
    subscribe: (handler) => handlers.add(handler),
    unsubscribe: (handler) => handlers.delete(handler),
  };
}

export interface Language {
  client: LSPClient;
  /** Ends the session; the editors keep their text. */
  close(): void;
}

/**
 * Start the language worker from Recite's compiled module and connect a client once it's ready.
 * Rejects if the worker fails or doesn't start in time; `lost` reports a failure after that.
 */
export function startLanguage(
  module: WebAssembly.Module,
  show: (uri: string) => EditorView | null,
  lost: () => void,
): Promise<Language> {
  const worker = new Worker(new URL("./language-worker.ts", import.meta.url), { type: "module" });
  const close = () => worker.terminate();
  let connected = false;
  return new Promise<Language>((resolve, reject) => {
    const fail = () => {
      close();
      if (connected) lost();
      else reject(new Error("The language server didn't start."));
    };
    const timer = setTimeout(fail, startDeadline);
    worker.addEventListener("error", fail);
    worker.addEventListener("message", ({ data }: MessageEvent<LanguageReply>) => {
      if (data.kind === "failed") fail();
      if (data.kind !== "ready") return;
      clearTimeout(timer);
      connected = true;
      const client = new LSPClient({
        rootUri: projectRoot,
        initializationOptions: { schema: schemaFile },
        workspace: (client) => new ProjectWorkspace(client, show),
        extensions: languageServerExtensions(),
      }).connect(workerTransport(worker));
      resolve({ client, close });
    });
    worker.postMessage(module);
  });
}
