import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import {
  copyFile,
  cp,
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  rm,
  stat,
  symlink,
  writeFile,
} from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "bun:test";
import { CommandRegistry } from "../src/commands.ts";
import { publishConversion } from "../src/conversion-publish.ts";
import { hostApi } from "./controller-fixtures.mjs";

test("registers import and export and stops when format selection is cancelled", async () => {
  const api = hostApi({ isTrusted: () => true });
  api.workspace.workspaceFolders = [{ uri: { fsPath: "/workspace/project" } }];
  const prompts = [];
  const registry = new CommandRegistry(
    api,
    {
      chooseImportFormat: () => prompts.push("import") && undefined,
      chooseExportFormat: () => prompts.push("export") && undefined,
    },
    { spawnProcess: () => assert.fail("cancelled command spawned the CLI") },
  );
  registry.register([]);
  await api.commands.executeCommand("recite.import");
  await api.commands.executeCommand("recite.export");
  assert.deepEqual(prompts, ["import", "export"]);
});

const cli = process.env.RECITE_CLI_BIN;
const fixtures = path.resolve(import.meta.dirname, "../../../fixtures");

function conversionTest(name, check) {
  test.skipIf(!cli)(
    name,
    async () => {
      const root = await mkdtemp(path.join(os.tmpdir(), "recite conversion "));
      try {
        const input = path.join(root, "source story.ink");
        const imported = path.join(root, "imported project");
        const exported = path.join(root, "exported project");
        const project = path.join(root, "source project");
        await copyFile(path.join(fixtures, "import/market.ink"), input);
        await cp(path.join(fixtures, "synthetic/tiny"), project, { recursive: true });
        const api = hostApi({ isTrusted: () => true });
        api.workspace.workspaceFolders = [{ uri: { fsPath: project } }];
        api.workspace.getConfiguration = () => ({
          get: (key, fallback) => (key === "cli.path" ? cli : fallback),
        });
        const calls = [];
        const errors = [];
        const ui = {
          destination: imported,
          consent: false,
          changeAtWrite: undefined,
          replaceSource: false,
          replaceDialogue: false,
          importFormat: "Ink",
          selected: input,
          inspected: false,
          continueReview: false,
          reviews: 0,
          confirmations: 0,
        };
        const registry = new CommandRegistry(
          api,
          {
            chooseImportFormat: async () => ui.importFormat,
            chooseImportInputs: async () => [{ scheme: "file", fsPath: ui.selected }],
            chooseExportFormat: async () => "Yarn",
            conversionPreview: (detail) => {
              ui.inspected = true;
              assert.match(detail, /(?:src\/.*\.recite|\.yarn)/u);
            },
            chooseConversionDestination: async (suggested) => {
              if (ui.destination === imported)
                assert.equal(suggested, path.join(root, "imported-project"));
              return ui.destination;
            },
            reviewConversionChanges: async () => {
              assert.ok(ui.inspected);
              ui.reviews++;
              return ui.continueReview ? { title: "continue" } : undefined;
            },
            confirmConversion: async () => undefined,
            confirmPartialConversion: async (output) => {
              ui.confirmations++;
              assert.equal(ui.inspected, true);
              assert.ok(output.includes(ui.destination));
              if (ui.replaceDialogue) {
                ui.replaceDialogue = false;
                const scene = path.join(project, "src/shard-000.recite");
                const text = await readFile(scene, "utf8");
                await writeFile(scene, text.replace("meadow jasmine", "autumn jasmine"));
                ui.continueReview = false;
                return { title: "accept" };
              }
              if (ui.replaceSource) {
                ui.replaceSource = false;
                await writeFile(input, (await readFile(input, "utf8")).replace("Hello,", "Howdy,"));
                return { title: "accept" };
              }
              return ui.consent ? { title: "accept" } : undefined;
            },
            conversionWritten: (output) => assert.equal(output, ui.destination),
            commandFailure: (detail) => errors.push(detail),
            commandProtocolFailure: (detail) => errors.push(detail),
          },
          {
            spawnProcess: (command, args, options) => {
              calls.push(args);
              if (ui.changeAtWrite && args.includes("--output")) {
                ui.changeAtWrite();
                ui.changeAtWrite = undefined;
              }
              assert.equal(options.shell, false);
              return spawn(command, args, options);
            },
          },
        );
        registry.register([]);

        try {
          await check({ api, ui, calls, errors, root, input, project, imported, exported });
        } finally {
          await registry.dispose();
        }
      } finally {
        await rm(root, { recursive: true, force: true });
      }
    },
    30_000,
  );
}

conversionTest(
  "import previews before writing and asks again when the input changes",
  async ({ api, ui, calls, errors, input, imported }) => {
    await api.commands.executeCommand("recite.import");
    assert.deepEqual(errors, []);
    assert.equal(calls.length, 1);
    assert.ok(!calls[0].includes("--output"));
    assert.ok(calls[0].includes(input));
    await assert.rejects(stat(imported), { code: "ENOENT" });

    ui.continueReview = true;
    ui.replaceSource = true;
    await api.commands.executeCommand("recite.import");
    assert.ok(calls.every((args) => !args.includes("--output")));
    await assert.rejects(stat(imported), { code: "ENOENT" });
    assert.deepEqual(errors, []);
  },
);

