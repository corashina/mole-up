import { defineConfig } from "@playwright/test";

const port = 8123;

export default defineConfig({
  testDir: ".",
  timeout: 15_000,
  // Tests that run side by side would slow each other down and spoil the timings.
  workers: 1,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}/`,
    viewport: { width: 1280, height: 720 },
    screenshot: "only-on-failure",
    launchOptions: {
      // Test machines have no graphics card, so Chromium draws WebGL2 on the processor.
      args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
    },
  },
  webServer: {
    command: `cargo xtask serve mole_app ${port}`,
    url: `http://127.0.0.1:${port}/`,
    timeout: 120_000,
    reuseExistingServer: false,
  },
});
