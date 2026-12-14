import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./smoke",
  testMatch: "browser.spec.ts",
  outputDir: "./.browser-artifacts",
  forbidOnly: Boolean(process.env.CI),
  use: { baseURL: "http://127.0.0.1:4174" },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] } },
    { name: "firefox", use: { ...devices["Desktop Firefox"] } },
    { name: "webkit", use: { ...devices["Desktop Safari"] } },
  ],
  webServer: {
    command: "node smoke/serve.mjs",
    url: "http://127.0.0.1:4174/smoke/browser.html",
    reuseExistingServer: false,
  },
});
