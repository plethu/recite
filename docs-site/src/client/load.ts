// Everything the Load button brings in, as one chunk: the editors, their highlighting and the
// language client. Nothing else imports these modules, so none of it reaches the code every page
// shares.
export { createEditor, type FileEditor } from "./editor.ts";
export { projectRoot, startLanguage, type Language } from "./language.ts";
export { reciteModule } from "./module.ts";
