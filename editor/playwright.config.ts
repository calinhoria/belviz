import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  workers: 3,
  timeout: 20000,
  expect: { timeout: 4000 },
  reporter: "line",
  use: { ...devices["Desktop Safari"], deviceScaleFactor: 1, baseURL: "http://127.0.0.1:1421", viewport: { width: 1440, height: 860 } },
  webServer: { command: "npx vite preview --port 1421 --strictPort --host 127.0.0.1", url: "http://127.0.0.1:1421" },
});
