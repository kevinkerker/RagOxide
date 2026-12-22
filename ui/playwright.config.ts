import { defineConfig } from "@playwright/test";

// Runs the interface in the browser against the mock backend. Uses the Microsoft Edge
// installed with Windows (no browser download); elsewhere the Chromium of Playwright
// (`pnpm exec playwright install chromium`). SCREENSHOT_DIR=<folder> also saves a
// screenshot of every area in every state. The frame keeps its tests in e2e/, every area
// keeps its own in <area>/e2e/ (ADR 0114).
export default defineConfig({
  testDir: ".",
  testMatch: ["e2e/**/*.spec.ts", "{chat,library,viewer,settings}/e2e/**/*.spec.ts"],
  reporter: "list",
  use: {
    baseURL: "http://localhost:5173",
    channel: process.platform === "win32" ? "msedge" : undefined,
  },
  webServer: {
    // Outside Windows vite starts directly: pnpm 12 starts it in a process group of its
    // own, Playwright then ends only pnpm, and the orphaned vite keeps the output open,
    // so the run never ends after its tests (macOS, 2026-12-22).
    command: process.platform === "win32" ? "pnpm dev" : "node node_modules/vite/bin/vite.js",
    url: "http://localhost:5173",
    reuseExistingServer: !process.env.CI,
  },
});
