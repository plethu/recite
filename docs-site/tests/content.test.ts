import assert from "node:assert/strict";
import { test } from "bun:test";
import { comparisonSchema, documentSchema, entryId, showcaseSchema } from "../src/lib/schemas.ts";

const project = {
  title: "Test project",
  summary: "Test metadata",
  projectUrl: "https://example.com/",
};

test("content paths become URLs, and names that would need rewriting fail", () => {
  assert.equal(entryId("reference/index.md"), "reference");
  assert.equal(entryId("getting-started/first-scene.md"), "getting-started/first-scene");
  assert.equal(entryId("game.md"), "game");
  for (const name of ["../outside.md", "/outside.md", "a/../../outside.md", "not a slug.md"])
    assert.throws(() => entryId(name), /Unsafe content path/);
});

test("documents need a title and description, and nothing else", () => {
  assert.equal(documentSchema.safeParse({ title: "Manual", description: "Read me" }).success, true);
  for (const data of [
    { title: "Manual", description: 42 },
    { title: "Manual", description: " " },
    { title: "Manual", description: "Read me", draft: true },
  ])
    assert.equal(documentSchema.safeParse(data).success, false);
});

test("comparisons are ordered by an integer", () => {
  assert.equal(comparisonSchema.safeParse({ title: "Ink", order: 2 }).success, true);
  for (const order of ["first", 1.5])
    assert.equal(comparisonSchema.safeParse({ title: "Ink", order }).success, false);
});

test("showcase defaults to public and rejects investigation-only metadata", () => {
  assert.equal(showcaseSchema.parse(project).draft, false);
  assert.equal(showcaseSchema.parse({ ...project, draft: true }).draft, true);
  assert.equal(showcaseSchema.safeParse({ ...project, fixture: true }).success, false);
});

test("showcase metadata requires a real HTTPS project URL", () => {
  for (const projectUrl of ["not-a-url", "http://example.com/", "javascript:alert(1)"]) {
    const result = showcaseSchema.safeParse({ ...project, projectUrl });
    assert.equal(result.success, false);
    assert.deepEqual(result.error?.issues[0]?.path, ["projectUrl"]);
  }
});

test("showcase images require paired nonempty alternative text", () => {
  for (const image of [
    { image: "/example.svg" },
    { imageAlt: "An example" },
    { image: "/example.svg", imageAlt: "" },
  ]) {
    assert.equal(showcaseSchema.safeParse({ ...project, ...image }).success, false);
  }
  const paired = { ...project, image: "/example.svg", imageAlt: "An example" };
  assert.equal(showcaseSchema.safeParse(paired).success, true);
});
