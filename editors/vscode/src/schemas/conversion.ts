import * as v from "valibot";
import { machinePathSchema } from "./common.ts";
import { diagnosticRecordSchema } from "./diagnostic.ts";
import { diagnosticsDataSchema } from "./finite.ts";

const exportTarget = v.picklist(["ink", "json", "twee", "yarn"]);
const importFamily = v.picklist([...exportTarget.options, "csv", "articy"]);
const diagnostics = v.array(diagnosticRecordSchema);

// Keep the full report for consent checks while validating the fields used by the editor.
export const readinessSchema = v.picklist(["playable", "needs_repair"]);
export type Readiness = v.InferOutput<typeof readinessSchema>;

const importReport = v.looseObject({
  format_version: v.literal(2),
  family: importFamily,
  status: v.picklist(["complete", "partial", "invalid"]),
  files: v.array(v.looseObject({ file: v.string(), path: v.string(), source: v.string() })),
  items: v.array(
    v.looseObject({
      diagnostic: diagnosticRecordSchema,
      action: v.string(),
      follow_up: v.string(),
    }),
  ),
  native_diagnostics: diagnostics,
});
const importPreview = v.strictObject({
  report: importReport,
  readiness: v.optional(readinessSchema),
});
export const importSuccess = v.strictObject({
  report: importReport,
  project: v.nullable(machinePathSchema),
  readiness: v.optional(readinessSchema),
});
export const importDiagnostics = v.union([importPreview, diagnosticsDataSchema]);

const exportProject = {
  target: exportTarget,
  source_root: machinePathSchema,
  diagnostics,
  report: v.strictObject({
    format_version: v.literal(1),
    content_digest: v.pipe(v.string(), v.regex(/^[0-9a-f]{64}$/u)),
    files: v.array(v.object({ path: v.string() })),
    game_files: v.array(v.string()),
    starts: v.array(v.string()),
    items: v.array(
      v.strictObject({
        diagnostic: diagnosticRecordSchema,
        issue: v.picklist(["changed", "left_out"]),
      }),
    ),
  }),
};
const exportReview = {
  ...exportProject,
  suggested_output: machinePathSchema,
  write_command: v.string(),
};
const exportPreview = v.strictObject({ ...exportReview, outcome: v.literal("previewed") });
export const exportSuccess = v.union([
  exportPreview,
  v.strictObject({ ...exportProject, outcome: v.literal("written"), project: machinePathSchema }),
]);
export const exportDiagnostics = v.union([
  diagnosticsDataSchema,
  v.strictObject({ ...exportReview, outcome: v.literal("awaiting_acceptance") }),
]);
export type ConversionData = v.InferInput<
  typeof importSuccess | typeof importDiagnostics | typeof exportSuccess | typeof exportDiagnostics
>;
