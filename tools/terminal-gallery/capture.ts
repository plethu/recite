// Captures the human CLI and the play TUI as terminal screenshots for visual review.
//
// Each scene runs the real `recite` binary in a pseudo-terminal, replays scripted keystrokes and
// records the byte stream at each capture point. xterm.js, the emulator VS Code uses, then draws
// those bytes in headless Chromium under each variant's theme and environment, so a reviewer sees
// what a terminal user sees, including colour, NO_COLOR and the accessible-contrast palette.
//
// usage: bun capture.ts --binary PATH --out DIR [--only SCENE[,SCENE]] [--scale N]

import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";

import { chromium, type Page } from "@playwright/test";

import { SCENES, type Scene } from "./scenes.ts";
import { VARIANTS, type Theme, type Variant } from "./variants.ts";

const REPO = resolve(import.meta.dir, "../..");
const XTERM = dirname(Bun.resolveSync("@xterm/xterm/package.json", import.meta.dir));
/// Output must stay quiet this long before a screen counts as settled.
const SETTLE_MS = 300;
const STEP_TIMEOUT_MS = 10_000;

interface Frame {
  scene: string;
  variant: string;
  step: string;
  note: string;
  cols: number;
  rows: number;
  image: string;
  exited: boolean;
}

async function main(): Promise<void> {
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      out: { type: "string" },
      only: { type: "string", default: "" },
      scale: { type: "string", default: "2" },
    },
  });
  if (!values.binary || !values.out) {
    throw new Error("usage: bun capture.ts --binary PATH --out DIR [--only SCENES] [--scale N]");
  }
  const binary = resolve(values.binary);
  const out = resolve(values.out);
  const only = new Set(values.only.split(",").filter(Boolean));
  const scenes = SCENES.filter((scene) => only.size === 0 || only.has(scene.id));
  const unknown = [...only].filter((id) => !SCENES.some((scene) => scene.id === id));
  if (unknown.length > 0) {
    throw new Error(`unknown scene: ${unknown.join(", ")}`);
  }

  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const browser = await chromium.launch();
  const page = await browser.newPage({ deviceScaleFactor: Number(values.scale) });
  await page.setContent(`<!doctype html><meta charset="utf-8"><body style="margin:0"></body>`);
  await page.addStyleTag({ path: join(XTERM, "css/xterm.css") });
  await page.addScriptTag({ path: join(XTERM, "lib/xterm.js") });

  const frames: Frame[] = [];
  const warnings: string[] = [];
  try {
    for (const scene of scenes) {
      for (const variantId of scene.variants ?? Object.keys(VARIANTS)) {
        const variant = VARIANTS[variantId];
        if (!variant) {
          throw new Error(`${scene.id}: unknown variant ${variantId}`);
        }
        const recording = await record(binary, scene, variant);
        warnings.push(
          ...recording.warnings.map((warning) => `${scene.id}/${variantId}: ${warning}`),
        );
        for (const shot of recording.shots) {
          const image = `frames/${scene.id}/${variantId}/${shot.step}.png`;
          mkdirSync(dirname(join(out, image)), { recursive: true });
          await draw(page, shot.bytes, scene, variant.theme, join(out, image));
          frames.push({
            scene: scene.id,
            variant: variantId,
            step: shot.step,
            note: shot.note,
            cols: scene.cols,
            rows: scene.rows,
            image,
            exited: shot.exited,
          });
        }
      }
    }
  } finally {
    await browser.close();
  }

  writeFileSync(
    join(out, "manifest.json"),
    `${JSON.stringify({ scenes: scenes.map(({ id, title }) => ({ id, title })), frames, warnings }, null, 2)}\n`,
  );
  writeFileSync(join(out, "index.html"), contactSheet(scenes, frames, Number(values.scale)));
  for (const warning of warnings) {
    console.warn(`warning: ${warning}`);
  }
  console.log(`${frames.length} frames in ${join(out, "index.html")}`);
}

interface Shot {
  step: string;
  note: string;
  bytes: Uint8Array;
  exited: boolean;
}

