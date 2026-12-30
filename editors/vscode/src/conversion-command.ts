import { mkdtemp, rm } from "node:fs/promises";
import * as path from "node:path";
import { isDeepStrictEqual } from "node:util";
import type { CommandRegistry } from "./commands.ts";
import { diagnosticMessage } from "./command-diagnostics.ts";
import type { DiagnosticRecord } from "./diagnostic-types.ts";
import { publishConversion } from "./finite-commands.ts";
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
    showPreview(data);
    let review = preview.terminal.status === "success" ? reviewDetails(data, family) : undefined;
    if (!review) {
      ui.conversionNoPreview();
      return preview;
    }

    const suggested =
      "suggested_output" in data && data.suggested_output.encoding === "utf8"
        ? data.suggested_output.value
        : path.resolve(configuration.projectRoot, "..", "imported-project");
    const defaultOutput = path.resolve(configuration.cwd, suggested);
    const destination = await ui.chooseConversionDestination(defaultOutput);
    if (destination === undefined) return undefined;
    const destinationPath = commandPath(destination, ui);
    for (;;) {
      if (review.report.items.length > 1 && !(await ui.reviewConversionChanges())) return undefined;
      const detail = confirmationDetail(destinationPath, format, data, readinessNote(data));
      const confirmed = await (review.partial
        ? ui.confirmPartialConversion(detail)
        : ui.confirmConversion(detail));
      if (!confirmed) return undefined;

      // The source can change while a picker is open. Consent applies only to the
      // reviewed conversion, never to new losses discovered on a later preview.
      const refreshed = await run();
      if (refreshed?.terminal.event !== "command.result") return refreshed;
      data = refreshed.terminal.data;
      const next =
        refreshed.terminal.status === "success" ? reviewDetails(data, family) : undefined;
      if (!next || !isDeepStrictEqual(review, next)) {
        showPreview(data);
        if (!next) {
          ui.conversionNoPreview();
          return refreshed;
        }
        review = next;
        continue;
      }
      const result = await writeApproved(review);
      if (result.kind === "finished") return result.response;
      data = result.data;
      review = result.review;
      showPreview(data);
    }

    function showPreview(result: FiniteData) {
      const detail = [readinessNote(result), describe(result)].filter(Boolean).join("\n");
      ui.conversionPreview(detail);
    }

    function readinessNote(result: FiniteData) {
      if ("readiness" in result) {
        if (result.readiness === "playable") return ui.conversionPlayable();
        if (result.readiness === "needs_repair") return ui.conversionNeedsRepair();
      }
      return undefined;
    }

    async function writeApproved(approved: NonNullable<ReturnType<typeof reviewDetails>>) {
      const authorized = () =>
        registry.trusted(false) && registry.configurationMatches(configuration);
      if (!authorized()) return { kind: "finished", response: undefined } as const;
      const workspace = await mkdtemp(
        path.join(path.dirname(destinationPath), ".recite-conversion-"),
      );
      try {
        const staged = path.join(workspace, "project");
        const response = await run([
          "--output",
          staged,
          ...(command === "import" ? ["--guide-root", destinationPath] : []),
          ...(approved.partial ? ["--accept-partial"] : []),
        ]);
        if (response?.terminal.event !== "command.result")
          return { kind: "finished", response } as const;
        const data = response.terminal.data;
        if (response.terminal.status !== "success") {
          if (
            "report" in data &&
            !("outcome" in data) &&
            !("project" in data) &&
            data.report.status === "partial" &&
            data.report.family === family
          ) {
            return { kind: "changed", data, review: importReview(data) } as const;
          }
          showPreview(data);
          ui.conversionNoPreview();
          return { kind: "finished", response } as const;
        }
        const review = reviewDetails(data, family, "written");
        if (
          !review ||
          !("project" in data) ||
          data.project?.encoding !== "utf8" ||
          data.project.value !== staged
        )
          throw ui.commandInputInvalid();

        // A save can race the CLI's final read even after the refreshed preview.
        if (!isDeepStrictEqual(approved, review)) return { kind: "changed", data, review } as const;
        if (!(await publishConversion(registry, configuration, workspace, destinationPath)))
          return { kind: "finished", response: undefined } as const;
        data.project.value = destinationPath;
        const completion = [destinationPath, readinessNote(data)].filter(Boolean).join("\n");
        ui.conversionWritten(completion);
        return { kind: "finished", response } as const;
      } finally {
        await rm(workspace, { recursive: true, force: true });
      }
    }
  } catch (error) {
    registry.failure(error);
    return undefined;
  }
}

function reviewDetails(
  data: FiniteData,
  family: string,
  phase: "previewed" | "written" = "previewed",
) {
  if ("outcome" in data) {
    if (data.outcome !== phase || data.target !== family) return undefined;
    return {
      partial: data.report.items.length > 0,
      report: data.report,
      diagnostics: data.diagnostics,
      source: data.source_root,
    };
  }
  if (
    "report" in data &&
    "project" in data &&
    Boolean(data.project) === (phase === "written") &&
    data.report.family === family &&
    data.report.status !== "invalid"
  ) {
    return importReview(data);
  }
  return undefined;
}

function importReview(
  data: Extract<FiniteData, { readiness?: unknown; report: { status: string } }>,
) {
  return {
    partial: data.report.status === "partial",
    report: data.report,
    readiness: data.readiness,
  };
}

function confirmationDetail(output: string, format: string, data: FiniteData, readiness?: string) {
  const changes = "report" in data ? data.report.items : [];
  const first = changes[0]?.diagnostic;
  const lines = [format, output];
  if (readiness) lines.push(readiness);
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

function describeDiagnostic({
  span,
  code,
  presentation,
  compatibility_message,
  help,
}: DiagnosticRecord) {
  const location = `${span.file}:${span.start.line}:${span.start.column}`;
  const message = diagnosticMessage(presentation, compatibility_message ?? "");
  const action = help && diagnosticMessage(help, "");
  return [`${location} ${code} ${message}`.trimEnd(), action].filter(Boolean).join("\n    ");
}
