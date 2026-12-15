import { expect, test } from "@playwright/test";

test("skip link and both mobile menus work with a keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 900 });
  await page.goto("/reference/source-format/");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Skip to content" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator("#_top")).toBeFocused();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
  ).toBeLessThanOrEqual(1);
  const menuBox = await page.getByRole("button", { name: "Site menu", exact: true }).boundingBox();
  const headerBox = await page.getByRole("banner").boundingBox();
  expect(menuBox).not.toBeNull();
  expect(headerBox).not.toBeNull();
  expect(menuBox!.y + menuBox!.height).toBeLessThanOrEqual(headerBox!.y + headerBox!.height + 1);

  const siteMenu = page.getByRole("button", { name: "Site menu", exact: true });
  await siteMenu.focus();
  await page.keyboard.press("Enter");
  const links = page.locator("#global-menu").getByRole("link");
  await expect(links.first()).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(links.first()).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator("#global-menu")).toBeHidden();
  await expect(siteMenu).toBeFocused();

  const referenceMenu = page.getByRole("button", { name: "Reference menu", exact: true });
  await referenceMenu.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#section-menu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#section-menu")).toBeHidden();
  await expect(referenceMenu).toBeFocused();
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(page.locator("#section-menu")).toBeVisible();
});

test("search recovers after a miss and leads to the manual", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  const dialog = page.getByRole("dialog");
  const input = dialog.getByRole("textbox", { name: "Search", exact: true });
  const result = dialog.getByRole("link", { name: "First Scene", exact: true }).first();
  await input.fill("first scene");
  await expect(result).toBeVisible();
  // Pagefind falls back to the longest indexed prefix of an unknown word, so a miss must not
  // begin with any indexed word, even a one-letter key name such as `q`.
  await input.fill("zzzzqzxvbnmplkjhgfdsa987654");
  await expect(dialog.locator("[data-search-results] a")).toHaveCount(0);
  await input.fill("first scene");
  await expect(result).toBeVisible();
  await result.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/getting-started\/first-scene\/$/);
  // Full navigation must initialize a fresh controller when returning home.
  await page.getByRole("link", { name: "Recite home", exact: true }).click();
  await page.getByRole("button", { name: /^Load Recite/ }).click();
  await page.getByRole("button", { name: "Run scene", exact: true }).click();
  await expect(
    page.getByRole("list", { name: "Dialogue transcript" }).getByRole("listitem").first(),
  ).toBeVisible();
});

test("the header, running head and reference rows mark the current place", async ({ page }) => {
  await page.goto("/reference/source-format/");
  const modes = page.getByRole("navigation", { name: "Main navigation" }).first();
  await expect(modes.getByRole("link", { name: "Reference", exact: true })).toHaveAttribute(
    "aria-current",
    "true",
  );
  await expect(modes.getByRole("link", { name: "Learn", exact: true })).not.toHaveAttribute(
    "aria-current",
  );
  await expect(
    page
      .getByRole("navigation", { name: "Reference" })
      .getByRole("link", { name: "Source Format", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page.locator(".running-head").getByRole("link", { name: "Reference" }).click();
  await expect(page).toHaveURL(/\/reference\/$/);
  await page.goto("/guides/localisation/");
  await expect(modes.getByRole("link", { name: "Learn", exact: true })).toHaveAttribute(
    "aria-current",
    "true",
  );
});

test("manual theme persists and system theme follows the OS", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await page.goto("/");
  const theme = page.getByRole("group", { name: "Theme", exact: true });
  await theme.getByRole("radio", { name: "Dark", exact: true }).check();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(theme.getByRole("radio", { name: "Dark", exact: true })).toBeChecked();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  // A segment track is one radio group: arrow keys move the choice.
  await theme.getByRole("radio", { name: "Dark", exact: true }).focus();
  await page.keyboard.press("ArrowLeft");
  await expect(theme.getByRole("radio", { name: "Light", exact: true })).toBeChecked();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await theme.getByRole("radio", { name: "System", exact: true }).check();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
});
