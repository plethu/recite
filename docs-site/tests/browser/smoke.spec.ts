import { expect, test } from "@playwright/test";

test("landing page leads into the manual", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("A dialogue language for games");
  await expect(page.getByRole("heading", { level: 2, name: "Try a scene" })).toBeVisible();
  await expect(
    page.getByRole("heading", { level: 2, name: "Where Recite fits in your game" }),
  ).toBeVisible();
  await expect(page.getByRole("heading", { level: 2, name: "Why Recite exists" })).toBeVisible();
  // Whichever example the page opened on, its scene is on show.
  await expect(page.getByRole("tabpanel").first()).toContainText(" default speaker=");
  await page.getByRole("link", { name: "Write a first scene" }).click();
  await expect(page).toHaveURL(/\/getting-started\/first-scene\/$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("First Scene");
});

test("landing page compares dialogue tools in tabs a keyboard can use", async ({ page }) => {
  await page.goto("/");
  const tabs = page.getByRole("tablist", { name: "Compared with other tools" });
  const ink = tabs.getByRole("tab", { name: "Ink", exact: true });
  await expect(ink).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "Ink" })).toContainText("stable ID");
  await expect(page.getByRole("tabpanel", { name: "Ink" }).getByRole("listitem")).toHaveCount(3);
  await ink.focus();
  await page.keyboard.press("ArrowRight");
  const articy = tabs.getByRole("tab", { name: "articy:draft X" });
  await expect(articy).toBeFocused();
  await expect(articy).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "articy:draft X" })).toContainText("Git");
  await expect(page.locator("#compare").getByRole("tabpanel")).toHaveCount(1);
  await page.keyboard.press("End");
  await expect(tabs.getByRole("tab", { name: "Engine plugins" })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(ink).toBeFocused();
  await tabs.getByRole("tab", { name: "Yarn Spinner" }).click();
  await expect(page.getByRole("tabpanel", { name: "Yarn Spinner" })).toContainText(
    "typed requests",
  );

  await tabs.getByRole("tab", { name: "Ink", exact: true }).click();
  await page
    .getByRole("tabpanel", { name: "Ink" })
    .getByRole("link", { name: /import/ })
    .click();
  await expect(page).toHaveURL(/\/migration\/ink\/$/);
});

test("on a phone the tool tabs stay one row that scrolls to the selected tab", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/");
  const tabs = page.getByRole("tablist", { name: "Compared with other tools" });
  const ink = tabs.getByRole("tab", { name: "Ink", exact: true });
  const plugins = tabs.getByRole("tab", { name: "Engine plugins" });
  await ink.scrollIntoViewIfNeeded();
  const [first, last] = [await ink.boundingBox(), await plugins.boundingBox()];
  expect(last!.y).toBe(first!.y);
  await expect(tabs).toHaveAttribute("data-more-after", "");
  await ink.focus();
  await page.keyboard.press("End");
  // Firefox and WebKit end the scroll range on a whole pixel, leaving a sub-pixel sliver clipped.
  await expect(plugins).toBeInViewport({ ratio: 0.99 });
  await expect(tabs).toHaveAttribute("data-more-before", "");
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow).toBeLessThanOrEqual(1);
});

test("landing page shows every comparison as a section without JavaScript", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.getByRole("tab")).toHaveCount(0);
  await expect(page.getByRole("tabpanel")).toHaveCount(0);
  for (const tool of ["Ink", "articy:draft X", "Yarn Spinner", "Engine plugins", "Twine"]) {
    await expect(page.getByRole("heading", { level: 3, name: tool, exact: true })).toBeVisible();
  }
  await context.close();
});

