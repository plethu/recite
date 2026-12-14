import { expect, test } from "@playwright/test";

import { expected } from "./play.js";

test("plays a scene in the browser", async ({ page }) => {
  await page.goto("/smoke/browser.html");
  const result = page.locator("#result");
  await expect(result).not.toBeEmpty();
  expect(JSON.parse((await result.textContent()) ?? "")).toEqual(expected);
});
