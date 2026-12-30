import { constants } from "node:fs";
import { copyFile, mkdir, readdir, rmdir, unlink } from "node:fs/promises";
import * as path from "node:path";

// Node's rename can replace an existing empty directory. Reserve each entry
// exclusively and undo only our own writes if publication fails.
export async function publishConversion(staged: string, output: string) {
  const undo: (() => Promise<void>)[] = [];
  async function copyDirectory(source: string, destination: string) {
    await mkdir(destination);
    undo.push(() => rmdir(destination));
    for (const entry of await readdir(source, { withFileTypes: true })) {
      const from = path.join(source, entry.name);
      const to = path.join(destination, entry.name);
      if (entry.isDirectory()) {
        await copyDirectory(from, to);
      } else if (entry.isFile()) {
        await copyFile(from, to, constants.COPYFILE_EXCL);
        undo.push(() => unlink(to));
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