async function record(
  binary: string,
  scene: Scene,
  variant: Variant,
): Promise<{ shots: Shot[]; warnings: string[] }> {
  const workspace = mkdtempSync(join(tmpdir(), `recite-terminal-gallery-${scene.id}-`));
  try {
    if (scene.fixture) {
      cpSync(join(REPO, scene.fixture), workspace, { recursive: true });
    }
    // A config file of our own keeps the maintainer's ~/.config/recite out of the captures.
    const config = join(workspace, ".recite-gallery-config.toml");
    writeFileSync(config, variant.config);
    const env: Record<string, string> = {
      PATH: process.env.PATH ?? "",
      HOME: workspace,
      LANG: "C.UTF-8",
      TERM: "xterm-256color",
      COLORTERM: "truecolor",
      RECITE_CONFIG: config,
      ...variant.env,
    };
    for (const args of scene.setup ?? []) {
      const setup = Bun.spawnSync([binary, ...args], { cwd: workspace, env, stderr: "pipe" });
      if (setup.exitCode !== 0) {
        throw new Error(`${scene.id}: setup \`recite ${args.join(" ")}\` failed\n${setup.stderr}`);
      }
    }

    const chunks: Uint8Array[] = [];
    let lastOutput = Date.now();
    let exited = false;
    const proc = Bun.spawn([binary, ...scene.args], {
      cwd: workspace,
      env,
      terminal: {
        cols: scene.cols,
        rows: scene.rows,
        data(_terminal, data) {
          chunks.push(data.slice());
          lastOutput = Date.now();
        },
      },
    });
    void proc.exited.then(() => {
      exited = true;
    });

    const settle = async (): Promise<boolean> => {
      const started = Date.now();
      await Bun.sleep(SETTLE_MS);
      while (!exited && (chunks.length === 0 || Date.now() - lastOutput < SETTLE_MS)) {
        if (Date.now() - started > STEP_TIMEOUT_MS) {
          return false;
        }
        await Bun.sleep(50);
      }
      return true;
    };

    const shots: Shot[] = [];
    const warnings: string[] = [];
    if (!(await settle())) {
      warnings.push("never settled after start");
    }
    for (const step of scene.steps) {
      if (step.send !== undefined) {
        if (exited) {
          warnings.push(`exited before input for ${step.capture ?? "a step"}`);
          break;
        }
        proc.terminal?.write(step.send);
        if (!(await settle())) {
          warnings.push(`never settled after input for ${step.capture ?? "a step"}`);
        }
      }
      if (step.capture) {
        shots.push({
          step: step.capture,
          note: step.note ?? "",
          bytes: Buffer.concat(chunks),
          exited,
        });
      }
    }
    if (!exited) {
      proc.kill();
    }
    await proc.exited;
    if (scene.expectExit && !exited) {
      warnings.push("expected the command to finish, but it was still running");
    }
    return { shots, warnings };
  } finally {
    rmSync(workspace, { recursive: true, force: true });
  }
}

async function draw(
  page: Page,
  bytes: Uint8Array,
  scene: Scene,
  theme: Theme,
  path: string,
): Promise<void> {
  await page.evaluate(
    async ({ data, cols, rows, theme }) => {
      document.body.replaceChildren();
      document.body.style.background = theme.background;
      const host = document.createElement("div");
      host.style.padding = "12px";
      host.style.display = "inline-block";
      host.style.background = theme.background;
      document.body.append(host);
      const Terminal = (
        globalThis as unknown as { Terminal: typeof import("@xterm/xterm").Terminal }
      ).Terminal;
      const terminal = new Terminal({
        cols,
        rows,
        theme,
        fontFamily: "'JetBrains Mono', 'DejaVu Sans Mono', 'IPAGothic', monospace",
        fontSize: 14,
        lineHeight: 1.15,
        cursorBlink: false,
        allowProposedApi: true,
        scrollback: 0,
      });
      terminal.open(host);
      await document.fonts.ready;
      await new Promise<void>((done) => terminal.write(Uint8Array.from(data), done));
      host.id = "shot";
    },
    { data: Array.from(bytes), cols: scene.cols, rows: scene.rows, theme },
  );
  await page.locator("#shot").screenshot({ path });
}

function contactSheet(scenes: Scene[], frames: Frame[], scale: number): string {
  const escape = (text: string): string =>
    text.replace(/[&<>"]/g, (ch) => `&#${ch.charCodeAt(0)};`);
  const sections = scenes.map((scene) => {
    const sceneFrames = frames.filter((frame) => frame.scene === scene.id);
    const variants = [...new Set(sceneFrames.map((frame) => frame.variant))];
    const steps = [...new Set(sceneFrames.map((frame) => frame.step))];
    const rows = steps.map((step) => {
      const note = sceneFrames.find((frame) => frame.step === step)?.note ?? "";
      const cells = variants.map((variant) => {
        const frame = sceneFrames.find((f) => f.step === step && f.variant === variant);
        return frame
          ? `<figure><img src="${frame.image}" alt="${escape(`${scene.title}, ${step}, ${variant}`)}" loading="lazy"><figcaption>${escape(variant)}</figcaption></figure>`
          : "";
      });
      return `<h3>${escape(step)}</h3>${note ? `<p>${escape(note)}</p>` : ""}<div class="row">${cells.join("")}</div>`;
    });
    return `<section><h2>${escape(scene.title)}</h2><p><code>recite ${escape(scene.args.join(" "))}</code> at ${scene.cols}×${scene.rows}</p>${rows.join("")}</section>`;
  });
  return `<!doctype html>
<meta charset="utf-8">
<title>Recite terminal gallery</title>
<style>
  body { font: 15px/1.5 system-ui, sans-serif; margin: 24px; background: #f4f1ea; color: #222; }
  .row { display: flex; gap: 16px; overflow-x: auto; align-items: flex-start; }
  figure { margin: 0; }
  img { display: block; max-width: none; height: auto; zoom: ${1 / scale}; }
  figcaption { font-size: 13px; color: #555; }
</style>
<h1>Recite terminal gallery</h1>
${sections.join("\n")}
`;
}

await main();
