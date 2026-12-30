import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "bun:test";
import { undoCreation } from "../src/conversion-publish.ts";

test("rollback leaves another writer's file and empty replacement folder alone", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "recite undo "));
  try {
    const project = path.join(root, "project");
    const file = path.join(project, "story");
    await mkdir(project);
    const undoFolder = await undoCreation(project);
    await writeFile(file, "converted");
    const undoFile = await undoCreation(file);

    await rename(file, path.join(root, "previous"));
    await writeFile(file, "keep");
    await undoFile();
    assert.equal(await readFile(file, "utf8"), "keep");
    await rename(project, path.join(root, "previous-project"));
    await mkdir(project);
    await undoFolder();
    assert.ok((await stat(project)).isDirectory());
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
