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

test.skipIf(!cli)(
  "real import and export require preview consent and preserve existing output",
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
      let destination = imported;
      let consent = false;
      let changeAtWrite;
      let replaceSource = false;
      let replaceDialogue = false;
      let importFormat = "Ink";
      let selected = input;
      let inspected = false;
      let continueReview = false;
      let reviews = 0;
      let confirmations = 0;
      const registry = new CommandRegistry(
        api,
        {
          chooseImportFormat: async () => importFormat,
          chooseImportInputs: async () => [{ scheme: "file", fsPath: selected }],
          chooseExportFormat: async () => "Yarn",
          conversionPreview: (detail) => {
            inspected = true;
            assert.match(detail, /(?:src\/.*\.recite|\.yarn)/u);
          },
          chooseConversionDestination: async (suggested) => {
            if (destination === imported)
              assert.equal(suggested, path.join(root, "imported-project"));
            return destination;
          },
          reviewConversionChanges: async () => {
            assert.ok(inspected);
            reviews++;
            return continueReview ? { title: "continue" } : undefined;
          },
          confirmConversion: async () => undefined,
          confirmPartialConversion: async (output) => {
            confirmations++;
            assert.equal(inspected, true);
            assert.ok(output.includes(destination));
            if (replaceDialogue) {
              replaceDialogue = false;
              const scene = path.join(project, "src/shard-000.recite");
              const text = await readFile(scene, "utf8");
              await writeFile(scene, text.replace("meadow jasmine", "autumn jasmine"));
              continueReview = false;
              return { title: "accept" };
            }
            if (replaceSource) {
              replaceSource = false;
              await writeFile(input, (await readFile(input, "utf8")).replace("Hello,", "Howdy,"));
              return { title: "accept" };
            }
            return consent ? { title: "accept" } : undefined;
          },
          conversionWritten: (output) => assert.equal(output, destination),
          commandFailure: (detail) => errors.push(detail),
          commandProtocolFailure: (detail) => errors.push(detail),
        },
        {
          spawnProcess: (command, args, options) => {
            calls.push(args);
            if (changeAtWrite && args.includes("--output")) {
              changeAtWrite();
              changeAtWrite = undefined;
            }
            assert.equal(options.shell, false);
            return spawn(command, args, options);
          },
        },
      );
      registry.register([]);

      await api.commands.executeCommand("recite.import");
      assert.deepEqual(errors, []);
      assert.equal(calls.length, 1);
      assert.ok(!calls[0].includes("--output"));
      assert.ok(calls[0].includes(input));
      await assert.rejects(stat(imported), { code: "ENOENT" });

      continueReview = true;
      replaceSource = true;
      await api.commands.executeCommand("recite.import");
      assert.ok(calls.every((args) => !args.includes("--output")));
      await assert.rejects(stat(imported), { code: "ENOENT" });
      await copyFile(path.join(fixtures, "import/market.ink"), input);
      consent = true;
      inspected = false;
      const beforeWrite = confirmations;
      changeAtWrite = () => {
        writeFileSync(input, readFileSync(input, "utf8").replace("Hello,", "Goodbye,"));
        consent = false;
      };
      await api.commands.executeCommand("recite.import");
      assert.equal(changeAtWrite, undefined);
      assert.equal(confirmations, beforeWrite + 2);
      await assert.rejects(stat(imported), { code: "ENOENT" });
      assert.ok(!(await readdir(root)).some((name) => name.startsWith(".recite-conversion-")));
      consent = true;
      const importResult = await api.commands.executeCommand("recite.import");
      assert.equal(importResult?.terminal.data.project.value, imported);
      assert.ok(calls.at(-1).includes("--accept-partial"));
      assert.ok((await stat(imported)).isDirectory());

      destination = exported;
      inspected = false;
      const beforeReview = reviews;
      const beforeConfirmation = confirmations;
      continueReview = false;
      await api.commands.executeCommand("recite.export");
      assert.equal(reviews, beforeReview + 1);
      assert.equal(confirmations, beforeConfirmation);
      await assert.rejects(stat(exported), { code: "ENOENT" });
      continueReview = true;
      replaceDialogue = true;
      await api.commands.executeCommand("recite.export");
      assert.equal(reviews, beforeReview + 3);
      assert.equal(confirmations, beforeConfirmation + 1);
      await assert.rejects(stat(exported), { code: "ENOENT" });
      continueReview = true;
      changeAtWrite = () => {
        const scene = path.join(project, "src/shard-000.recite");
        writeFileSync(
          scene,
          readFileSync(scene, "utf8").replace("autumn jasmine", "winter jasmine"),
        );
        continueReview = false;
      };
      await api.commands.executeCommand("recite.export");
      assert.equal(changeAtWrite, undefined);
      assert.equal(reviews, beforeReview + 5);
      await assert.rejects(stat(exported), { code: "ENOENT" });
      continueReview = true;
      const exportResult = await api.commands.executeCommand("recite.export");
      assert.equal(exportResult?.terminal.data.outcome, "written");
      assert.ok(calls.at(-1).includes(project));
      assert.ok(calls.at(-1).includes("--accept-partial"));
      const artifact = path.join(exported, "shard-000.yarn");
      const before = await readFile(artifact, "utf8");
      assert.match(before, /winter jasmine/u);
      assert.deepEqual(errors, []);

      selected = path.join(fixtures, "import/articy/manifest.json");
      importFormat = "articy:draft X";
      inspected = false;
      await api.commands.executeCommand("recite.import");
      assert.ok(calls.at(-1).includes("articy"));
      assert.ok(!calls.at(-1).includes("--output"));
      assert.ok(inspected);
      assert.deepEqual(errors, []);

      inspected = false;
      const refusal = await api.commands.executeCommand("recite.export");
      assert.equal(refusal, undefined);
      assert.ok(errors.at(-1).includes(exported));
      assert.equal(errors.length, 1);
      assert.equal(await readFile(artifact, "utf8"), before);
      selected = path.join(root, "bad.yarnproject");
      importFormat = "Yarn";
      await writeFile(selected, "{");
      const malformed = await api.commands.executeCommand("recite.import");
      assert.equal(malformed?.terminal.event, "command.error", JSON.stringify(errors));
      assert.equal(malformed.terminal.error.code, "import_json");
      assert.equal(JSON.parse(errors.at(-1)).operation, "import");
      await registry.dispose();
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
  30_000,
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
