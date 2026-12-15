import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";

// The editors draw only the lines near the view, so tests take the files' text from the source.
const project = (name: string) =>
  readFileSync(new URL(`../../../fixtures/playground/${name}`, import.meta.url), "utf8");
export const scene = "shoulders.recite";
export const shoulders = project(`shoulders/${scene}`);
export const schemaSource = project("shoulders/schema.toml");
// The page opens on a random example unless its address names one.
export const opening = "/?example=shoulders";
export const firstLine = "Look who's still up.";

/**
 * Replace a playground file's text as a person would: select all through the editor, then type.
 * Locator `fill` selects in the DOM, which the editor redraws whenever its highlighting or
 * language server updates, so the typed text can land beside the old instead of replacing it.
 */
export async function write(page: Page, name: string, text: string) {
  await page.getByRole("textbox", { name, exact: true }).click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.insertText(text);
}

export async function load(page: Page) {
  await page.getByRole("button", { name: /^Load Recite/ }).click();
  await expect(page.getByRole("button", { name: "Run scene", exact: true })).toBeFocused();
}

export const editor = (page: Page, name: string) =>
  page.getByRole("textbox", { name, exact: true });

export async function showFile(page: Page, name: string) {
  await page.getByRole("tab", { name, exact: true }).click();
}

/** Press Enter on Continue until `done` holds, as a keyboard reader steps through lines. */
export async function stepUntil(page: Page, done: () => Promise<boolean>) {
  const next = page.getByRole("button", { name: "Continue", exact: true });
  const status = page.getByRole("status");
  for (let step = 0; step < 12; step += 1) {
    // Each step runs in the worker; its result decides what comes next.
    await expect(status).not.toHaveText("Running…");
    if (await done()) return;
    await expect(next).toBeFocused();
    await page.keyboard.press("Enter");
  }
  expect(await done()).toBe(true);
}
