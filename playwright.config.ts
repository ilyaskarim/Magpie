import { defineConfig } from "@playwright/test";

/**
 * The real interface in Chrome, with `tests/ui/backend.ts` in place of the
 * Rust side. Uses the installed Chrome, so there is nothing to download.
 */
export default defineConfig({
  // Everything is local: a test that waits longer has failed.
  timeout: 15_000,
  testDir: "tests/ui",
  fullyParallel: true,
  reporter: "list",
  expect: { timeout: 5_000 },
  use: {
    actionTimeout: 5_000,
    baseURL: "http://127.0.0.1:4871",
    channel: "chrome",
    colorScheme: "dark",
    // The interface asks for ⌘ or Ctrl by this.
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome",
  },
  webServer: {
    command: "npm run build && npx vite preview --host 127.0.0.1 --port 4871 --strictPort",
    url: "http://127.0.0.1:4871",
    reuseExistingServer: false,
  },
});
