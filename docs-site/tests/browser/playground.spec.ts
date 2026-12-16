import { expect, test } from "@playwright/test";
import {
  editor,
  firstLine,
  load,
  opening,
  scene,
  schemaSource,
  showFile,
  shoulders,
  stepUntil,
  write,
} from "./playground.ts";

const testSchema = `schema_version = 1

[producer]
id = "browser-test"

[effects.record]
modes = ["blocking"]
params = [{ name = "value", type = "int" }]

[effects.note]
modes = ["deferred"]
params = [{ name = "text", type = "string" }]
`;

test("nothing loads until asked; one module serves both workers; both branches play by keyboard", async ({
  page,
}) => {
  const fetched: string[] = [];
  page.on("request", (request) => {
    const file = new URL(request.url()).pathname.split("/").pop() ?? "";
    if (/^(load\.|.*worker).*\.js$|\.wasm$/.test(file)) fetched.push(file);
  });
  let workers = 0;
  page.on("worker", () => {
    workers += 1;
  });
  await page.goto(opening);
  await expect(page.getByRole("tabpanel", { name: scene })).toContainText(
    ":: desk default speaker=angel",
  );
  await expect(page.getByRole("button", { name: /^Load Recite \(\d+(\.\d)? MB\)$/ })).toBeVisible();
  await expect(page.getByRole("button", { name: "Run scene", exact: true })).toBeHidden();
  expect(fetched).toEqual([]);

  await page.getByRole("button", { name: /^Load Recite/ }).focus();
  await page.keyboard.press("Enter");
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  await expect(run).toBeFocused();
  await expect(editor(page, scene)).toContainText(":: desk default speaker=angel");

  const transcript = page.getByRole("list", { name: "Dialogue transcript" });
  const bed = page.getByRole("button", { name: "I'm going to bed.", exact: true });
  const toPrompt = async () => {
    await run.focus();
    await page.keyboard.press("Enter");
    await expect(transcript).toContainText(firstLine);
    await stepUntil(page, () => bed.isVisible());
  };
  const kettle = page.getByRole("button", { name: "Fine. Put the kettle on.", exact: true });

  await toPrompt();
  await expect(transcript).toContainText("Doh-ho-ho-ho!");
  // The game hasn't said the kettle is full, so it shows but can't be chosen.
  await expect(kettle).toBeDisabled();
  // Answering while the prompt waits re-checks its replies in place, leaving the reader's focus
  // and the transcript where they were.
  const kettleFull = page.getByRole("checkbox", { name: "kettle_full" });
  const rows = await transcript.getByRole("listitem").count();
  await kettleFull.focus();
  await page.keyboard.press("Space");
  await expect(kettle).toBeEnabled();
  await expect(page.getByRole("status")).toHaveText("Replies re-checked. Choose a reply.");
  await expect(kettleFull).toBeFocused();
  await expect(transcript.getByRole("listitem")).toHaveCount(rows);
  await page.keyboard.press("Space");
  await expect(kettle).toBeDisabled();
  // A level condition takes a slider, and only a full one opens its reply.
  const kiss = page.getByRole("button", { name: /YURI ALIGNMENT/ });
  const yuri = page.getByRole("slider", { name: "yuri_alignment", exact: true });
  await expect(kiss).toBeDisabled();
  await yuri.focus();
  await page.keyboard.press("End");
  await expect(kiss).toBeEnabled();
  await expect(yuri).toBeFocused();
  // Each answer waits for a visible change, so no re-check is still in flight when Enter picks a
  // reply: the runner takes no command while a step runs.
  await page.keyboard.press("ArrowLeft");
  await expect(kiss).toBeDisabled();
  await bed.focus();
  await page.keyboard.press("Enter");
  await expect(transcript).toContainText("Bed? Bed's for people who've finished.");

  await page.getByRole("checkbox", { name: "kettle_full" }).check();
  await toPrompt();
  await kettle.focus();
  await page.keyboard.press("Enter");
  const status = page.getByRole("status");
  await stepUntil(page, async () => (await status.textContent())?.includes("ended") ?? false);
  await expect(transcript).toContainText("That's the spirit.");
  await expect(transcript).toContainText("lose_sleep");

  // The page fetched the module once; the language server and the runner each instantiated it.
  expect(fetched.filter((file) => file.endsWith(".wasm"))).toHaveLength(1);
  expect(workers).toBe(2);
});