conversionTest(
  "import discards a changed staged project and publishes only after fresh consent",
  async ({ api, ui, calls, errors, input, imported, root }) => {
    ui.continueReview = true;
    ui.consent = true;
    ui.inspected = false;
    const beforeWrite = ui.confirmations;
    ui.changeAtWrite = () => {
      writeFileSync(input, readFileSync(input, "utf8").replace("Hello,", "Goodbye,"));
      ui.consent = false;
    };
    await api.commands.executeCommand("recite.import");
    assert.equal(ui.changeAtWrite, undefined);
    assert.equal(ui.confirmations, beforeWrite + 2);
    await assert.rejects(stat(imported), { code: "ENOENT" });
    assert.ok(!(await readdir(root)).some((name) => name.startsWith(".recite-conversion-")));
    ui.consent = true;
    const importResult = await api.commands.executeCommand("recite.import");
    assert.equal(importResult?.terminal.data.project.value, imported);
    assert.ok(calls.at(-1).includes("--accept-partial"));
    assert.ok((await stat(imported)).isDirectory());

    assert.deepEqual(errors, []);
  },
);

conversionTest(
  "export rechecks consent at confirmation and publication",
  async ({ api, ui, project, exported, errors }) => {
    ui.consent = true;
    ui.destination = exported;
    ui.inspected = false;
    const beforeReview = ui.reviews;
    const beforeConfirmation = ui.confirmations;
    ui.continueReview = false;
    await api.commands.executeCommand("recite.export");
    assert.equal(ui.reviews, beforeReview + 1);
    assert.equal(ui.confirmations, beforeConfirmation);
    await assert.rejects(stat(exported), { code: "ENOENT" });
    ui.continueReview = true;
    ui.replaceDialogue = true;
    await api.commands.executeCommand("recite.export");
    assert.equal(ui.reviews, beforeReview + 3);
    assert.equal(ui.confirmations, beforeConfirmation + 1);
    await assert.rejects(stat(exported), { code: "ENOENT" });
    ui.continueReview = true;
    ui.changeAtWrite = () => {
      const scene = path.join(project, "src/shard-000.recite");
      writeFileSync(scene, readFileSync(scene, "utf8").replace("autumn jasmine", "winter jasmine"));
      ui.continueReview = false;
    };
    await api.commands.executeCommand("recite.export");
    assert.equal(ui.changeAtWrite, undefined);
    assert.equal(ui.reviews, beforeReview + 5);
    await assert.rejects(stat(exported), { code: "ENOENT" });
    assert.deepEqual(errors, []);
  },
);

conversionTest(
  "export publishes once and preserves existing output",
  async ({ api, ui, calls, project, exported, errors }) => {
    ui.destination = exported;
    ui.consent = true;
    ui.continueReview = true;
    const exportResult = await api.commands.executeCommand("recite.export");
    assert.equal(exportResult?.terminal.data.outcome, "written");
    assert.ok(calls.at(-1).includes(project));
    assert.ok(calls.at(-1).includes("--accept-partial"));
    const artifact = path.join(exported, "shard-000.yarn");
    const before = await readFile(artifact, "utf8");
    assert.match(before, /meadow jasmine/u);
    assert.deepEqual(errors, []);

    ui.inspected = false;
    const refusal = await api.commands.executeCommand("recite.export");
    assert.equal(refusal, undefined);
    assert.ok(errors.at(-1).includes(exported));
    assert.equal(errors.length, 1);
    assert.equal(await readFile(artifact, "utf8"), before);
  },
);

conversionTest(
  "import passes the articy family and reports a malformed Yarn project",
  async ({ api, ui, calls, errors, root }) => {
    ui.selected = path.join(fixtures, "import/articy/manifest.json");
    ui.importFormat = "articy:draft X";
    ui.inspected = false;
    await api.commands.executeCommand("recite.import");
    assert.ok(calls.at(-1).includes("articy"));
    assert.ok(!calls.at(-1).includes("--output"));
    assert.ok(ui.inspected);
    assert.deepEqual(errors, []);

    ui.selected = path.join(root, "bad.yarnproject");
    ui.importFormat = "Yarn";
    await writeFile(ui.selected, "{");
    const malformed = await api.commands.executeCommand("recite.import");
    assert.equal(malformed?.terminal.event, "command.error", JSON.stringify(errors));
    assert.equal(malformed.terminal.error.code, "import_json");
    assert.equal(JSON.parse(errors.at(-1)).operation, "import");
  },
);

test("export requires a project before opening a picker", async () => {
  const api = hostApi({ isTrusted: () => true });
  const errors = [];
  const registry = new CommandRegistry(api, {
    commandWorkspaceRequired: () => new Error("workspace required"),
    commandFailure: (detail) => errors.push(detail),
    chooseExportFormat: () => assert.fail("opened a picker without a project"),
  });
  registry.register([]);
  await api.commands.executeCommand("recite.export");
  assert.deepEqual(errors, ["workspace required"]);
});

test("publication refuses existing folders and rolls back a staged link", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "recite publish "));
  try {
    const staged = path.join(root, "stage");
    const output = path.join(root, "output");
    await mkdir(staged);
    await mkdir(output);
    await writeFile(path.join(staged, "first"), "new");
    await assert.rejects(publishConversion(staged, output), { code: "EEXIST" });
    assert.deepEqual(await readdir(output), []);
    const other = path.join(root, "other");
    await symlink(output, path.join(staged, "link"), "junction");
    await assert.rejects(publishConversion(staged, other));
    await assert.rejects(stat(other), { code: "ENOENT" });
    assert.deepEqual(await readdir(output), []);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
