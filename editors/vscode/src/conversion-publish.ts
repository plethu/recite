import { constants } from "node:fs";
import { copyFile, lstat, mkdir, readdir, rmdir, unlink } from "node:fs/promises";
import * as path from "node:path";

// Node's rename can replace an existing empty directory. Reserve each entry
// exclusively and undo only our own writes if publication fails.
export async function publishConversion(staged: string, output: string) {
  const undo: (() => Promise<void>)[] = [];
  async function copyDirectory(source: string, destination: string) {
    await mkdir(destination);
    undo.push(await undoCreation(destination));
    for (const entry of await readdir(source, { withFileTypes: true })) {
      const from = path.join(source, entry.name);
      const to = path.join(destination, entry.name);
      if (entry.isDirectory()) {
        await copyDirectory(from, to);
      } else if (entry.isFile()) {
        await copyFile(from, to, constants.COPYFILE_EXCL);
        undo.push(await undoCreation(to));
      } else {
        throw new Error(`Unexpected conversion entry: ${entry.name}`);
      }
    }
  }
  try {
    await copyDirectory(staged, output);
  } catch (error) {
    for (const remove of undo.reverse()) await remove().catch(() => {});
    throw error;
  }
}

// A path can belong to another writer by the time a later copy fails.
export async function undoCreation(entry: string) {
  const created = await lstat(entry, { bigint: true });
  return async () => {
    const current = await lstat(entry, { bigint: true });
    if (
      current.dev !== created.dev ||
      current.ino !== created.ino ||
      current.birthtimeNs !== created.birthtimeNs
    )
      return;
    if (created.isDirectory() && current.isDirectory()) await rmdir(entry);
    if (created.isFile() && current.isFile() && current.ctimeNs === created.ctimeNs)
      await unlink(entry);
  };
}