test("the editors colour code as the prerendered files did, and check it as it changes", async ({
  page,
}) => {
  await page.goto(opening);
  const colourOf = (scope: string) =>
    page
      .locator(scope)
      // A name near the top, among the lines the editor draws first.
      .getByText("devil", { exact: true })
      .first()
      .evaluate((element) => getComputedStyle(element).color);
  const prerendered = await colourOf('[role="tabpanel"] pre');
  await load(page);
  await expect.poll(() => colourOf(".cm-content")).toBe(prerendered);

  await page.getByRole("tab", { name: scene }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("tab", { name: "schema.toml" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await write(
    page,
    "schema.toml",
    schemaSource.replace("[effects.play_sfx]", "[effects.play_sound]"),
  );
  await showFile(page, scene);
  // The scene plays the sound near its end, past the lines the editor first draws.
  await editor(page, scene).click();
  await page.keyboard.press("ControlOrMeta+End");
  await expect(page.locator(".cm-content .cm-lintRange-error").first()).toBeVisible();
});

test("edited and opened files run; real diagnostics replace invalid scenes", async ({ page }) => {
  await page.goto(opening);
  await load(page);
  const file = editor(page, scene);
  const transcript = page.getByRole("list", { name: "Dialogue transcript" });
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  await write(
    page,
    scene,
    shoulders.replace("Look who's still up.", "😀 <img src=x onerror=alert(1)>"),
  );
  await run.click();
  await expect(transcript).toContainText("😀 <img src=x onerror=alert(1)>");
  await expect(transcript.locator("img")).toHaveCount(0);
  await write(page, scene, ":: start default\n> @ffee6p8\n  😀\n-> missing\n");
  await expect(page.getByRole("button", { name: "Continue", exact: true })).toHaveCount(0);
  await run.click();
  await expect(page.getByRole("status")).toContainText("Recite found errors");
  await expect(transcript).toContainText("4:");
  await expect(transcript).toContainText("missing");
  await page.getByLabel("Open a file in this tab").setInputFiles({
    name: "opened.recite",
    mimeType: "text/plain",
    buffer: Buffer.from(":: start default\n> @ffee6p8\n  From a real file.\n-> END\n"),
  });
  await expect(file).toContainText("From a real file.");
  await run.click();
  await expect(transcript).toContainText("From a real file.");
  await page.getByRole("button", { name: "Reset example" }).click();
  await expect(file).toContainText(firstLine);
  await expect(transcript).toBeEmpty();
});

test("cycles and oversized input recover", async ({ page }) => {
  await page.goto(opening);
  await load(page);
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  await write(page, scene, ":: loop default\n-> loop\n");
  await run.click();
  await expect(page.getByRole("status")).not.toHaveText("Running…");
  await expect(page.getByRole("button", { name: "Continue", exact: true })).toHaveCount(0);
  await write(page, scene, "x".repeat(65_537));
  await run.click();
  // The page refuses the file in its own words, before the host's own limit can.
  await expect(page.getByRole("status")).toContainText("Really big");
  // A file of exactly the page's limit is within the host's too.
  const padding = "\n# " + "x".repeat(65_536 - Buffer.byteLength(shoulders) - 3);
  await write(page, scene, shoulders + padding);
  await run.click();
  await expect(page.getByRole("list", { name: "Dialogue transcript" })).toContainText(firstLine);
});

test("effect integers stay exact and memory exhaustion allows a fresh scene", async ({ page }) => {
  await page.goto(opening);
  await load(page);
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  const transcript = page.getByRole("list", { name: "Dialogue transcript" });
  await showFile(page, "schema.toml");
  await write(page, "schema.toml", testSchema);
  await showFile(page, scene);
  await write(
    page,
    scene,
    ":: start default\n! blocking record(9223372036854775807)\n> @ffee6p8\n  Request acknowledged.\n-> END\n",
  );
  await run.click();
  await expect(transcript).toContainText("record(9223372036854775807)");
  await page.getByRole("button", { name: "Mark effect done" }).click();
  await expect(transcript).toContainText("Request acknowledged.");
  // The runtime stores deferred requests; this loop exceeds the site instance's
  // memory ceiling before the runtime's silent-step limit. No engine effect runs.
  await write(page, scene, `:: loop default\n! deferred note("${"x".repeat(16_384)}")\n-> loop\n`);
  await run.click();
  await expect(page.getByRole("status")).toContainText("weaker scene");
  await expect(page.getByRole("button", { name: "Continue", exact: true })).toHaveCount(0);
  await write(page, scene, ":: start default\n> @ffee6p8\n  Fresh.\n-> END\n");
  await run.click();
  await expect(transcript).toContainText("Fresh.");
});

test("a slow load waits, a stuck one gives up, and Load can be tried again", async ({
  page,
  context,
}) => {
  await page.clock.install();
  let release: () => void = () => {};
  let reached: () => void = () => {};
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  const pending = new Promise<void>((resolve) => {
    reached = resolve;
  });
  await context.route("**/*.wasm", async (route) => {
    reached();
    await blocked;
    await route.continue();
  });
  await page.goto(opening);
  const loadButton = page.getByRole("button", { name: /^Load Recite/ });
  await loadButton.click();
  await pending;
  await page.clock.fastForward(20_000);
  await expect(page.getByRole("status")).toHaveText("Loading Recite…");
  await expect(loadButton).toBeDisabled();
  await page.clock.fastForward(45_000);
  await expect(page.getByRole("status")).toContainText("come down the clacks");
  await expect(loadButton).toBeEnabled();
  // The held download finishes now, and the retry uses it.
  release();
  await load(page);
  await page.getByRole("button", { name: "Run scene", exact: true }).click();
  await expect(page.getByRole("list", { name: "Dialogue transcript" })).toContainText(firstLine);
});

test("a language server that fails leaves editing and running working", async ({ page }) => {
  await page.route("**/language-worker-*.js", (route) => route.abort());
  await page.goto(opening);
  await load(page);
  await expect(page.getByText("The editor's checks and suggestions couldn't load.")).toBeVisible();
  await page.getByRole("button", { name: "Run scene", exact: true }).click();
  await expect(page.getByRole("list", { name: "Dialogue transcript" })).toContainText(firstLine);
});

test("Stop shows only for a step that runs long, and ends it", async ({ page }) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  // The run's worker can't start until released, so its first step outlasts Stop's delay.
  await page.route(/\/worker-[^/]+\.js$/, async (route) => {
    await held;
    await route.continue();
  });
  await page.goto(opening);
  await load(page);
  const stop = page.getByRole("button", { name: "Stop", exact: true });
  const run = page.getByRole("button", { name: "Run scene", exact: true });
  await expect(stop).toBeHidden();
  await run.click();
  await expect(stop).toBeVisible();
  await stop.click();
  await expect(page.getByRole("status")).toHaveText("Scene stopped. Run it again to start over.");
  await expect(stop).toBeHidden();
  release();
  await run.click();
  await expect(page.getByRole("list", { name: "Dialogue transcript" })).toContainText(firstLine);
  await expect(stop).toBeHidden();
});

/** Where a wrapped line's text starts, past its indent and line marker, and where its last row continues. */
async function hang(line: import("@playwright/test").Locator) {
  return line.evaluate((element) => {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    const characters: { node: Text; offset: number }[] = [];
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node as Text;
      for (let offset = 0; offset < text.length; offset += 1)
        characters.push({ node: text, offset });
    }
    const box = ({ node, offset }: { node: Text; offset: number }) => {
      const range = document.createRange();
      range.setStart(node, offset);
      range.setEnd(node, offset + 1);
      return range.getBoundingClientRect();
    };
    const line = characters.map(({ node, offset }) => node.data[offset]).join("");
    const first = characters[/^\s*(?:[>?!#:-]+ +)?/.exec(line)![0].length];
    const lastTop = box(characters.at(-1)!).top;
    const continuation = characters.find((character) => box(character).top === lastTop);
    return { text: box(first!).left, continuation: box(continuation!).left };
  });
}

test("a wrapped line continues under its own text, before and after Load", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  // An indented line of text, and a header past its line marker.
  for (const [address, wrapped] of [
    [opening, "Rewrite the whole scene."],
    ["/?example=salt-water", "@great"],
  ] as const) {
    await page.goto(address);
    const before = await hang(
      page.locator("[data-example]:not([hidden]) pre .line", { hasText: wrapped }),
    );
    expect(before.continuation).toBeCloseTo(before.text, 0);
    await load(page);
    const after = await hang(page.locator(".cm-line", { hasText: wrapped }));
    expect(after.continuation).toBeCloseTo(after.text, 0);
    expect(after.text).toBeCloseTo(before.text, 0);
  }
  // The editor shows a file that ends in a newline with an empty last line; so does the prerender.
  await page.goto(opening);
  await expect(
    page.locator(".playground [role=tabpanel] pre").first().locator(".line"),
  ).toHaveCount(shoulders.split("\n").length);
});

test("the server checks a deletion once typing pauses for a quarter second", async ({ page }) => {
  await page.clock.install();
  await page.goto(opening);
  await load(page);
  // A missing target marks a point, which has no size to be visible.
  const errors = page.locator(".cm-content :is(.cm-lintRange-error, .cm-lintPoint-error)");
  // The server is connected once it has checked an edit.
  await write(page, scene, ":: start default\n-> nowhere\n");
  await expect(errors).not.toHaveCount(0);
  await write(page, scene, ":: start default\n-> END\n");
  await expect(errors).toHaveCount(0);
  await page.keyboard.press("Escape");
  // From here the page's time moves only as the test says.
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1000);
  // Typing a word asks for completions, which sends the edit at once; deleting asks nothing.
  await page.keyboard.press("ControlOrMeta+End");
  for (let character = 0; character < 4; character += 1) await page.keyboard.press("Backspace");
  await page.clock.runFor(200);
  // Long enough for the worker to answer, had the edit been sent.
  await page.waitForTimeout(250);
  expect(await errors.count()).toBe(0);
  // Past the editor's pause, short of the client's own half second.
  await page.clock.runFor(100);
  await expect(errors).not.toHaveCount(0);
});
