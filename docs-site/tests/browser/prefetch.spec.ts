import { expect, test, type Locator } from "@playwright/test";

for (const [how, reach] of [
  ["the pointer rests on it", (link: Locator) => link.hover()],
  ["a keyboard reaches it", (link: Locator) => link.focus()],
] as const) {
  test(`a link fetches its page once ${how}, and not before`, async ({ page, context }) => {
    const fetched: string[] = [];
    context.on("request", (request) => fetched.push(new URL(request.url()).pathname));
    await page.goto("/");
    const link = page.getByRole("link", { name: "Write a first scene" });
    const target = new URL((await link.getAttribute("href"))!, page.url()).pathname;
    await page.waitForTimeout(500);
    expect(fetched).not.toContain(target);
    await reach(link);
    await expect.poll(() => fetched.includes(target)).toBe(true);
  });
}
