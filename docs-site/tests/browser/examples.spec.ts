import { expect, test } from "@playwright/test";
import { editor, firstLine, load, opening, scene, stepUntil, write } from "./playground.ts";

test("the page opens on the example its address names, or one at random", async ({ page }) => {
  await page.goto("/?example=salt-water");
  await expect(page.getByRole("tab", { name: "salt-water.recite" })).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Example" })).toHaveValue("salt-water");
  await expect(page.getByRole("tabpanel", { name: "salt-water.recite" })).toContainText(
    "They drank salt water, {name}.",
  );

  // The choice is made before the page is drawn, from the examples the page lists.
  await page.addInitScript(() => {
    Math.random = () => 0.99;
  });
  await page.goto("/?example=nowhere");
  const last = page.getByRole("combobox", { name: "Example" }).locator("option").last();
  await expect(page.getByRole("combobox", { name: "Example" })).toHaveValue(
    (await last.getAttribute("value"))!,
  );
  await expect(page.locator("[data-example]:not([hidden])")).toHaveCount(2);
});

test("each example keeps its edits and its own values, and the address follows the choice", async ({
  page,
}) => {
  await page.goto("/?example=salt-water");
  const name = page.getByRole("textbox", { name: "name", exact: true });
  await expect(name).toBeHidden();
  await load(page);
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  const transcript = page.getByRole("list", { name: "Dialogue transcript" });
  // The reader can name the hero before the first line that uses it.
  await expect(name).toHaveValue("Sora");
  const named = await name.boundingBox();
  await run.click();
  await expect(transcript).toContainText("They drank salt water, Sora.");
  // The conditions the run adds come after the field, so it stays where the reader found it.
  await expect(page.getByRole("checkbox", { name: "drank_salt_water" })).toBeVisible();
  expect(await name.boundingBox()).toEqual(named);
  await name.fill("Kairi");
  await run.click();
  await expect(transcript).toContainText("They drank salt water, Kairi.");
  await write(page, "salt-water.recite", ":: start default\n> @ffee6p8\n  Edited here.\n-> END\n");

  const picker = page.getByRole("combobox", { name: "Example" });
  await picker.selectOption("shoulders");
  await expect(page).toHaveURL(/\?example=shoulders$/);
  await expect(transcript).toBeEmpty();
  await expect(editor(page, scene)).toContainText(":: desk default speaker=angel");
  await run.click();
  await expect(transcript).toContainText(firstLine);

  await picker.selectOption("salt-water");
  await expect(editor(page, "salt-water.recite")).toContainText("Edited here.");
  await expect(name).toHaveValue("Kairi");
  // Reset restores the example as written, its values with its files.
  await page.getByRole("button", { name: "Reset example" }).click();
  await expect(name).toHaveValue("Sora");
  await run.click();
  await expect(transcript).toContainText("They drank salt water, Sora.");
});

test("the name the reader gives reads from the next line", async ({ page }) => {
  await page.goto(opening);
  await load(page);
  const transcript = page.getByRole("list", { name: "Dialogue transcript" });
  await page.getByRole("button", { name: "Run scene", exact: true }).click();
  await expect(transcript).toContainText(firstLine);
  await page.getByRole("textbox", { name: "name", exact: true }).fill("Mal");
  await page.getByRole("button", { name: "Continue", exact: true }).focus();
  await stepUntil(page, async () =>
    ((await transcript.textContent()) ?? "").includes("It's two in the morning, Mal."),
  );
});

test("the files stay where they were drawn when the playground hydrates", async ({ browser }) => {
  const columnsTop = async (hydrate: boolean) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    // Without its modules the island never hydrates, but the page's inline scripts still run.
    if (!hydrate) await page.route("**/*.js", (route) => route.abort());
    await page.goto("/?example=primary");
    if (hydrate) await expect(page.getByRole("combobox", { name: "Example" })).toBeVisible();
    const top = await page
      .locator(".playground-columns")
      .evaluate((columns) => columns.getBoundingClientRect().top + scrollY);
    await page.close();
    return top;
  };
  expect(await columnsTop(true)).toBeCloseTo(await columnsTop(false), 0);
});
