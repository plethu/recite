import * as path from "node:path";
import { isDeepStrictEqual } from "node:util";
import type { CommandRegistry } from "./commands.ts";
import type { DiagnosticRecord } from "./diagnostic-types.ts";
import { commandPath } from "./command-inputs.ts";
import type { FiniteData } from "./schemas/index.js";

export async function convertProject(registry: CommandRegistry, command: "import" | "export") {
  if (!registry.trusted()) return undefined;
  const ui = registry.userInterface;
  try {
    const configuration = registry.configuration();
    const format = await (command === "import" ? ui.chooseImportFormat() : ui.chooseExportFormat());
    if (!format) return undefined;
    const family = format === "articy:draft X" ? "articy" : format.toLowerCase();
    const selected = command === "import" ? await ui.chooseImportInputs() : undefined;
    if (command === "import" && !selected?.length) return undefined;
    const args = selected
      ? [
          "--from",
          family,
          ...selected.map((uri) => {
            if (uri.scheme !== "file") throw ui.commandInputInvalid();
            return commandPath(uri, ui);
          }),
        ]
      : ["--to", family, configuration.projectRoot];

    const run = (extra: string[] = []) =>
      registry.finite(command, [...args, ...extra], { diagnostics: false }, configuration);
    const preview = await run();
    if (preview?.terminal.event !== "command.result") return preview;
    let data = preview.terminal.data;
    const previewText = describe(data);
    ui.conversionPreview(previewText);
    let review = preview.terminal.status === "success" ? reviewDetails(data, family) : undefined;
    if (!review) {
      ui.conversionNoPreview();
      return preview;
    }

    const suggested =
      review.suggested ?? path.resolve(configuration.projectRoot, "..", "imported-project");
    const defaultOutput = path.resolve(configuration.cwd, suggested);
    const destination = await ui.chooseConversionDestination(defaultOutput);
    if (destination === undefined) return undefined;
    const output = commandPath(destination, ui);
    for (;;) {
      if (review.report.items.length > 1 && !(await ui.reviewConversionChanges())) return undefined;
      const detail = confirmationDetail(output, format, data);
      const confirmed = await (review.partial
        ? ui.confirmPartialConversion(detail)
        : ui.confirmConversion(detail));
      if (!confirmed) return undefined;

      // The source can change while a picker is open. Consent applies only to the
      // reviewed conversion, never to new losses discovered on a later preview.
      const refreshed = await run();
      if (refreshed?.terminal.event !== "command.result") return refreshed;
      const current = refreshed.terminal.data;
      const next =
        refreshed.terminal.status === "success" ? reviewDetails(current, family) : undefined;
      if (next && isDeepStrictEqual(review, next)) break;
      const changedText = describe(current);
      ui.conversionPreview(changedText);
      if (!next) {
        ui.conversionNoPreview();
        return refreshed;
      }
      data = current;
      review = next;
    }
    const written = await run([
      "--output",
      output,
      ...(review.partial ? ["--accept-partial"] : []),
    ]);
    if (written?.terminal.event === "command.result") {
      const result = written.terminal.data;
      if (written.terminal.status === "success" && "project" in result && result.project) {
        ui.conversionWritten(output);
      } else {
        const detail = describe(result);
        ui.conversionPreview(detail);
        ui.conversionNoPreview();
      }
    }
    return written;
  } catch (error) {
    registry.failure(error);
    return undefined;
  }
}

function reviewDetails(data: FiniteData, family: string) {
  if ("outcome" in data) {
    if (data.outcome !== "previewed" || data.target !== family) return undefined;
    return {
      partial: data.report.items.length > 0,
      report: data.report,
      diagnostics: data.diagnostics,
      suggested:
        data.suggested_output.encoding === "utf8" ? data.suggested_output.value : undefined,
    };
  }
  if (
    "report" in data &&
    !("project" in data && data.project) &&
    data.report.family === family &&
    data.report.status !== "invalid"
  ) {
    return { partial: data.report.status === "partial", report: data.report };
  }
  return undefined;
}

function confirmationDetail(output: string, format: string, data: FiniteData) {
  const changes = "report" in data ? data.report.items : [];
  const first = changes[0]?.diagnostic;
  const lines = [format, output];
  if (first) {
    lines.push(describeDiagnostic(first));
    if (changes.length > 1) lines.push(`… +${changes.length - 1}`);
  }
  return lines.join("\n");
}

function describe(data: FiniteData) {
  const lines: string[] = [];
  if ("outcome" in data) {
    lines.push(`[${data.target}] ${data.source_root.value}`);
    lines.push(...data.report.files.map(({ path }) => `  → ${path}`));
    lines.push(...data.report.game_files.map((file) => `  → ${file}`));
    if (data.report.starts.length) lines.push(`  ▶ ${data.report.starts.join(", ")}`);
    lines.push(
      ...data.report.items.map(
        ({ issue, diagnostic }) => `  ${issue}: ${describeDiagnostic(diagnostic)}`,
      ),
    );
  } else if ("report" in data) {
    lines.push(`[${data.report.family}] ${data.report.status}`);
    lines.push(...data.report.files.map(({ file, path }) => `  ${file} → ${path}`));
    lines.push(
      ...data.report.items.map(
        ({ action, diagnostic, follow_up }) =>
          `  ${action}: ${describeDiagnostic(diagnostic)}\n    ${follow_up}`,
      ),
    );
    lines.push(...data.report.native_diagnostics.map(describeDiagnostic));
  }
  if ("diagnostics" in data) lines.push(...data.diagnostics.map(describeDiagnostic));
  return lines.join("\n");
}

function describeDiagnostic({ span, code, compatibility_message }: DiagnosticRecord) {
  return `${span.file}:${span.start.line}:${span.start.column} ${code} ${compatibility_message ?? ""}`.trimEnd();
}
