import { readdir, readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { getCollection } from "astro:content";
import type { Example } from "../islands/Playground.tsx";

const schemaFile = "schema.toml";

/** The playground's examples, the lead first and the rest by title, each with its scene and schema. */
export async function playgroundExamples(): Promise<Example[]> {
  const entries = await getCollection("examples");
  const leads = entries.filter(({ data }) => data.lead);
  if (leads.length !== 1) {
    throw new Error(`One playground example must lead; ${leads.length} do.`);
  }
  const examples = await Promise.all(
    entries.map(async ({ id, data, filePath }) => {
      if (!filePath) throw new Error(`The playground example ${id} has no folder.`);
      const folder = dirname(filePath);
      const scenes = (await readdir(folder)).filter((name) => name.endsWith(".recite"));
      if (scenes.length !== 1) {
        throw new Error(`The playground example ${id} needs one scene; it has ${scenes.length}.`);
      }
      const [scene, schema] = await Promise.all(
        [scenes[0]!, schemaFile].map((name) => readFile(join(folder, name), "utf8")),
      );
      const example: Example = {
        id,
        title: data.title,
        values: data.values,
        files: [
          { name: scenes[0]!, language: "recite", text: scene! },
          { name: schemaFile, language: "toml", text: schema! },
        ],
      };
      return { lead: data.lead, example };
    }),
  );
  return examples
    .sort(
      (a, b) =>
        Number(b.lead) - Number(a.lead) || a.example.title.localeCompare(b.example.title, "en"),
    )
    .map(({ example }) => example);
}
