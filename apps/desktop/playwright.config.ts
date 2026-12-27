import { defineConfig, devices } from "@playwright/test"

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  workers: 4,
  timeout: 30_000,
  // A control that has not appeared in this time is missing, not slow.
  reporter: [["list"]],
  outputDir: "../../test-results",
  use: { baseURL: "http://localhost:1421", trace: "retain-on-failure", actionTimeout: 7_000, permissions: [] },
  webServer: { command: "pnpm exec vite --strictPort", env: { PORT: "1421" }, url: "http://localhost:1421", reuseExistingServer: true },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1280, height: 820 } }, testIgnore: /phone/ },
    // The macOS shell draws with WebKit, so the main paths run there too.
    { name: "webkit", use: { ...devices["Desktop Safari"], viewport: { width: 1280, height: 820 } }, testMatch: /flows/ },
    { name: "phone", use: { ...devices["Pixel 7"], viewport: { width: 390, height: 844 } }, testMatch: /phone/ },
  ],
})
