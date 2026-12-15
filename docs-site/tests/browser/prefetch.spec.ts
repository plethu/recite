import { expect, test } from "@playwright/test";

test("a link fetches its page once the pointer rests on it, and not before", async ({
  page,
  context,
}) => {
  const fetched: string[] = [];
  context.on("request", (request) => fetched.push(new URL(request.url()).pathname));
  await page.goto("/");
  const link = page.getByRole("link", { name: "Write a first scene" });
  const target = new URL((await link.getAttribute("href"))!, page.url()).pathname;
  await page.waitForTimeout(500);
  expect(fetched).not.toContain(target);
  await link.hover();
  await expect.poll(() => fetched.includes(target)).toBe(true);
});

test("a link reached by keyboard fetches its page too", async ({ page, context }) => {
  const fetched: string[] = [];
  context.on("request", (request) => fetched.push(new URL(request.url()).pathname));
  await page.goto("/");
  const link = page.getByRole("link", { name: "Write a first scene" });
  const target = new URL((await link.getAttribute("href"))!, page.url()).pathname;
  await link.focus();
  await expect.poll(() => fetched.includes(target)).toBe(true);
});
