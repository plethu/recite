import { z } from "astro/zod";

const text = z.string().trim().min(1);

export const documentSchema = z.strictObject({ title: text, description: text });

/** One playground example: its title in the picker, and the text its scene's values start as. The
 * lead example opens without script and gives the landing page its excerpt. */
export const exampleSchema = z.strictObject({
  title: text,
  lead: z.boolean().default(false),
  values: z.record(z.string(), z.string()).default({}),
});

/** One tool in the landing page's comparison. */
export const comparisonSchema = z.strictObject({ title: text, order: z.int() });

export const showcaseSchema = z
  .strictObject({
    title: text,
    summary: text,
    projectUrl: z.url({ protocol: /^https$/ }),
    draft: z.boolean().default(false),
    image: text.optional(),
    imageAlt: text.optional(),
  })
  .refine((entry) => Boolean(entry.image) === Boolean(entry.imageAlt), {
    message: "A showcase image and its alternative text must be supplied together.",
    path: ["imageAlt"],
  });

/** A content file's ID, which is also its path on the site: `guides/index.md` is `guides`. Names
 * that would need rewriting to become a URL fail instead. */
export function entryId(file: string) {
  if (!/^(?:[a-z0-9-]+\/)*[a-z0-9-]+\.md$/.test(file))
    throw new Error(`Unsafe content path: ${file}`);
  return file.replace(/(?:^|\/)index\.md$/, "").replace(/\.md$/, "");
}
