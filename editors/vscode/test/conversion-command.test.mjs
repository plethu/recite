import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmdirSync, statSync, writeFileSync } from "node:fs";
import {
  copyFile,
  cp,
  mkdtemp,
  readFile,
  readdir,
  rename,
  rm,
  stat,
  writeFile,
} from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "bun:test";
import { createUserInterface } from "../src/user-interface.ts";
import { CommandRegistry } from "../src/commands.ts";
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
          previews: [],
          confirmationDetails: [],
          written: [],
        };
        const presentation = createUserInterface({
          ...api,
          window: {
            ...api.window,
            createOutputChannel: () => ({ appendLine() {}, show() {} }),
            showInformationMessage: (message) => ui.written.push(message),
          },
        });
        const registry = new CommandRegistry(
          api,
          {
            chooseImportFormat: async () => ui.importFormat,
            chooseImportInputs: async () => [{ scheme: "file", fsPath: ui.selected }],
            chooseExportFormat: async () => "Yarn",
            conversionPreview: (detail) => {
              ui.inspected = true;
              ui.previews.push(detail);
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
            confirmConversion: async (detail) => {
              ui.confirmations++;
              ui.confirmationDetails.push(detail);
              return ui.consent ? { title: "accept" } : undefined;
            },
            confirmPartialConversion: async (output) => {
              ui.confirmations++;
              ui.confirmationDetails.push(output);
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
            conversionPlayable: presentation.conversionPlayable,
            conversionNeedsRepair: presentation.conversionNeedsRepair,
            conversionWritten: (output) => {
              assert.equal(output.split("\n")[0], ui.destination);
              presentation.conversionWritten(output);
            },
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
              if (args[0] === "publish-conversion" && ui.incompatibleCli)
                return spawn(command, ["--version"], options);
              const child = spawn(command, args, options);
              if (args[0] === "publish-conversion" && ui.previewDuringPublish)
                ui.concurrent = registry.finite("import", ["--from", "ink", input], {
                  diagnostics: false,
                });
              const outputFlag = args.indexOf("--output");
              if (outputFlag >= 0 && ui.afterStage) {
                const afterStage = ui.afterStage;
                child.once("close", () => afterStage(args[outputFlag + 1]));
              }
              return child;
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
    const write = calls.findLast((args) => args.includes("--output"));
    assert.ok(write.includes("--accept-partial"));
    assert.deepEqual(
      write.slice(write.indexOf("--guide-root"), write.indexOf("--guide-root") + 2),
      ["--guide-root", imported],
    );
    assert.ok((await stat(imported)).isDirectory());

    assert.deepEqual(errors, []);
  },
);

conversionTest(
  "changing only the generated dialogue text at staging requires fresh approval",
  async ({ api, ui, calls, errors, root, imported }) => {
    ui.importFormat = "JSON";
    ui.selected = path.join(root, "harbour.json");
    const document = JSON.parse(
      await readFile(path.join(fixtures, "import/undeclared-speaker.json"), "utf8"),
    );
    const line = document.files[0].blocks[0].statements[0];
    line.speaker = "operator";
    await writeFile(ui.selected, JSON.stringify(document));

    ui.consent = true;
    ui.changeAtWrite = () => {
      line.text = "Mind the tide.";
      writeFileSync(ui.selected, JSON.stringify(document));
      ui.consent = false;
    };
    await api.commands.executeCommand("recite.import");
    assert.equal(ui.confirmations, 2);
    assert.equal(calls.filter((args) => args.includes("--output")).length, 1);
    assert.ok(calls.every((args) => !args.includes("--accept-partial")));
    await assert.rejects(stat(imported), { code: "ENOENT" });
    assert.deepEqual(errors, []);
  },
);

conversionTest(
  "repair import gives actionable guidance before consent and after publication",
  async ({ api, ui, calls, errors, root, imported }) => {
    ui.importFormat = "JSON";
    ui.selected = path.join(root, "harbour.json");
    await copyFile(path.join(fixtures, "import/undeclared-speaker.json"), ui.selected);
    ui.continueReview = true;
    await api.commands.executeCommand("recite.import");
    assert.match(ui.previews[0], /sources need repair/u);
    assert.match(ui.previews[0], /did you mean `operator`/u);
    assert.match(ui.confirmationDetails[0], /sources need repair/u);
    assert.equal(calls.length, 1);
    await assert.rejects(stat(imported), { code: "ENOENT" });

    const repairSource = await readFile(ui.selected, "utf8");
    await writeFile(ui.selected, repairSource.replace('"operatr"', '"operator"'));
    ui.consent = true;
    ui.changeAtWrite = () => writeFileSync(ui.selected, repairSource);
    const result = await api.commands.executeCommand("recite.import");
    assert.equal(result.terminal.data.readiness, "needs_repair");
    assert.equal(ui.confirmations, 3);
    assert.match(ui.confirmationDetails[1], /dialogue can play/u);
    assert.match(ui.confirmationDetails[2], /sources need repair/u);
    const writes = calls.filter((args) => args.includes("--output"));
    assert.equal(writes.length, 2);
    assert.ok(!writes[0].includes("--accept-partial"));
    assert.ok(writes[1].includes("--accept-partial"));
    assert.match(ui.written[0], /sources need repair.*recite project validate/u);
    assert.doesNotMatch(ui.written[0], /recite play|dialogue can play/u);
    assert.match(
      await readFile(path.join(imported, "src/dock.recite"), "utf8"),
      /speaker=operatr/u,
    );
    await assert.rejects(stat(path.join(imported, "build")), { code: "ENOENT" });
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
    assert.ok(calls.findLast((args) => args.includes("--output")).includes(project));
    assert.ok(calls.findLast((args) => args.includes("--output")).includes("--accept-partial"));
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

conversionTest(
  "export publishes the staged directory as one tree after a competing replacement",
  async ({ api, ui, calls, errors, exported, root }) => {
    ui.destination = exported;
    ui.consent = true;
    ui.continueReview = true;
    ui.afterStage = (staged) => {
      assert.equal(path.dirname(path.dirname(staged)), root);
      assert.throws(() => statSync(exported), { code: "ENOENT" });
      mkdirSync(exported);
      rmdirSync(exported);
      mkdirSync(exported);
      writeFileSync(path.join(exported, "shard-000.yarn"), "competing output");
    };
    assert.equal(await api.commands.executeCommand("recite.export"), undefined);
    assert.equal(errors.length, 1);
    assert.ok(errors[0].includes(exported));
    assert.deepEqual(ui.written, []);
    assert.deepEqual(await readdir(exported), ["shard-000.yarn"]);
    assert.equal(await readFile(path.join(exported, "shard-000.yarn"), "utf8"), "competing output");
    assert.deepEqual(
      (await readdir(root)).filter((name) => name.startsWith(".recite-conversion-")),
      [],
    );

    // Move the competing tree aside as a user could before retrying.
    const saved = path.join(root, "saved competitor");
    await rename(exported, saved);
    let staged;
    ui.afterStage = (project) => {
      staged = statSync(project, { bigint: true });
      assert.throws(() => statSync(exported), { code: "ENOENT" });
    };
    const result = await api.commands.executeCommand("recite.export");
    assert.equal(result.terminal.data.project.value, exported);
    const published = await stat(exported, { bigint: true });
    assert.equal(published.dev, staged.dev);
    assert.equal(published.ino, staged.ino);
    assert.match(await readFile(path.join(exported, "shard-000.yarn"), "utf8"), /meadow jasmine/u);
    assert.equal(await readFile(path.join(saved, "shard-000.yarn"), "utf8"), "competing output");
    const publications = calls.filter(([command]) => command === "publish-conversion");
    assert.equal(publications.length, 2);
    assert.equal(publications[1][1], "--");
    assert.equal(publications[1][3], exported);
    assert.deepEqual(
      (await readdir(root)).filter((name) => name.startsWith(".recite-conversion-")),
      [],
    );
  },
);

conversionTest(
  "a concurrent preview cannot hide the result of a committed publication",
  async ({ api, ui, errors, imported }) => {
    ui.consent = true;
    ui.continueReview = true;
    ui.previewDuringPublish = true;
    const result = await api.commands.executeCommand("recite.import");
    await ui.concurrent;
    assert.equal(result?.terminal.data.project.value, imported);
    assert.equal(ui.written.length, 1);
    assert.deepEqual(errors, []);
    await api.commands.executeCommand("recite.import");
    await ui.concurrent;
    assert.equal(errors.length, 1);
    assert.ok(errors[0].includes(imported));
    assert.equal(ui.written.length, 1);
  },
);

conversionTest(
  "import cleans up when the CLI does not acknowledge publication",
  async ({ api, ui, errors, imported, root }) => {
    ui.consent = true;
    ui.continueReview = true;
    ui.incompatibleCli = true;
    assert.equal(await api.commands.executeCommand("recite.import"), undefined);
    assert.match(errors[0], /did not confirm conversion publication/u);
    assert.deepEqual(ui.written, []);
    await assert.rejects(stat(imported), { code: "ENOENT" });
    assert.deepEqual(
      (await readdir(root)).filter((name) => name.startsWith(".recite-conversion-")),
      [],
    );
  },
);

conversionTest(
  "import abandons the staged tree when workspace trust is withdrawn",
  async ({ api, ui, calls, errors, imported, root }) => {
    ui.consent = true;
    ui.continueReview = true;
    ui.afterStage = () => Object.defineProperty(api.workspace, "isTrusted", { value: false });
    assert.equal(await api.commands.executeCommand("recite.import"), undefined);
    assert.ok(calls.some((args) => args.includes("--output")));
    assert.ok(calls.every(([command]) => command !== "publish-conversion"));
    assert.deepEqual(errors, []);
    assert.deepEqual(ui.written, []);
    await assert.rejects(stat(imported), { code: "ENOENT" });
    assert.deepEqual(
      (await readdir(root)).filter((name) => name.startsWith(".recite-conversion-")),
      [],
    );
  },
);
