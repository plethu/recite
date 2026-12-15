import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import {
  comparisonSchema,
  documentSchema,
  entryId,
  exampleSchema,
  showcaseSchema,
} from "./lib/schemas.ts";

function folder(base: string) {
  return glob({ base, pattern: "**/*.md", generateId: ({ entry }) => entryId(entry) });
}

export const collections = {
  docs: defineCollection({ loader: folder("src/content/docs"), schema: documentSchema }),
  showcase: defineCollection({ loader: folder("src/content/showcase"), schema: showcaseSchema }),
  // Each example is a folder of the Recite project it runs: a scene, its schema and this file.
  examples: defineCollection({
    loader: glob({
      base: "../fixtures/playground",
      pattern: "*/example.json",
      generateId: ({ entry }) => entry.split("/")[0]!,
    }),
    schema: exampleSchema,
  }),
  comparisons: defineCollection({
    loader: folder("src/content/comparisons"),
    schema: comparisonSchema,
  }),
};
