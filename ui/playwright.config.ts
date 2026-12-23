import { defineConfig } from "@playwright/test";

// Runs the interface in the browser against the mock backend. Project "chromium" uses the
// Microsoft Edge installed with Windows (no browser download), elsewhere the Chromium of
// Playwright (`pnpm exec playwright install chromium`). Project "webkit" runs the same
// suite in the WebKit of Playwright, the engine of WKWebView in the desktop app on macOS
// (ADR 0306; `pnpm exec playwright install webkit`). `pnpm e2e` runs "chromium";
// `pnpm e2e --project=webkit` adds WebKit. E2E_PORT=<port> starts and tests the Vite
// server on that port (default 5173). SCREENSHOT_DIR=<folder> also saves a screenshot of
// every area in every state. The frame keeps its tests in e2e/, every area keeps its own
// in <area>/e2e/ (ADR 0114). Tests take the origin from `baseURL`, not from a fixed port.
const PORT = Number(process.env.E2E_PORT ?? 5173);
const ORIGIN = `http://localhost:${PORT}`;

export default defineConfig({
  testDir: ".",
  testMatch: ["e2e/**/*.spec.ts", "{chat,library,viewer,settings}/e2e/**/*.spec.ts"],
  reporter: "list",
  use: { baseURL: ORIGIN },
  projects: [
    {
      name: "chromium",
      use: { channel: process.platform === "win32" ? "msedge" : undefined },
    },
    {
      name: "webkit",
      use: { browserName: "webkit" },
    },
  ],
  // Vite directly, not through `pnpm dev`: on macOS pnpm left Vite running after the tests,
  // and Playwright waited for it until the global timeout.
  webServer: {
    command: `vite --port ${PORT}`,
    url: ORIGIN,
    reuseExistingServer: !process.env.CI,
  },
});
