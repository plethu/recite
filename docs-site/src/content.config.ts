import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { comparisonSchema, documentSchema, entryId, showcaseSchema } from "./lib/schemas.ts";

function folder(base: string) {
  return glob({ base, pattern: "**/*.md", generateId: ({ entry }) => entryId(entry) });
}

export const collections = {
  docs: defineCollection({ loader: folder("src/content/docs"), schema: documentSchema }),
  showcase: defineCollection({ loader: folder("src/content/showcase"), schema: showcaseSchema }),
  comparisons: defineCollection({
    loader: folder("src/content/comparisons"),
    schema: comparisonSchema,
  }),
};