test("a defined word on the landing page opens its definition and closes with Escape", async ({
  page,
}) => {
  await page.goto("/");
  const word = page.getByRole("button", { name: "convivial" });
  const definition = page.locator("#define-convivial");
  await word.click();
  await expect(definition).toBeVisible();
  await expect(definition.getByRole("link", { name: "Tools for Conviviality" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(definition).toBeHidden();
  await expect(word).toBeFocused();
});

test("every page header links to the source on GitHub", async ({ page }) => {
  await page.goto("/reference/");
  await expect(page.getByRole("link", { name: "Recite on GitHub" })).toHaveAttribute(
    "href",
    "https://github.com/plethu/recite",
  );
});

test("a link to one tool opens its tab and shows the comparison", async ({ page }) => {
  await page.goto("/#compare-yarn-spinner");
  await expect(page.getByRole("tab", { name: "Yarn Spinner" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByRole("tabpanel", { name: "Yarn Spinner" })).toBeInViewport();
  await page.evaluate(() => (location.hash = "#compare-twine"));
  await expect(page.getByRole("tab", { name: "Twine" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("tabpanel", { name: "Twine" })).toBeInViewport();
});
test("landing page reflows and records visual evidence", async ({ page }, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  for (const width of [320, 390, 768, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/");
    await expect(page.locator(".scene-script")).toBeVisible();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(overflow, `horizontal overflow at ${width}px`).toBeLessThanOrEqual(1);
    if (width !== 768) {
      await testInfo.attach(`landing-${width}`, {
        body: await page.screenshot({ fullPage: true }),
        contentType: "image/png",
      });
    }
  }
});

test("the old comparison page leads to the landing comparison", async ({ page }) => {
  await page.goto("/guides/alternatives/");
  await expect(page).toHaveURL(/\/#compare$/);
  await expect(page.getByRole("tablist", { name: "Compared with other tools" })).toBeVisible();
});

test("source and manual remain available without JavaScript", async ({ browser }) => {
  const colors = new Set<string>();
  for (const colorScheme of ["light", "dark"] as const) {
    const context = await browser.newContext({
      javaScriptEnabled: false,
      colorScheme,
      viewport: { width: 390, height: 900 },
    });
    try {
      const page = await context.newPage();
      await page.goto("/");
      // The lead example's files read in order, with nothing to load or choose.
      const playground = page.locator("[data-playground]");
      await expect(playground.locator('[data-example="shoulders"]')).toHaveCount(2);
      for (const figure of await playground.locator("[data-example]").all()) {
        const lead = (await figure.getAttribute("data-example")) === "shoulders";
        await (lead ? expect(figure).toBeVisible() : expect(figure).toBeHidden());
      }
      await expect(playground).toContainText(":: desk default speaker=angel");
      await expect(playground).toContainText('[producer]\nid = "shoulders"');
      await expect(page.getByRole("combobox", { name: "Example" })).toBeHidden();
      await expect(page.getByRole("button", { name: /^Load Recite/ })).toBeHidden();
      await expect(page.getByRole("button", { name: "Run scene" })).toBeHidden();
      await expect(page.getByRole("group", { name: "Theme", exact: true })).toBeHidden();
      colors.add(await page.locator("body").evaluate((body) => getComputedStyle(body).color));
      await page.getByRole("button", { name: "Site menu", exact: true }).click();
      await expect(page.locator("#global-menu")).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(page.locator("#global-menu")).toBeHidden();
      await page.getByRole("link", { name: "Read the source format" }).click();
      await expect(page.getByRole("heading", { level: 1 })).toHaveText("Source Format");
    } finally {
      await context.close();
    }
  }
  expect(colors.size).toBe(2);
});

test("long manual code blocks can be scrolled with a keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/getting-started/first-scene/");
  const blocks = page.locator("pre");
  const index = await blocks.evaluateAll((items) =>
    items.findIndex((item) => item.scrollWidth > item.clientWidth),
  );
  expect(index).toBeGreaterThanOrEqual(0);
  const block = blocks.nth(index);
  await expect(block).toHaveAttribute("tabindex", "0");
  await block.focus();
  await expect(block).toBeFocused();
  const before = await block.evaluate((item) => item.scrollLeft);
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => block.evaluate((item) => item.scrollLeft)).toBeGreaterThan(before);
});

test("wide manual tables can be scrolled with a keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto("/guides/distribution/");
  const tables = page.locator("table");
  // Exercise genuinely wide authored content independently of platform fonts.
  await tables.first().evaluate((table) => {
    for (const row of table.querySelectorAll("tr")) {
      for (let column = 0; column < 24; column += 1) {
        const cell = document.createElement(row.closest("thead") ? "th" : "td");
        cell.textContent = `column-${column}`;
        row.append(cell);
      }
    }
  });
  const index = await tables.evaluateAll((items) =>
    items.findIndex((item) => item.scrollWidth > item.clientWidth),
  );
  expect(index).toBeGreaterThanOrEqual(0);
  const table = tables.nth(index);
  await table.focus();
  await expect(table).toBeFocused();
  const before = await table.evaluate((item) => item.scrollLeft);
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => table.evaluate((item) => item.scrollLeft)).toBeGreaterThan(before);
});

test("showcase is honest about adoption and excludes investigation fixtures and drafts", async ({
  page,
}) => {
  await page.goto("/showcase/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Projects using Recite");
  await expect(page.getByText("No projects are featured here yet.", { exact: true })).toBeVisible();
  for (const route of [
    "/showcase/junction/",
    "/about/",
    "/learn/first-scene/",
    "/release-notes/",
    "/reference/schema/",
    "/adapters/authoring-refresh/",
  ]) {
    expect((await page.request.get(route)).status(), route).toBe(404);
  }
});

test("landing excerpt keeps every source line on one row", async ({ page }) => {
  // A wrapped Recite line restarts at column 0, which reads as broken indentation.
  for (const width of [320, 375, 900, 1024, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/");
    const extra = await page.locator(".scene-leaf pre").evaluate((pre: HTMLElement) => {
      const copy = pre.cloneNode(true) as HTMLElement;
      Object.assign(copy.style, {
        position: "absolute",
        visibility: "hidden",
        whiteSpace: "pre",
        width: `${pre.clientWidth}px`,
      });
      pre.after(copy);
      const difference = pre.offsetHeight - copy.offsetHeight;
      copy.remove();
      return difference;
    });
    expect(extra, `excerpt wraps at ${width}px`).toBeLessThanOrEqual(1);
  }
});
