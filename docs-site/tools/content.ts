import { file, Glob } from "bun";
import { resolve } from "node:path";
import matter from "gray-matter";
import * as v from "valibot";
import { showcaseSchema } from "../src/showcase-schema.ts";
import type { Project } from "../src/showcase-schema.ts";
import { slug } from "github-slugger";
import { createMarkdown, fencedLanguages } from "./markdown.ts";
import type { Heading } from "./markdown.ts";

const docsSchema = v.strictObject({
  title: v.pipe(v.string(), v.trim(), v.nonEmpty()),
  description: v.pipe(v.string(), v.trim(), v.nonEmpty()),
});
export interface DocumentContent {
  url: string;
  title: string;
  description: string;
  html: string;
  headings: Heading[];
  section: "guide" | "reference";
}
/** One tool's section of the comparison page, as the landing page shows it. */
export interface Comparison {
  id: string;
  name: string;
  html: string;
}

/** The landing page's comparison: one tool per level-two section. */
const comparisonFile = "src/content/landing/comparisons.md";

export const redirects = [
  ...["dialogue-system-for-unity", "dialogue-manager", "dialogic", "clyde"].map((name) => ({
    from: `/migration/${name}/`,
    to: `/migration/manual/#${name}`,
  })),
  { from: "/guides/alternatives/", to: "/#compare" },
];

export function contentUrl(name: string, prefix = "") {
  if (!/^(?:[a-z0-9-]+\/)*[a-z0-9-]+\.md$/.test(name))
    throw new Error(`Unsafe content path: ${name}`);
  return `${prefix}/${name
    .replace(/(?:^|\/)index\.md$/, "")
    .replace(/\.md$/, "")
    .replace(/\/$/, "")}/`.replace(/\/+/g, "/");
}

async function sources(root: string) {
  const files: string[] = [];
  for await (const name of new Glob("**/*.md").scan({
    cwd: root,
    onlyFiles: true,
    followSymlinks: false,
  }))
    files.push(name);
  return Promise.all(
    files
      .filter((name) => name.endsWith(".md"))
      .sort()
      .map(async (name) => ({ name, ...matter(await file(resolve(root, name)).text()) })),
  );
}

export async function loadContent(root: string) {
  const [docs, showcase, comparisonSource] = await Promise.all([
    sources(resolve(root, "src/content/docs")),
    sources(resolve(root, "src/content/showcase")),
    file(resolve(root, comparisonFile)).text(),
  ]);
  const languages = fencedLanguages([...docs, ...showcase].map(({ content }) => content));
  const markdown = await createMarkdown(languages);
  try {
    const documents: DocumentContent[] = docs.map(({ name, data, content }) => {
      const metadata = validate(docsSchema, data, name);
      return {
        ...metadata,
        url: contentUrl(name),
        section: name.startsWith("reference/") ? "reference" : "guide",
        ...markdown.render(content),
      };
    });
    const projects: Project[] = showcase.flatMap(({ name, data, content }) => {
      const metadata = validate(showcaseSchema, data, `showcase/${name}`);
      return metadata.draft
        ? []
        : [
            {
              ...metadata,
              url: contentUrl(name, "/showcase"),
              html: markdown.render(content).html,
            },
          ];
    });
    const comparisons = comparisonsOf(comparisonSource).map(({ name, body }) => ({
      id: `compare-${slug(name)}`,
      name,
      html: markdown.render(body).html,
    }));
    return { documents, projects, comparisons };
  } finally {
    markdown.dispose();
  }
}

export function comparisonsOf(source: string) {
  const sections = source
    .split(/^## /m)
    .slice(1)
    .map((part) => {
      const end = part.indexOf("\n");
      return { name: part.slice(0, end).trim(), body: part.slice(end + 1).trim() };
    });
  if (sections.length < 2) throw new Error(`${comparisonFile} needs a "##" section per tool.`);
  return sections;
}

function validate<const T extends v.GenericSchema>(
  schema: T,
  data: unknown,
  file: string,
): v.InferOutput<T> {
  const result = v.safeParse(schema, data);
  if (!result.success)
    throw new Error(
      `${file}: ${result.issues.map((issue) => `${v.getDotPath(issue) ?? "metadata"}: ${issue.message}`).join("; ")}`,
    );
  return result.output;
}
